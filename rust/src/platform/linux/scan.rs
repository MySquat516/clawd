//! Die sichtbaren Fenster anderer Programme, von vorne nach hinten: Auf ihren Titelleisten kann Clawd laufen.
//! Unter Wayland stehen in der Liste nur X11-Programme.

use super::screens::points;
use super::x11::X11;
use crate::app::PixelRect;
use crate::core::ledges::WindowInfo;
use x11rb::errors::ConnectionError;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, MapState, Window};

/// Diese Zahl heißt „auf allen Arbeitsflächen“ und bei der Deckkraft „ganz deckend“.
const ALL: u32 = u32::MAX;

pub fn visible_windows(x11: &X11, scale: f64) -> Vec<WindowInfo> {
    let atoms = &x11.atoms;
    let mut windows = x11.numbers(x11.root, atoms._NET_CLIENT_LIST_STACKING);
    if windows.is_empty() {
        windows = x11.numbers(x11.root, atoms._NET_CLIENT_LIST); // manche kennen nur die ohne Reihenfolge
    }
    let desktop = x11.numbers(x11.root, atoms._NET_CURRENT_DESKTOP).first().copied();
    // Erst alle Fragen, dann alle Antworten: So kostet es eine Reise zum Server statt einer pro Fenster.
    let asked: Vec<_> = windows.iter().rev().filter_map(|&w| ask(x11, w).ok().map(|a| (w, a))).collect();
    let facts = asked.into_iter().filter_map(|(window, answer)| Some((window, answer()?)));
    facts.filter_map(|(window, facts)| facts.info(window, desktop, scale)).collect()
}

/// Was der Server über ein Fenster weiß.
#[derive(Clone, Debug, Default)]
struct Facts {
    /// Der Inhalt ohne Rahmen, in Pixeln des Schreibtischs.
    inner: PixelRect,
    viewable: bool,
    minimized: bool,
    above: bool,
    /// Der Schreibtisch selbst.
    background: bool,
    /// Eine Leiste.
    dock: bool,
    desktop: Option<u32>,
    /// Rahmen des Fenstermanagers: links, rechts, oben, unten.
    frame: Option<[u32; 4]>,
    /// Durchsichtiger Rand mit dem Schatten, den manche Programme selbst zeichnen.
    shadow: Option<[u32; 4]>,
    opacity: Option<u32>,
}

/// Stellt alle Fragen zu einem Fenster; das Ergebnis holt die Antworten ab.
fn ask<'a>(x11: &'a X11, window: Window) -> Result<impl FnOnce() -> Option<Facts> + 'a, ConnectionError> {
    let (conn, atoms) = (&x11.conn, &x11.atoms);
    let property = |name: Atom| conn.get_property(false, window, name, AtomEnum::ANY, 0, 64);
    let state = conn.get_window_attributes(window)?;
    let size = conn.get_geometry(window)?;
    let place = conn.translate_coordinates(window, x11.root, 0, 0)?;
    let states = property(atoms._NET_WM_STATE)?;
    let kinds = property(atoms._NET_WM_WINDOW_TYPE)?;
    let desktop = property(atoms._NET_WM_DESKTOP)?;
    let frame = property(atoms._NET_FRAME_EXTENTS)?;
    let shadow = property(atoms._GTK_FRAME_EXTENTS)?;
    let opacity = property(atoms._NET_WM_WINDOW_OPACITY)?;
    Ok(move || {
        let numbers = |cookie: x11rb::cookie::Cookie<'a, _, x11rb::protocol::xproto::GetPropertyReply>| {
            let reply = cookie.reply().ok();
            reply.and_then(|r| r.value32().map(Iterator::collect::<Vec<u32>>)).unwrap_or_default()
        };
        // Alle Antworten abholen, auch wenn das Fenster inzwischen zu ist.
        let (state, size, place) = (state.reply(), size.reply(), place.reply());
        let (states, kinds) = (numbers(states), numbers(kinds));
        let (desktop, frame, shadow, opacity) = (numbers(desktop), numbers(frame), numbers(shadow), numbers(opacity));
        let (state, size, place) = (state.ok()?, size.ok()?, place.ok()?);
        Some(Facts {
            inner: PixelRect {
                x: place.dst_x.into(),
                y: place.dst_y.into(),
                w: size.width.into(),
                h: size.height.into(),
            },
            viewable: state.map_state == MapState::VIEWABLE,
            minimized: states.contains(&atoms._NET_WM_STATE_HIDDEN),
            above: states.contains(&atoms._NET_WM_STATE_ABOVE),
            background: kinds.contains(&atoms._NET_WM_WINDOW_TYPE_DESKTOP),
            dock: kinds.contains(&atoms._NET_WM_WINDOW_TYPE_DOCK),
            desktop: desktop.first().copied(),
            frame: frame.try_into().ok(),
            shadow: shadow.try_into().ok(),
            opacity: opacity.first().copied(),
        })
    })
}

