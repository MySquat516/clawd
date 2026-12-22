//! Clawds eigene Fenster. Der Fenstermanager lässt sie in Ruhe: kein Rahmen, kein Eintrag in Taskleiste oder
//! Alt-Tab, nie der Fokus. Das Bild liegt als Hintergrund im Fenster, neu malt es der X-Server selbst.

use super::x11::X11;
use crate::app::{PixelRect, mask};
use crate::render::Canvas;
use std::rc::Rc;
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK, SO};
use x11rb::protocol::xproto::{
    AtomEnum, ClipOrdering, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, MapState, PropMode,
    ChangeWindowAttributesAux, Rectangle, StackMode, Window, WindowClass,
};
use x11rb::wrapper::ConnectionExt as _;

/// Wo ein Fenster Klicks fängt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    /// Nirgends, wie die Blase.
    Never,
    /// Nur auf der Figur; daneben treffen Klicks das Fenster dahinter.
    Figure,
    /// Überall, wie das Menü.
    Everywhere,
}

pub struct Glass {
    x11: Rc<X11>,
    id: Window,
    touch: Touch,
    rect: PixelRect,
    shown: bool,
    /// Kein Compositor: Der Umriss folgt dem Bild, statt weich auszulaufen.
    hard: bool,
    /// Die festen Pixel des letzten Bildes.
    solid: Vec<Rectangle>,
}

impl Glass {
    pub fn new(x11: &Rc<X11>, touch: Touch, hard: bool) -> Result<Glass, String> {
        let id = x11.conn.generate_id().map_err(|e| format!("Der X-Server gibt kein Fenster mehr her ({e})."))?;
        let glass = Glass {
            x11: x11.clone(),
            id,
            touch,
            rect: PixelRect { x: 0, y: 0, w: 1, h: 1 },
            shown: false,
            hard,
            solid: Vec::new(),
        };
        glass.create().map_err(|e| format!("Ein Fenster für Clawd ließ sich nicht anlegen ({e})."))?;
        Ok(glass)
    }

    fn create(&self) -> Result<(), Box<dyn std::error::Error>> {
        let (conn, atoms, id) = (&self.x11.conn, &self.x11.atoms, self.id);
        let mut events = EventMask::NO_EVENT;
        if self.touch != Touch::Never {
            events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        }
        if self.touch == Touch::Everywhere {
            events |= EventMask::ENTER_WINDOW | EventMask::LEAVE_WINDOW | EventMask::KEY_PRESS;
        }
        let look = CreateWindowAux::new()
            .override_redirect(1)
            .background_pixel(0)
            .border_pixel(0) // Pflicht, wenn die Farbtiefe nicht die des Schreibtischs ist
            .colormap(self.x11.colormap)
            .event_mask(events);
        let class = WindowClass::INPUT_OUTPUT;
        conn.create_window(self.x11.depth, id, self.x11.root, 0, 0, 1, 1, 0, class, self.x11.visual, &look)?
            .check()?;
        conn.change_property8(PropMode::REPLACE, id, AtomEnum::WM_CLASS, AtomEnum::STRING, b"clawd\0Clawd\0")?;
        conn.change_property8(PropMode::REPLACE, id, atoms._NET_WM_NAME, atoms.UTF8_STRING, b"Clawd")?;
        conn.change_property32(PropMode::REPLACE, id, atoms._NET_WM_PID, AtomEnum::CARDINAL, &[std::process::id()])?;
        let kind = [atoms._NET_WM_WINDOW_TYPE_UTILITY];
        conn.change_property32(PropMode::REPLACE, id, atoms._NET_WM_WINDOW_TYPE, AtomEnum::ATOM, &kind)?;
        // Sonst wirft das ganze Rechteck einen Schatten, wenn picom so eingestellt ist.
        conn.change_property32(PropMode::REPLACE, id, atoms._COMPTON_SHADOW, AtomEnum::CARDINAL, &[0])?;
        if self.touch == Touch::Never {
            conn.shape_rectangles(SO::SET, SK::INPUT, ClipOrdering::UNSORTED, id, 0, 0, &[])?;
        }
        Ok(())
    }

    pub fn id(&self) -> Window {
        self.id
    }

