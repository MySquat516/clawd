//! Ein eigener, unsichtbarer Schreibtisch für einen Test: ein X-Server (Xvfb) und eine Hand voll Griffe, um
//! Fenster aufzustellen und nachzusehen, was darauf steht. Der Test spielt selbst den Fenstermanager.

use std::io::{BufRead, BufReader};
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    AtomEnum, ConfigureWindowAux, ConnectionExt, CreateWindowAux, PropMode, Window, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub struct Desk {
    server: Child,
    _numbers: BufReader<ChildStdout>,
    pub display: String,
    pub conn: RustConnection,
    pub root: Window,
}

impl Desk {
    /// `screen` wie `1280x800x24`.
    pub fn new(screen: &str) -> Desk {
        let mut server = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", screen, "-nolisten", "tcp", "-noreset"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("diese Tests brauchen Xvfb (Ubuntu und Debian: sudo apt install xvfb)");
        let mut numbers = BufReader::new(server.stdout.take().unwrap());
        let mut number = String::new();
        numbers.read_line(&mut number).unwrap();
        let display = format!(":{}", number.trim());
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        Desk { server, _numbers: numbers, display, conn, root }
    }

    pub fn atom(&self, name: &str) -> u32 {
        self.conn.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom
    }

    pub fn set(&self, window: Window, name: &str, kind: AtomEnum, values: &[u32]) {
        self.conn.change_property32(PropMode::REPLACE, window, self.atom(name), kind, values).unwrap();
        self.conn.sync().unwrap();
    }

    /// Ein sichtbares Fenster.
    pub fn window(&self, x: i16, y: i16, w: u16, h: u16) -> Window {
        let id = self.conn.generate_id().unwrap();
        let (class, aux) = (WindowClass::INPUT_OUTPUT, CreateWindowAux::new().background_pixel(0xff_ffff));
        self.conn.create_window(0, id, self.root, x, y, w, h, 0, class, 0, &aux).unwrap().check().unwrap();
        self.conn.map_window(id).unwrap().check().unwrap();
        id
    }

    /// Die Liste des Fenstermanagers, von hinten nach vorne; das letzte ist das aktive.
    pub fn stack(&self, windows: &[Window]) {
        for &w in windows {
            let above = ConfigureWindowAux::new().stack_mode(x11rb::protocol::xproto::StackMode::ABOVE);
            self.conn.configure_window(w, &above).unwrap();
        }
        let active = windows.last().copied().unwrap_or(0);
        self.set(self.root, "_NET_ACTIVE_WINDOW", AtomEnum::WINDOW, &[active]);
        self.set(self.root, "_NET_CLIENT_LIST_STACKING", AtomEnum::WINDOW, windows);
    }

    /// Beendet den X-Server, wie beim Abmelden.
    pub fn kill(&mut self) {
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.kill();
    }
}

/// Wartet, bis `check` etwas liefert, höchstens `seconds`.
pub fn wait_for<T>(what: &str, seconds: f64, mut check: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(found) = check() {
            return found;
        }
        assert!(start.elapsed().as_secs_f64() < seconds, "nach {seconds} s noch nicht: {what}");
        std::thread::sleep(Duration::from_millis(15));
    }
}
