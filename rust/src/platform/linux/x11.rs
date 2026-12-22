//! Die Verbindung zum X-Server: Namen, Farbtiefe und was er kann. Unter Wayland ist das XWayland.

use crate::app::PixelRect;
use crate::render::Canvas;
use std::os::fd::{AsRawFd, RawFd};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::xproto::{
    Atom, AtomEnum, Colormap, ColormapAlloc, ConnectionExt, CreateGCAux, Gcontext, ImageFormat,
    ImageOrder, Pixmap, VisualClass, Visualid, Window,
};
use x11rb::protocol::{dpms, randr, screensaver, shape};
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _COMPTON_SHADOW,
        _GTK_FRAME_EXTENTS,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_WM_DESKTOP,
        _NET_WM_NAME,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_WINDOW_OPACITY,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WM_WINDOW_TYPE_UTILITY,
        _NET_WORKAREA,
        UTF8_STRING,
    }
}

/// Eine Liste von Fenstern ist nie länger (in Werten zu 4 Bytes).
const LONGEST: u32 = 4096;
/// So viel Platz braucht der Kopf einer Bildübertragung.
const IMAGE_HEADER: usize = 28;

pub struct X11 {
    pub conn: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
    /// Der ganze Schreibtisch über alle Bildschirme.
    pub desktop: PixelRect,
    /// Unter Wayland sieht Clawd nur, was in X11-Fenstern passiert.
    pub wayland: bool,
    /// Farbtiefe der eigenen Fenster: 32 mit Deckkraft, sonst die des Bildschirms.
    pub depth: u8,
    pub visual: Visualid,
    pub colormap: Colormap,
    gc: Gcontext,
    order: ImageOrder,
    /// Wer das hält, mischt durchsichtige Fenster in den Hintergrund.
    compositor: Atom,
    pub has_randr: bool,
    pub has_screensaver: bool,
    pub has_dpms: bool,
}

impl X11 {
    /// `display` wie `:0`, sonst `DISPLAY` aus der Umgebung.
    pub fn open(display: Option<&str>, wayland: bool) -> Result<X11, String> {
        let (conn, number) = x11rb::connect(display).map_err(|e| {
            format!("Clawd findet keinen Schreibtisch. Er braucht X11, unter Wayland also XWayland ({e}).")
        })?;
        let refused = |e| format!("Der X-Server lässt Clawd nicht auf den Schreibtisch ({e}).");
        X11::with(conn, number, wayland).map_err(refused)
    }

    fn with(conn: RustConnection, number: usize, wayland: bool) -> Result<X11, Box<dyn std::error::Error>> {
        let atoms = Atoms::new(&conn)?.reply()?;
        let compositor = conn.intern_atom(false, format!("_NET_WM_CM_S{number}").as_bytes())?.reply()?.atom;
        let has = |name| conn.extension_information(name).map(|e| e.is_some());
        if !has(shape::X11_EXTENSION_NAME)? {
            return Err("ihm fehlt die Erweiterung SHAPE".into());
        }
        let has_randr = has(randr::X11_EXTENSION_NAME)?;
        let (has_screensaver, has_dpms) = (has(screensaver::X11_EXTENSION_NAME)?, has(dpms::X11_EXTENSION_NAME)?);
        let (order, screen) = (conn.setup().image_byte_order, conn.setup().roots[number].clone());
        // Rot, Grün und Blau an der gewohnten Stelle, dazu 8 Bit Deckkraft.
        let deep = screen.allowed_depths.iter().filter(|d| d.depth == 32).flat_map(|d| &d.visuals);
        let argb = deep.into_iter().find(|v| {
            v.class == VisualClass::TRUE_COLOR && (v.red_mask, v.green_mask, v.blue_mask) == (0xff_0000, 0xff00, 0xff)
        });
        let (depth, visual) = argb.map_or((screen.root_depth, screen.root_visual), |v| (32, v.visual_id));
        if !conn.setup().pixmap_formats.iter().any(|f| f.depth == depth && f.bits_per_pixel == 32) {
            return Err("der Bildschirm zeigt zu wenige Farben".into());
        }
        let (colormap, gc, tiny) = (conn.generate_id()?, conn.generate_id()?, conn.generate_id()?);
        conn.create_colormap(ColormapAlloc::NONE, colormap, screen.root, visual)?.check()?;
        // Ein Stift passt nur zu einer Farbtiefe; ein Bild dieser Tiefe macht ihn passend.
        conn.create_pixmap(depth, tiny, screen.root, 1, 1)?.check()?;
        conn.create_gc(gc, tiny, &CreateGCAux::new().graphics_exposures(0))?.check()?;
        conn.free_pixmap(tiny)?;
        let desktop =
            PixelRect { x: 0, y: 0, w: screen.width_in_pixels.into(), h: screen.height_in_pixels.into() };
        Ok(X11 {
            root: screen.root,
            atoms,
            desktop,
            wayland,
            depth,
            visual,
            colormap,
            gc,
            order,
            compositor,
            has_randr,
            has_screensaver,
            has_dpms,
            conn,
        })
    }