    /// Bringt Lage und Bild auf den Stand, ohne das Fenster zu zeigen. Fehler meldet der X-Server später in
    /// der Schleife; ein fehlendes Bild kommt mit der nächsten Pose wieder.
    pub fn paint(&mut self, rect: PixelRect, image: Option<&Canvas>) {
        let conn = &self.x11.conn;
        if let Some(canvas) = image {
            match self.x11.upload(canvas) {
                Ok(pixmap) => {
                    let _ = conn.change_window_attributes(
                        self.id,
                        &ChangeWindowAttributesAux::new().background_pixmap(pixmap),
                    );
                    let _ = conn.free_pixmap(pixmap);
                }
                Err(e) => crate::app::log::line(&e),
            }
            self.solid = mask::solid_rects(canvas).iter().map(rectangle).collect();
        }
        if rect != self.rect {
            let place = ConfigureWindowAux::new().x(rect.x).y(rect.y).width(rect.w.max(1)).height(rect.h.max(1));
            let _ = self.x11.conn.configure_window(self.id, &place);
            self.rect = rect;
        }
        if image.is_some() {
            let _ = self.x11.conn.clear_area(false, self.id, 0, 0, 0, 0);
            if self.touch == Touch::Figure {
                self.shape(SK::INPUT);
            }
            if self.hard {
                self.shape(SK::BOUNDING);
            }
        }
    }

    pub fn set_shown(&mut self, shown: bool) {
        if std::mem::replace(&mut self.shown, shown) == shown {
            return;
        }
        if shown {
            let _ = self.x11.conn.map_window(self.id);
            self.raise();
        } else {
            let _ = self.x11.conn.unmap_window(self.id);
        }
    }

    /// Mit oder ohne Compositor: Der Umriss folgt dem Bild oder ist das ganze Rechteck.
    pub fn set_hard(&mut self, hard: bool) {
        self.hard = hard;
        if hard {
            self.shape(SK::BOUNDING);
        } else {
            let _ = self.x11.conn.shape_mask(SO::SET, SK::BOUNDING, self.id, 0, 0, x11rb::NONE);
        }
    }

    /// Vor alle anderen Fenster.
    pub fn raise(&self) {
        let _ = self.x11.conn.configure_window(self.id, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
    }

    fn shape(&self, kind: SK) {
        let order = ClipOrdering::UNSORTED;
        let _ = self.x11.conn.shape_rectangles(SO::SET, kind, order, self.id, 0, 0, &self.solid);
    }

    /// Für den Selbsttest: was am echten Fenster nicht so ist, wie der Kern es will.
    pub fn faults(&self, want: Option<&PixelRect>) -> Vec<String> {
        self.check(want).unwrap_or_else(|| vec!["der X-Server kennt es nicht".to_string()])
    }

    fn check(&self, want: Option<&PixelRect>) -> Option<Vec<String>> {
        let (conn, id) = (&self.x11.conn, self.id);
        let state = conn.get_window_attributes(id).ok()?.reply().ok()?;
        let place = conn.get_geometry(id).ok()?.reply().ok()?;
        let input = conn.shape_get_rectangles(id, SK::INPUT).ok()?.reply().ok()?.rectangles;
        let focus = conn.get_input_focus().ok()?.reply().ok()?.focus;
        let mut faults = Vec::new();
        let mut check = |ok: bool, fault: String| {
            if !ok {
                faults.push(fault);
            }
        };
        check((state.map_state == MapState::VIEWABLE) == want.is_some(), format!("sichtbar: {:?}", state.map_state));
        check(state.override_redirect, "gehört dem Fenstermanager".to_string());
        check(focus != id, "hat den Fokus".to_string());
        check(input.is_empty() == (self.touch == Touch::Never), format!("fängt Klicks in {} Teilen", input.len()));
        let real = PixelRect {
            x: place.x.into(),
            y: place.y.into(),
            w: place.width.into(),
            h: place.height.into(),
        };
        if let Some(want) = want {
            check(real == *want, format!("steht bei {real:?} statt {want:?}"));
        }
        Some(faults)
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        let _ = self.x11.conn.destroy_window(self.id);
    }
}

fn rectangle(r: &PixelRect) -> Rectangle {
    Rectangle { x: r.x as i16, y: r.y as i16, width: r.w as u16, height: r.h as u16 }
}
