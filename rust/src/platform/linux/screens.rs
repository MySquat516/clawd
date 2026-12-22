//! Bildschirme, Maßstab, Maus, Leerlauf und Vollbild unter X11.
//! X11 zählt wie der Kern y von oben, aber in Pixeln; der Kern rechnet in Punkten.

use super::x11::X11;
use crate::app::PixelRect;
use crate::core::desktop::scale_from_resources;
use crate::core::geometry::{FALLBACK_SCREEN, Rect, Screen};
use x11rb::protocol::dpms::{ConnectionExt as _, DPMSMode};
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::screensaver::ConnectionExt as _;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, KeyButMask};

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// In Punkten, der Hauptbildschirm zuerst.
    pub screens: Vec<Screen>,
    /// Dieselben Bildschirme in Pixeln.
    pub monitors: Vec<PixelRect>,
    pub scale: f64,
}

/// Die Bildschirme, wie sie jetzt stehen.
pub fn layout(x11: &X11) -> Layout {
    let monitors = monitors(x11);
    let desktop = x11.numbers(x11.root, x11.atoms._NET_CURRENT_DESKTOP).first().copied().unwrap_or(0);
    let exact = work_areas(x11, &format!("_GTK_WORKAREAS_D{desktop}"));
    let areas = if exact.is_empty() {
        // Eine Fläche für alle Bildschirme zusammen, je Arbeitsfläche vier Zahlen.
        let all = rects(&x11.numbers(x11.root, x11.atoms._NET_WORKAREA));
        all.get(desktop as usize).or(all.first()).copied().into_iter().collect()
    } else {
        exact
    };
    let resources = x11.conn.get_property(false, x11.root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 1 << 16);
    let resources = resources.ok().and_then(|c| c.reply().ok()).map(|r| r.value).unwrap_or_default();
    let scale = scale_from_resources(&String::from_utf8_lossy(&resources));
    arrange(monitors, &areas, scale)
}

fn work_areas(x11: &X11, name: &str) -> Vec<PixelRect> {
    let atom = x11.conn.intern_atom(true, name.as_bytes()).ok().and_then(|c| c.reply().ok()).map_or(0, |r| r.atom);
    if atom == 0 { Vec::new() } else { rects(&x11.numbers(x11.root, atom)) }
}

/// Je vier Zahlen sind x, y, Breite und Höhe.
fn rects(numbers: &[u32]) -> Vec<PixelRect> {
    let rect = |&[x, y, w, h]: &[u32; 4]| PixelRect { x: x as i32, y: y as i32, w, h };
    numbers.as_chunks().0.iter().map(rect).collect()
}

/// Alle Bildschirme in Pixeln, der Hauptbildschirm zuerst, gespiegelte nur einmal.
fn monitors(x11: &X11) -> Vec<PixelRect> {
    let reply = x11.has_randr.then(|| x11.conn.randr_get_monitors(x11.root, true).ok()?.reply().ok()).flatten();
    let mut found = reply.map(|r| r.monitors).unwrap_or_default();
    found.sort_by_key(|m| !m.primary);
    let mut monitors: Vec<PixelRect> = Vec::new();
    for m in found {
        let rect = PixelRect { x: m.x.into(), y: m.y.into(), w: m.width.into(), h: m.height.into() };
        if rect.w > 0 && rect.h > 0 && !monitors.contains(&rect) {
            monitors.push(rect);
        }
    }
    if monitors.is_empty() {
        monitors.push(x11.desktop);
    }
    monitors
}

/// Frei ist, was von einem Bildschirm in einer der `areas` liegt. Bleibt davon weniger als die Hälfte, passt
/// die Angabe nicht zu ihm, und er zählt ganz.
fn arrange(monitors: Vec<PixelRect>, areas: &[PixelRect], scale: f64) -> Layout {
    let screen = |m: &PixelRect| {
        let frame = points(m, scale);
        let parts = areas.iter().filter_map(|a| frame.overlap(&points(a, scale)));
        let best = parts.max_by(|a, b| (a.w * a.h).total_cmp(&(b.w * b.h)));
        let visible = best.filter(|v| v.w * v.h * 2.0 >= frame.w * frame.h).unwrap_or(frame);
        Screen { frame, visible }
    };
    let mut screens: Vec<Screen> = monitors.iter().map(screen).collect();
    if screens.is_empty() {
        screens.push(FALLBACK_SCREEN);
    }
    Layout { screens, monitors, scale }
}

/// Pixel in Punkten.
pub fn points(r: &PixelRect, scale: f64) -> Rect {
    Rect::new(f64::from(r.x) / scale, f64::from(r.y) / scale, f64::from(r.w) / scale, f64::from(r.h) / scale)
}

/// Der Mauszeiger in Pixeln und ob die linke Taste unten ist.
pub fn mouse(x11: &X11) -> Option<(i16, i16, bool)> {
    let reply = x11.conn.query_pointer(x11.root).ok()?.reply().ok()?;
    Some((reply.root_x, reply.root_y, reply.mask.contains(KeyButMask::BUTTON1)))
}

/// Sekunden ohne Maus und Tastatur; `None` unter Wayland, wo X11 die meisten Eingaben nicht sieht.
pub fn idle_seconds(x11: &X11) -> Option<f64> {
    if x11.wayland || !x11.has_screensaver {
        return None;
    }
    let reply = x11.conn.screensaver_query_info(x11.root).ok()?.reply().ok()?;
    Some(f64::from(reply.ms_since_user_input) / 1000.0)
}

