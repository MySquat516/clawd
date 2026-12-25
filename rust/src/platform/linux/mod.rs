//! Linux: die ganze App auf X11, unter Wayland über XWayland. Pro Clawd zeigt ein Fenster die Figur und eines
//! Blase und Effekte (siehe `window`). Eine einzige Schleife wartet auf den X-Server, auf Nachrichten
//! (`inbox`) und auf das nächste Bild.

mod bus;
mod inbox;
mod scan;
mod screens;
mod system;
mod tray;
mod window;
mod x11;

use super::meter::{Meter, cpu_seconds};
use super::pace::next_frame;
use super::{RunOptions, seed};
use crate::app::message::Message;
use crate::app::popup::{Key, Pick, Popup};
use crate::app::selftest::SelfTest;
use crate::app::{App, Outcome, PetFrame, PixelRect, System, log};
use crate::core::claude::ClaudeEvent;
use crate::core::geometry::{Point, screen_near};
use crate::core::hooks;
use crate::core::settings::Settings;
use crate::core::world::MenuAction;
use crate::render;
use inbox::{Mailbox, Note, Server};
use screens::Layout;
use std::os::fd::RawFd;
use std::rc::Rc;
use std::time::Instant;
use system::LinuxSystem;
use tray::Tray;
use window::{Glass, Touch};
use x11::X11;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    ChangeWindowAttributesAux, ConnectionExt as _, EventMask, GrabMode, GrabStatus, Keycode, NotifyMode, Window,
};

#[cfg(test)]
#[path = "../../../tests/desk/mod.rs"]
mod desk;

/// Die Fenster eines Clawds: die Figur fängt Klicks, die Blase nie.
struct PetWindows {
    id: usize,
    body: Glass,
    bubble: Glass,
}

/// Das offene Rechtsklick-Menü.
struct OpenMenu {
    popup: Popup,
    glass: Glass,
    keys: Vec<(Keycode, Key)>,
    /// Klicks daneben kommen an. Unter Wayland nur über X11-Fenstern.
    watched: bool,
    /// Ohne Klicks daneben: wann es sich schließt (Sekunden seit `clock`), wenn die Maus nicht hineinkommt.
    closes: Option<f64>,
}

struct State {
    x11: Rc<X11>,
    app: App,
    sys: Box<dyn System>,
    selftest: Option<SelfTest>,
    /// Im Selbsttest: Bilder, in denen ein echtes Fenster nicht so war, wie der Kern es wollte.
    window_faults: usize,
    pets: Vec<PetWindows>,
    menu: Option<OpenMenu>,
    /// Zeilen von `--hook` und von einem zweiten Start; fehlt im Selbsttest.
    server: Option<Server>,
    mailbox: Mailbox,
    /// Das Symbol in der Leiste; fehlt im Selbsttest.
    tray: Option<Tray>,
    layout: Layout,
    dark: bool,
    /// Kein Compositor: Fenster ohne weiche Kanten.
    hard: bool,
    /// Wann Bildschirme und Compositor zuletzt nachgesehen wurden (Sekunden seit `clock`).
    screens_checked: f64,
    clock: Instant,
    /// Sekunden seit `clock` beim letzten Bild.
    last: f64,
    mouse: Point,
    /// Wen die Maus gerade hält.
    held: Option<usize>,
    idle: f64,
    idle_checked: f64,
    /// Was der Desktop unter Wayland als Leerlauf meldet.
    desktop_idle: f64,
    displays_off: bool,
    /// Der Bildschirm, auf dem vorne ein Programm im Vollbild läuft: Dort versteckt sich Clawd.
    fullscreen: Option<PixelRect>,
    /// Andere Fenster haben sich umsortiert: Clawd muss wieder nach vorne.
    buried: bool,
    raised_at: f64,
    meter: Meter,
    seconds: Option<f64>,
    /// Für `--debug`: Fensterabfragen, ihre Dauer und wann das Protokoll sie wieder nennt.
    scans: (u32, f64, f64),
}