    pub fn fd(&self) -> RawFd {
        self.conn.stream().as_raw_fd()
    }

    /// Mischt jemand durchsichtige Fenster in den Hintergrund? Unter Wayland immer. Sonst bekommen Clawds
    /// Fenster harte Kanten, damit um ihn kein schwarzes Rechteck steht.
    pub fn composited(&self) -> bool {
        let owned = || Some(self.conn.get_selection_owner(self.compositor).ok()?.reply().ok()?.owner != 0);
        self.depth == 32 && (self.wayland || owned().unwrap_or(false))
    }

    /// Eine Eigenschaft aus Zahlen; leer, wenn es sie (oder das Fenster) nicht gibt.
    pub fn numbers(&self, window: Window, property: Atom) -> Vec<u32> {
        let cookie = self.conn.get_property(false, window, property, AtomEnum::ANY, 0, LONGEST);
        let reply = cookie.ok().and_then(|c| c.reply().ok());
        reply.and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }

    /// Überträgt ein Bild in den X-Server; gehört danach dem Aufrufer.
    pub fn upload(&self, canvas: &Canvas) -> Result<Pixmap, String> {
        let failed = |e: &dyn std::fmt::Display| format!("Ein Bild kam nicht beim X-Server an ({e}).");
        let id = self.conn.generate_id().map_err(|e| failed(&e))?;
        let (w, h) = (canvas.width as u16, canvas.height as u16);
        self.conn.create_pixmap(self.depth, id, self.root, w, h).map_err(|e| failed(&e))?;
        let data = pixels(canvas, self.order);
        let row = canvas.width as usize * 4;
        let rows = rows_per_request(self.conn.maximum_request_bytes(), row);
        for (i, part) in data.chunks(row * rows).enumerate() {
            let (y, lines) = ((i * rows) as i16, (part.len() / row) as u16);
            let sent = self.conn.put_image(ImageFormat::Z_PIXMAP, id, self.gc, w, lines, 0, y, 0, self.depth, part);
            sent.map_err(|e| failed(&e))?;
        }
        Ok(id)
    }
}

/// So viele Zeilen zu `row` Bytes passen in eine Übertragung.
fn rows_per_request(limit: usize, row: usize) -> usize {
    (limit.saturating_sub(IMAGE_HEADER) / row.max(1)).max(1)
}

/// Das Bild, wie es der X-Server erwartet: 32 Bit pro Pixel, Deckkraft zuoberst, vormultipliziert.
fn pixels(canvas: &Canvas, order: ImageOrder) -> Vec<u8> {
    let turn = |p: &[u8]| match order {
        ImageOrder::MSB_FIRST => [p[3], p[0], p[1], p[2]],
        _ => [p[2], p[1], p[0], p[3]],
    };
    canvas.pixels.chunks_exact(4).flat_map(turn).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_in_the_order_of_the_server() {
        let canvas = Canvas { width: 2, height: 1, pixels: vec![1, 2, 3, 4, 5, 6, 7, 8] };
        assert_eq!(pixels(&canvas, ImageOrder::LSB_FIRST), [3, 2, 1, 4, 7, 6, 5, 8]);
        assert_eq!(pixels(&canvas, ImageOrder::MSB_FIRST), [4, 1, 2, 3, 8, 5, 6, 7]);
    }

    #[test]
    fn big_images_go_in_parts() {
        assert_eq!(rows_per_request(262_140, 400), 655);
        assert_eq!(rows_per_request(262_140, 1_000_000), 1, "immer wenigstens eine Zeile");
        assert_eq!(rows_per_request(10, 0), 1);
    }
}