/// Hat der Desktop alle Bildschirme schlafen gelegt?
pub fn displays_off(x11: &X11) -> bool {
    let info = || x11.conn.dpms_info().ok()?.reply().ok();
    !x11.wayland && x11.has_dpms && info().is_some_and(|i| i.state && i.power_level != DPMSMode::ON)
}

/// Der Bildschirm, auf dem das Fenster im Vordergrund im Vollbild läuft.
pub fn fullscreen_monitor(x11: &X11, monitors: &[PixelRect]) -> Option<PixelRect> {
    let window = x11.numbers(x11.root, x11.atoms._NET_ACTIVE_WINDOW).first().copied().filter(|&w| w != 0)?;
    if !x11.numbers(window, x11.atoms._NET_WM_STATE).contains(&x11.atoms._NET_WM_STATE_FULLSCREEN) {
        return None;
    }
    let size = x11.conn.get_geometry(window).ok()?;
    let place = x11.conn.translate_coordinates(window, x11.root, 0, 0).ok()?;
    let (size, place) = (size.reply().ok()?, place.reply().ok()?);
    let rect = PixelRect {
        x: place.dst_x.into(),
        y: place.dst_y.into(),
        w: size.width.into(),
        h: size.height.into(),
    };
    monitors.iter().find(|m| m.holds_center_of(&rect)).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::linux::desk::Desk;

    fn px(x: i32, y: i32, w: u32, h: u32) -> PixelRect {
        PixelRect { x, y, w, h }
    }

    #[test]
    fn the_work_area_belongs_to_its_screen() {
        // Links ein großer Bildschirm mit einer Leiste oben, rechts ein kleiner ohne.
        let monitors = vec![px(0, 0, 1920, 1080), px(1920, 0, 1280, 720)];
        let exact = [px(0, 32, 1920, 1048), px(1920, 0, 1280, 720)];
        let layout = arrange(monitors.clone(), &exact, 1.0);
        assert_eq!(layout.screens[0].visible, Rect::new(0.0, 32.0, 1920.0, 1048.0));
        assert_eq!(layout.screens[1].visible, layout.screens[1].frame);
        // Nur eine Fläche für beide zusammen: Sie wird auf jeden Bildschirm beschnitten.
        let layout = arrange(monitors.clone(), &[px(0, 32, 3200, 1048)], 1.0);
        assert_eq!(layout.screens[0].visible, Rect::new(0.0, 32.0, 1920.0, 1048.0));
        assert_eq!(layout.screens[1].visible, Rect::new(1920.0, 32.0, 1280.0, 688.0));
        // Eine Angabe, die nur den ersten meint, sperrt den zweiten nicht.
        let layout = arrange(monitors, &[px(0, 32, 1920, 1048)], 1.0);
        assert_eq!(layout.screens[1].visible, layout.screens[1].frame);
        assert_eq!(arrange(vec![px(0, 0, 800, 600)], &[], 1.0).screens[0].visible, Rect::new(0.0, 0.0, 800.0, 600.0));
    }

    #[test]
    fn points_follow_the_scale() {
        let layout = arrange(vec![px(0, 0, 3840, 2160)], &[px(0, 64, 3840, 2096)], 2.0);
        assert_eq!(layout.screens[0].frame, Rect::new(0.0, 0.0, 1920.0, 1080.0));
        assert_eq!(layout.screens[0].visible, Rect::new(0.0, 32.0, 1920.0, 1048.0));
        assert_eq!(layout.monitors, [px(0, 0, 3840, 2160)], "Pixel bleiben Pixel");
    }

    #[test]
    fn a_real_server_is_read() {
        let desk = Desk::new("1280x800x24");
        let x11 = X11::open(Some(&desk.display), false).unwrap();
        let plain = layout(&x11);
        assert_eq!((plain.monitors.as_slice(), plain.scale), ([px(0, 0, 1280, 800)].as_slice(), 1.0));
        // Zwei Arbeitsflächen; die zweite ist gerade zu sehen und hat unten eine Leiste.
        desk.set(desk.root, "_NET_CURRENT_DESKTOP", AtomEnum::CARDINAL, &[1]);
        desk.set(desk.root, "_NET_WORKAREA", AtomEnum::CARDINAL, &[0, 0, 1280, 800, 0, 0, 1280, 760]);
        assert_eq!(layout(&x11).screens[0].visible, Rect::new(0.0, 0.0, 1280.0, 760.0));
        desk.set(desk.root, "_GTK_WORKAREAS_D1", AtomEnum::CARDINAL, &[0, 30, 1280, 770]);
        assert_eq!(layout(&x11).screens[0].visible, Rect::new(0.0, 30.0, 1280.0, 770.0), "die genauere gilt");

        let monitors = plain.monitors;
        let window = desk.window(0, 0, 1280, 800);
        desk.stack(&[window]);
        assert_eq!(fullscreen_monitor(&x11, &monitors), None);
        desk.set(window, "_NET_WM_STATE", AtomEnum::ATOM, &[desk.atom("_NET_WM_STATE_FULLSCREEN")]);
        assert_eq!(fullscreen_monitor(&x11, &monitors), Some(monitors[0]));
        assert!(mouse(&x11).is_some() && !displays_off(&x11));
        assert!(idle_seconds(&x11).is_some_and(|s| s < 60.0));
        let wayland = X11::open(Some(&desk.display), true).unwrap();
        assert_eq!(idle_seconds(&wayland), None);
        assert!(wayland.composited() && !x11.composited());
    }
}