enum Tick {
    Go(f64),
    End(Result<(), String>),
}

/// So oft werden Bildschirme, Maßstab und Compositor nachgesehen.
const SCREEN_CHECK: f64 = 2.0;
/// Höchstens so oft kommt Clawd wieder nach vorne, damit er sich nie mit einem anderen Fenster streitet.
const RAISE_GAP: f64 = 0.2;
/// So lange bleibt das Menü offen, wenn Clawd Klicks daneben nicht sieht und die Maus es verlässt …
const MENU_PATIENCE: f64 = 1.5;
/// … oder nie hineinkommt.
const MENU_WELCOME: f64 = 4.0;

const LEFT: u8 = 1;
const RIGHT: u8 = 3;

pub fn run(opts: RunOptions) -> Result<(), String> {
    if opts.debug {
        log::enable();
    }
    let x11 = Rc::new(X11::open(None, is_wayland())?);
    let server = if opts.selftest {
        None // Echte Sitzungen von Claude Code würden den Selbsttest stören.
    } else {
        match inbox::folder().map(|folder| Server::start(&folder)) {
            Some(Ok(Some(server))) => Some(server),
            Some(Ok(None)) => {
                // Clawd läuft schon: Es soll alle Clawds zum Mauszeiger rufen, dieser Start endet hier.
                log::line("Clawd läuft schon, ich rufe alle zum Mauszeiger.");
                send(&Message::Call);
                return Ok(());
            }
            Some(Err(e)) => {
                log::line(&e);
                None
            }
            None => None,
        }
    };
    let layout = screens::layout(&x11);
    log::line(&format!(
        "clawd: {} Bildschirm(e), Maßstab {}, {:?}{}",
        layout.screens.len(),
        layout.scale,
        layout.screens,
        if x11.wayland { ", unter Wayland" } else { "" }
    ));
    let (settings, mut sys): (Settings, Box<dyn System>) = if opts.selftest {
        (Settings::default(), Box::new(SelfTest::system()))
    } else {
        let mut sys = LinuxSystem::new();
        sys.refresh_autostart();
        (sys.load_settings(), Box::new(sys))
    };
    let (bell, mailbox) = inbox::mailbox()?;
    let dark = true; // bis der Desktop etwas anderes sagt
    let mut app = App::new(settings, layout.screens.clone(), layout.scale, dark, seed(), sys.as_mut());
    // Der Schreibtisch meldet, wenn sich die Reihenfolge der Fenster oder das aktive ändert.
    let watch = ChangeWindowAttributesAux::new().event_mask(EventMask::PROPERTY_CHANGE);
    let _ = x11.conn.change_window_attributes(x11.root, &watch);
    let tray = (!opts.selftest).then(|| {
        bus::watch_colors(bell.clone());
        if x11.wayland {
            bus::watch_idle(bell.clone());
        }
        Tray::start(app.menu(None, sys.as_mut()), bell)
    });
    let clock = Instant::now();
    let mut state = State {
        app,
        sys,
        selftest: opts.selftest.then(SelfTest::new),
        window_faults: 0,
        pets: Vec::new(),
        menu: None,
        server,
        mailbox,
        tray,
        layout,
        dark,
        hard: !x11.composited(),
        screens_checked: 0.0,
        clock,
        last: 0.0,
        mouse: Point::default(),
        held: None,
        idle: 0.0,
        idle_checked: f64::NEG_INFINITY,
        desktop_idle: 0.0,
        displays_off: false,
        fullscreen: None,
        buried: false,
        raised_at: 0.0,
        meter: Meter::new(clock),
        seconds: opts.seconds,
        scans: (0, 0.0, 0.0),
        x11,
    };
    state.go(opts.rests_while_screens_off())
}

/// Läuft der Desktop auf Wayland und X11 nur daneben?
fn is_wayland() -> bool {
    let var = |name: &str| std::env::var(name).unwrap_or_default();
    !var("WAYLAND_DISPLAY").is_empty() || var("XDG_SESSION_TYPE") == "wayland"
}