impl Facts {
    /// `None`: nicht zu sehen, oder kein Fenster, das zählt. `desktop` ist die sichtbare Arbeitsfläche.
    fn info(&self, window: Window, desktop: Option<u32>, scale: f64) -> Option<WindowInfo> {
        let elsewhere = matches!((self.desktop, desktop), (Some(on), Some(now)) if on != ALL && on != now);
        if !self.viewable || self.minimized || self.background || elsewhere {
            return None;
        }
        Some(WindowInfo {
            id: window.into(),
            rect: points(&self.outer(), scale),
            layer: if self.above || self.dock { 3 } else { 0 },
            alpha: self.opacity.map_or(1.0, |o| f64::from(o) / f64::from(ALL)),
            own: false,
        })
    }

    /// Das Fenster, wie man es sieht: mit dem Rahmen, ohne den Schatten.
    fn outer(&self) -> PixelRect {
        let signed = |sides: Option<[u32; 4]>| sides.unwrap_or_default().map(|v| v.min(1000) as i32);
        let (f, s) = (signed(self.frame), signed(self.shadow));
        let [left, right, top, bottom] = [f[0] - s[0], f[1] - s[1], f[2] - s[2], f[3] - s[3]];
        let grown = |size: u32, by: i32| size.saturating_add_signed(by);
        PixelRect {
            x: self.inner.x - left,
            y: self.inner.y - top,
            w: grown(self.inner.w, left + right),
            h: grown(self.inner.h, top + bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::geometry::Rect;
    use crate::platform::linux::desk::Desk;

    fn facts() -> Facts {
        Facts { inner: PixelRect { x: 100, y: 130, w: 800, h: 600 }, viewable: true, ..Facts::default() }
    }

    fn rect(f: &Facts, scale: f64) -> Rect {
        f.info(1, Some(0), scale).expect("zählt").rect
    }

    #[test]
    fn frames_count_and_shadows_do_not() {
        assert_eq!(rect(&facts(), 1.0), Rect::new(100.0, 130.0, 800.0, 600.0));
        let framed = Facts { frame: Some([4, 4, 30, 6]), ..facts() };
        assert_eq!(rect(&framed, 1.0), Rect::new(96.0, 100.0, 808.0, 636.0));
        assert_eq!(rect(&framed, 2.0), Rect::new(48.0, 50.0, 404.0, 318.0));
        let shadowed = Facts { shadow: Some([26, 26, 23, 29]), ..facts() };
        assert_eq!(rect(&shadowed, 1.0), Rect::new(126.0, 153.0, 748.0, 548.0));
        let nonsense = Facts { shadow: Some([u32::MAX; 4]), ..facts() };
        rect(&nonsense, 1.0); // kein Absturz
    }

    #[test]
    fn only_what_is_seen_counts() {
        let seen = |f: Facts| f.info(1, Some(2), 1.0).is_some();
        assert!(seen(facts()), "ohne Angabe zur Arbeitsfläche");
        assert!(seen(Facts { desktop: Some(2), ..facts() }));
        assert!(seen(Facts { desktop: Some(ALL), ..facts() }), "auf allen");
        assert!(!seen(Facts { desktop: Some(1), ..facts() }));
        assert!(!seen(Facts { viewable: false, ..facts() }));
        assert!(!seen(Facts { minimized: true, ..facts() }));
        assert!(!seen(Facts { background: true, ..facts() }), "der Schreibtisch ist kein Fenster");
    }

    #[test]
    fn docks_and_floating_windows_are_no_floor() {
        let layer = |f: Facts| f.info(1, None, 1.0).unwrap().layer;
        assert_eq!(layer(facts()), 0);
        assert_eq!(layer(Facts { dock: true, ..facts() }), 3);
        assert_eq!(layer(Facts { above: true, ..facts() }), 3);
        let faint = Facts { opacity: Some(0), ..facts() };
        assert_eq!(faint.info(1, None, 1.0).unwrap().alpha, 0.0);
    }

    #[test]
    fn a_real_server_is_asked() {
        let desk = Desk::new("1280x800x24");
        let x11 = X11::open(Some(&desk.display), false).unwrap();
        assert!(visible_windows(&x11, 1.0).is_empty());
        let (back, front) = (desk.window(50, 60, 600, 400), desk.window(300, 200, 500, 300));
        desk.set(front, "_NET_FRAME_EXTENTS", AtomEnum::CARDINAL, &[1, 1, 28, 1]);
        desk.stack(&[back, 0x7fff_0001, front]); // das mittlere gibt es nicht mehr
        let seen = visible_windows(&x11, 1.0);
        assert_eq!(seen.iter().map(|w| w.id).collect::<Vec<_>>(), [u64::from(front), u64::from(back)]);
        assert_eq!(seen[0].rect, Rect::new(299.0, 172.0, 502.0, 329.0));
        assert_eq!(seen[1].rect, Rect::new(50.0, 60.0, 600.0, 400.0));
    }
}