impl State {
    /// Sekunden seit dem Start, für die App (mit dem Uhrversatz des Selbsttests).
    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset)
    }

    /// Die Schleife. Mit `rest` ruht der Takt, solange alle Bildschirme aus sind.
    fn go(&mut self, rest: bool) -> Result<(), String> {
        let (mut target, mut resting) = (0.0, false);
        loop {
            if let Some(result) = self.receive() {
                return result;
            }
            let real = self.clock.elapsed().as_secs_f64();
            if real < target {
                if self.x11.conn.flush().is_err() {
                    return Ok(()); // siehe `receive`
                }
                self.wait(target - real);
            } else if resting && screens::displays_off(&self.x11) {
                target = real + 1.0;
            } else {
                if std::mem::take(&mut resting) {
                    log::line("weiter (Bildschirme an)");
                    self.last = real; // Die Pause zählt nicht als ein langes Bild.
                    self.displays_off = false;
                }
                match self.tick() {
                    Tick::Go(_) if rest && self.displays_off => {
                        log::line("Pause (Bildschirme aus)");
                        resting = true;
                    }
                    Tick::Go(fps) => (target, _) = next_frame(target, self.clock.elapsed().as_secs_f64(), fps),
                    Tick::End(result) => return result,
                }
            }
        }
    }

    /// Schläft, bis etwas kommt oder `seconds` um sind.
    fn wait(&self, seconds: f64) {
        let on = |fd: RawFd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 };
        let mut fds = vec![on(self.x11.fd()), on(self.mailbox.fd())];
        fds.extend(self.server.as_ref().map(|s| on(s.fd())));
        let seconds = seconds.clamp(0.0, 60.0);
        // `poll` rechnet in ganzen Millisekunden, das gäbe ein holpriges Bild.
        let limit = libc::timespec { tv_sec: seconds as _, tv_nsec: (seconds.fract() * 1e9) as _ };
        unsafe { libc::ppoll(fds.as_mut_ptr(), fds.len() as _, &limit, std::ptr::null()) };
    }

    /// Alles abholen, was wartet. `Some`: Clawd endet.
    fn receive(&mut self) -> Option<Result<(), String>> {
        loop {
            match self.x11.conn.poll_for_event() {
                Ok(Some(event)) => {
                    if let Some(result) = self.event(event) {
                        return Some(result);
                    }
                }
                Ok(None) => break,
                Err(_) => {
                    log::line("Der X-Server ist weg, Clawd auch.");
                    return Some(Ok(())); // beim Abmelden ganz normal
                }
            }
        }
        for line in self.server.as_ref().map(Server::drain).unwrap_or_default() {
            match Message::parse(&line) {
                Some(message) => {
                    log::line(&format!("Nachricht: {line}"));
                    let now = self.now();
                    self.app.message(message, now);
                }
                None => log::line("Nachricht ohne Sinn, übergangen"),
            }
        }
        for note in self.mailbox.drain() {
            match note {
                Note::Choose(action) => {
                    if let Some(result) = self.choose(action) {
                        return Some(result);
                    }
                }
                Note::Dark(dark) => {
                    log::line(if dark { "Erscheinungsbild: dunkel" } else { "Erscheinungsbild: hell" });
                    self.dark = dark;
                    self.app.set_dark(dark);
                }
                Note::Idle(seconds) => self.desktop_idle = seconds,
            }
        }
        None
    }

    fn event(&mut self, event: Event) -> Option<Result<(), String>> {
        let atoms = &self.x11.atoms;
        match event {
            Event::ButtonPress(e) => {
                self.move_mouse(e.root_x, e.root_y);
                if let Some(menu) = &self.menu {
                    if menu.popup.click(self.mouse) == Pick::Close {
                        self.close_menu();
                    }
                } else if e.detail == LEFT
                    && let Some(id) = self.pet_at(e.event)
                {
                    self.held = Some(id);
                    let now = self.now();
                    self.app.press(id, now, self.mouse);
                }
            }
            Event::ButtonRelease(e) => {
                self.move_mouse(e.root_x, e.root_y);
                if let Some(menu) = &self.menu {
                    let pick = menu.popup.click(self.mouse);
                    return if e.detail == LEFT { self.pick(pick) } else { None };
                }
                if e.detail == LEFT {
                    self.let_go();
                } else if e.detail == RIGHT
                    && let Some(id) = self.pet_at(e.event)
                {
                    self.open_menu(id);
                }
            }
            Event::MotionNotify(e) => {
                self.move_mouse(e.root_x, e.root_y);
                if let Some(menu) = &mut self.menu {
                    if menu.popup.hover(self.mouse) {
                        self.paint_menu();
                    }
                } else if let Some(id) = self.held {
                    let now = self.now();
                    self.app.drag(id, now, self.mouse);
                }
            }
            Event::KeyPress(e) => {
                let menu = self.menu.as_mut()?;
                let key = menu.keys.iter().find(|(code, _)| *code == e.detail)?.1;
                let pick = menu.popup.key(key);
                if pick == Pick::Stay {
                    self.paint_menu();
                }
                return self.pick(pick);
            }
            Event::EnterNotify(e) if e.mode == NotifyMode::NORMAL => {
                self.menu.as_mut()?.closes = None;
            }
            Event::LeaveNotify(e) if e.mode == NotifyMode::NORMAL => {
                let now = self.clock.elapsed().as_secs_f64();
                self.menu.as_mut()?.closes = Some(now + MENU_PATIENCE);
            }
            Event::PropertyNotify(e)
                if [atoms._NET_CLIENT_LIST_STACKING, atoms._NET_CLIENT_LIST, atoms._NET_ACTIVE_WINDOW]
                    .contains(&e.atom) =>
            {
                self.buried = true;
                self.app.windows_moved();
                if e.atom == atoms._NET_ACTIVE_WINDOW {
                    self.idle_checked = f64::NEG_INFINITY; // auch das Vollbild gleich nachsehen
                    if self.menu.as_ref().is_some_and(|m| !m.watched) {
                        self.close_menu(); // jemand hat woanders hingeklickt
                    }
                }
            }
            // Etwa ein fremdes Fenster, das zwischen Frage und Antwort zuging.
            Event::Error(e) => log::line(&format!("X-Server: {:?} bei {:?}", e.error_kind, e.request_name)),
            _ => {}
        }
        None
    }

    fn move_mouse(&mut self, x: i16, y: i16) {
        self.mouse = Point::new(f64::from(x) / self.layout.scale, f64::from(y) / self.layout.scale);
    }

    /// Der Clawd, dessen Figur in `window` steht.
    fn pet_at(&self, window: Window) -> Option<usize> {
        self.pets.iter().find(|p| p.body.id() == window).map(|p| p.id)
    }

    fn let_go(&mut self) {
        if let Some(id) = self.held.take() {
            let now = self.now();
            self.app.release(id, now);
        }
    }

    fn tick(&mut self) -> Tick {
        let instant = Instant::now();
        let real = instant.duration_since(self.clock).as_secs_f64();
        let dt = real - self.last;
        self.last = real;
        self.meter.frame(instant, cpu_seconds);
        let now = real + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset);
        if real - self.idle_checked >= 1.0 {
            self.idle_checked = real;
            self.check_desktop();
        }
        // Der Selbsttest darf nicht von der Kaffeepause abhängen.
        let idle = self.selftest.as_ref().map_or(self.idle, SelfTest::idle);
        if real - self.screens_checked >= SCREEN_CHECK {
            self.screens_checked = real;
            self.check_screens(now);
        }
        if let Some((x, y, pressed)) = screens::mouse(&self.x11) {
            self.move_mouse(x, y);
            if !pressed {
                self.let_go(); // das Loslassen selbst ging verloren, etwa weil das Fenster verschwand
            }
        }
        if self.menu.as_ref().is_some_and(|m| !m.watched && m.closes.is_some_and(|at| real > at)) {
            self.close_menu();
        }
        if self.app.scan_due(now) {
            let started = Instant::now();
            self.app.set_windows(&scan::visible_windows(&self.x11, self.layout.scale), now);
            self.trace_scan(started.elapsed().as_secs_f64(), now);
        }
        let frame = self.app.frame(now, dt, self.mouse, idle);
        self.show(&frame.pets);
        if self.buried && real - self.raised_at >= RAISE_GAP {
            self.buried = false;
            self.raised_at = real;
            self.raise();
        }

        if let Some(test) = &mut self.selftest
            && let Some(failures) = test.poll(&mut self.app, self.sys.as_mut(), real)
        {
            return Tick::End(match (failures, self.window_faults) {
                (0, 0) => Ok(()),
                (_, faults) => Err(format!("Der Selbsttest fand {failures} Fehler und {faults} falsche Fenster.")),
            });
        }
        if self.seconds.is_some_and(|limit| self.meter.elapsed(instant) >= limit) {
            println!("{}", self.meter.report(Instant::now(), cpu_seconds()));
            return Tick::End(Ok(()));
        }
        Tick::Go(frame.fps)
    }

    /// Leerlauf, Vollbild und ausgeschaltete Bildschirme.
    fn check_desktop(&mut self) {
        self.idle = screens::idle_seconds(&self.x11).unwrap_or(self.desktop_idle);
        self.displays_off = screens::displays_off(&self.x11);
        let fullscreen = screens::fullscreen_monitor(&self.x11, &self.layout.monitors);
        if fullscreen != self.fullscreen {
            log::line(&format!("Vollbild vorne: {fullscreen:?}"));
            self.fullscreen = fullscreen;
        }
    }

    /// Wie die Mac-App: alle 10 s Zahl und mittlere Dauer der Fensterabfragen ins Protokoll.
    fn trace_scan(&mut self, took: f64, now: f64) {
        let (count, total, next) = &mut self.scans;
        *count += 1;
        *total += took;
        if log::enabled() && now >= *next {
            log::line(&format!("window scans: {count}, avg {:.2} ms", *total / f64::from(*count) * 1000.0));
            *next = now + 10.0;
        }
    }

    /// Neue Bildschirme, neuer Maßstab oder ein anderer Compositor; dazu das Menü der Leiste, das sich auch
    /// durch Clawd selbst ändert (er legt sich hin) oder durch einen Hook, den jemand von Hand austrägt.
    fn check_screens(&mut self, now: f64) {
        self.refresh_tray();
        let layout = screens::layout(&self.x11);
        if layout != self.layout {
            log::line(&format!("Bildschirme: Maßstab {}, {:?}", layout.scale, layout.screens));
            self.app.set_screens(layout.screens.clone(), layout.scale, now);
            self.layout = layout;
        }
        let hard = !self.x11.composited();
        if hard != self.hard {
            log::line(if hard { "ohne Compositor: harte Kanten" } else { "mit Compositor: weiche Kanten" });
            self.hard = hard;
            for pet in &mut self.pets {
                pet.body.set_hard(hard);
                pet.bubble.set_hard(hard);
            }
        }
    }

    /// Bringt die Fenster auf den Stand des Bildes: neue Clawds bekommen Fenster, fortgeschickte verlieren sie.
    fn show(&mut self, frames: &[PetFrame]) {
        self.pets.retain(|p| frames.iter().any(|f| f.id == p.id));
        for f in frames {
            let index = match self.pets.iter().position(|p| p.id == f.id) {
                Some(i) => i,
                None => match self.open(f.id) {
                    Ok(windows) => {
                        self.pets.push(windows);
                        self.pets.len() - 1
                    }
                    Err(e) => {
                        log::line(&e);
                        continue;
                    }
                },
            };
            let pet = &mut self.pets[index];
            // Versteckt, aber auf dem Stand: Nach dem Vollbild zeigt er gleich das richtige Bild.
            let hidden = self.fullscreen.is_some_and(|screen| screen.holds_center_of(&f.body));
            let body = (!hidden).then_some(&f.body);
            let bubble = f.overlay.as_ref().filter(|_| !hidden).map(|o| &o.rect);
            pet.body.paint(f.body, f.body_image.as_ref());
            pet.body.set_shown(body.is_some());
            if let Some(overlay) = &f.overlay {
                pet.bubble.paint(overlay.rect, overlay.image.as_ref());
            }
            pet.bubble.set_shown(bubble.is_some());
            if self.selftest.is_some() {
                let mut faults = pet.body.faults(body);
                faults.extend(pet.bubble.faults(bubble));
                for fault in &faults {
                    log::line(&format!("selftest ✗ Fenster von Clawd {}: {fault}", f.id));
                }
                self.window_faults += usize::from(!faults.is_empty());
            }
        }
    }

    fn open(&self, id: usize) -> Result<PetWindows, String> {
        let body = Glass::new(&self.x11, Touch::Figure, self.hard)?;
        let bubble = Glass::new(&self.x11, Touch::Never, self.hard)?;
        Ok(PetWindows { id, body, bubble })
    }

    fn raise(&self) {
        for pet in &self.pets {
            pet.body.raise();
            pet.bubble.raise();
        }
        if let Some(menu) = &self.menu {
            menu.glass.raise();
        }
    }

    /// Öffnet das Menü eines Clawds beim Mauszeiger. Der Takt läuft dabei weiter.
    fn open_menu(&mut self, pet: usize) {
        let entries = self.app.menu(Some(pet), self.sys.as_mut());
        let popup = Popup::new(&entries, self.mouse, screen_near(&self.layout.screens, self.mouse).visible);
        let glass = match Glass::new(&self.x11, Touch::Everywhere, self.hard) {
            Ok(glass) => glass,
            Err(e) => return log::line(&e),
        };
        let id = glass.id();
        let closes = Some(self.clock.elapsed().as_secs_f64() + MENU_WELCOME);
        self.menu = Some(OpenMenu { popup, glass, keys: menu_keys(&self.x11), watched: false, closes });
        self.paint_menu();
        let watched = self.grab(id).unwrap_or(false);
        log::line(if watched { "Menü offen" } else { "Menü offen, Klicks daneben sieht Clawd nicht" });
        if let Some(menu) = &mut self.menu {
            menu.watched = watched;
        }
    }

    /// Solange das Menü offen ist, gehen Maus und Tasten dorthin, damit ein Klick daneben und Escape es
    /// schließen. `true`: Klicks daneben kommen an. Unter Wayland bekäme Clawd sie auch so nicht, und das
    /// Festhalten verschluckte nur, dass die Maus das Menü verlässt.
    fn grab(&self, window: Window) -> Option<bool> {
        if self.x11.wayland {
            return Some(false);
        }
        let (conn, now) = (&self.x11.conn, x11rb::CURRENT_TIME);
        let events = EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION;
        let mode = GrabMode::ASYNC;
        let pointer = conn.grab_pointer(false, window, events, mode, mode, x11rb::NONE, x11rb::NONE, now).ok()?;
        let grabbed = pointer.reply().ok()?.status == GrabStatus::SUCCESS;
        let _ = conn.grab_keyboard(false, window, now, mode, mode).ok()?.reply();
        Some(grabbed)
    }

    fn paint_menu(&mut self) {
        let Some(menu) = &mut self.menu else { return };
        let (rect, scale) = (menu.popup.rect(), self.layout.scale);
        let image = render::popup::draw(&menu.popup, self.dark, scale);
        let px = |v: f64| (v * scale).round() as i32;
        let place = PixelRect { x: px(rect.x), y: px(rect.y), w: image.width, h: image.height };
        menu.glass.paint(place, Some(&image));
        menu.glass.set_shown(true);
    }

    fn close_menu(&mut self) {
        if self.menu.take().is_some() {
            let _ = self.x11.conn.ungrab_pointer(x11rb::CURRENT_TIME);
            let _ = self.x11.conn.ungrab_keyboard(x11rb::CURRENT_TIME);
        }
    }

    fn pick(&mut self, pick: Pick) -> Option<Result<(), String>> {
        match pick {
            Pick::Stay => None,
            Pick::Close => {
                self.close_menu();
                None
            }
            Pick::Choose(action) => {
                self.close_menu();
                self.choose(action)
            }
        }
    }

    /// Führt einen Menüpunkt aus. `Some`: Clawd endet.
    fn choose(&mut self, action: MenuAction) -> Option<Result<(), String>> {
        let now = self.now();
        match self.app.choose(action, now, self.sys.as_mut()) {
            Outcome::Quit => return Some(Ok(())),
            Outcome::Failed(text) => {
                // In einem eigenen Faden, damit Clawd dabei nicht stehen bleibt.
                std::thread::spawn(move || alert(&text));
            }
            Outcome::Done => {}
        }
        self.refresh_tray();
        None
    }

    fn refresh_tray(&mut self) {
        if let Some(tray) = &self.tray {
            tray.set_entries(self.app.menu(None, self.sys.as_mut()));
        }
    }
}

/// Welche Tasten auf dieser Tastatur das Menü bedienen.
fn menu_keys(x11: &X11) -> Vec<(Keycode, Key)> {
    let setup = x11.conn.setup();
    let count = setup.max_keycode - setup.min_keycode + 1;
    let map = x11.conn.get_keyboard_mapping(setup.min_keycode, count).ok().and_then(|c| c.reply().ok());
    let Some(map) = map else { return Vec::new() };
    let key = |sym: u32| match sym {
        0xff1b => Some(Key::Escape),
        0xff52 => Some(Key::Up),
        0xff54 => Some(Key::Down),
        0xff0d | 0xff8d => Some(Key::Enter), // auch die auf dem Ziffernblock
        _ => None,
    };
    let codes = map.keysyms.chunks(usize::from(map.keysyms_per_keycode).max(1)).zip(setup.min_keycode..=u8::MAX);
    codes.filter_map(|(syms, code)| Some((code, syms.iter().find_map(|&s| key(s))?))).collect()
}

/// `--claude-hooks`: ein- oder austragen (`Some`) oder nur nachsehen; gibt die Zeile wie die Mac-App zurück.
pub fn claude_hooks(change: Option<bool>) -> Result<String, String> {
    let mut sys = LinuxSystem::new();
    if let Some(on) = change {
        sys.set_hooks(on)?;
    }
    Ok(hooks::status_line(&sys.hook_events()))
}

/// `--hook`: Claude Codes Eingabe als eine Zeile an das laufende Clawd. Still, auch wenn keins läuft.
pub fn forward_hook(input: &str) {
    let Ok(json) = serde_json::from_str(input) else { return };
    if let Some(event) = ClaudeEvent::from_hook_json(&json) {
        send(&Message::Claude(event));
    }
}

fn send(message: &Message) {
    if let Some(folder) = inbox::folder() {
        inbox::send(&folder, &message.line());
    }
}

/// `--install`: Clawd in den Benutzerordner legen und ins Startmenü eintragen.
pub fn install() -> Result<String, String> {
    LinuxSystem::new().install()
}

/// `--uninstall`: alles davon wieder entfernen.
pub fn uninstall() -> Result<String, String> {
    LinuxSystem::new().uninstall()
}

/// Eine Meldung für Menschen, wenn keine Konsole zuhört (etwa beim Start aus dem Startmenü).
pub fn alert(text: &str) {
    if !bus::notify(text) {
        eprintln!("{text}");
    }
}
