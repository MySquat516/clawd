//! Clawd unter Linux als Ganzes: Der Test startet das fertige Programm auf einem eigenen, unsichtbaren
//! Schreibtisch, bedient es mit Maus und Tasten und sieht nach, was der X-Server davon weiß.
#![cfg(target_os = "linux")]

mod bus;
mod desk;

use bus::Bus;
use clawd::core::art::ORANGE;
use desk::{Desk, wait_for};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::shape::{ConnectionExt as _, SK};
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, ImageFormat, MapState, Window};
use x11rb::protocol::xtest::ConnectionExt as _;

const PROMPT: &str = r#"{"hook_event_name":"UserPromptSubmit","session_id":"probe","prompt":"geheim"}"#;

/// Ein Schreibtisch mit einem eigenen Benutzerordner.
struct Place {
    desk: Desk,
    home: PathBuf,
}

/// Ein laufendes Clawd und sein Protokoll.
struct Run {
    child: Child,
    log: Arc<Mutex<String>>,
}

/// Ein Fenster von Clawd.
#[derive(Clone, Debug)]
struct Seen {
    id: Window,
    x: i16,
    y: i16,
    w: u16,
    h: u16,
    depth: u8,
    /// Wo es Klicks fängt.
    input: Vec<Area>,
}

/// x, y, Breite, Höhe.
type Area = (i16, i16, u16, u16);

impl Place {
    fn new(name: &str) -> Place {
        let home = std::env::temp_dir().join(format!("clawd-linux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let place = Place { desk: Desk::new("1280x800x24"), home };
        place.pointer(2, 2);
        place
    }

    /// Clawd, wie es dieser Benutzer aufruft; nichts davon berührt den echten.
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_clawd"));
        command
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("DISPLAY", &self.desk.display)
            .env("CLAWD_SOCKET_DIR", &self.home)
            .env("DBUS_SESSION_BUS_ADDRESS", format!("unix:path={}/bus", self.home.display()));
        command
    }

    fn call(&self, args: &[&str], input: &str) -> Output {
        let mut child = self
            .command(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
        child.wait_with_output().unwrap()
    }

    fn start(&self) -> Run {
        self.start_with(|command| command)
    }

    /// Startet Clawd mit einer Verbindung zu `bus`, als liefe der Desktop dahinter.
    fn start_on(&self, bus: &Bus) -> Run {
        self.start_with(|command| command.env("DBUS_SESSION_BUS_ADDRESS", &bus.address))
    }

    fn start_with(&self, change: impl Fn(&mut Command) -> &mut Command) -> Run {
        let mut child = change(&mut self.command(&["--debug"])).stdout(Stdio::piped()).spawn().unwrap();
        let log = Arc::new(Mutex::new(String::new()));
        let (lines, copy) = (BufReader::new(child.stdout.take().unwrap()).lines(), log.clone());
        std::thread::spawn(move || {
            for line in lines.map_while(Result::ok) {
                println!("{line}");
                copy.lock().unwrap().push_str(&(line + "\n"));
            }
        });
        wait_for("Clawd erscheint", 10.0, || {
            assert!(child.try_wait().unwrap().is_none(), "Clawd endet gleich wieder");
            self.windows().pop()
        });
        Run { child, log }
    }

    /// Clawds sichtbare Fenster, von hinten nach vorne.
    fn windows(&self) -> Vec<Seen> {
        let conn = &self.desk.conn;
        let children = conn.query_tree(self.desk.root).unwrap().reply().unwrap().children;
        children.into_iter().filter_map(|id| self.look(id)).collect()
    }

    fn look(&self, id: Window) -> Option<Seen> {
        let conn = &self.desk.conn;
        let class = conn.get_property(false, id, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 64).ok()?.reply().ok()?;
        let state = conn.get_window_attributes(id).ok()?.reply().ok()?;
        if class.value != b"clawd\0Clawd\0" || state.map_state != MapState::VIEWABLE {
            return None;
        }
        assert!(state.override_redirect, "nicht in Taskleiste und Alt-Tab");
        let g = conn.get_geometry(id).ok()?.reply().ok()?;
        let input = self.shape(id, SK::INPUT)?;
        Some(Seen { id, x: g.x, y: g.y, w: g.width, h: g.height, depth: g.depth, input })
    }

    fn shape(&self, id: Window, kind: SK) -> Option<Vec<Area>> {
        let areas = self.desk.conn.shape_get_rectangles(id, kind).ok()?.reply().ok()?.rectangles;
        Some(areas.iter().map(|r| (r.x, r.y, r.width, r.height)).collect())
    }

    /// Die Figur: Sie fängt Klicks, die Blase nicht.
    fn figure(&self) -> Option<Seen> {
        self.windows().into_iter().find(|w| !w.input.is_empty())
    }

    /// Die Figur, sobald sie ganz auf dem Bildschirm steht.
    fn standing(&self) -> Seen {
        let mut last = None;
        wait_for("Clawd steht", 20.0, || {
            let now = self.figure()?;
            let still = last.replace((now.x, now.y)) == Some((now.x, now.y));
            (still && now.y > 100).then_some(now)
        })
    }

    fn pointer(&self, x: i16, y: i16) {
        self.fake(6, 0, x, y); // MotionNotify
    }

    /// `kind`: 2 Taste runter, 3 Taste hoch, 4 Maustaste runter, 5 Maustaste hoch.
    fn fake(&self, kind: u8, detail: u8, x: i16, y: i16) {
        self.desk.conn.xtest_fake_input(kind, detail, 0, self.desk.root, x, y, 0).unwrap().check().unwrap();
    }

    fn click(&self, button: u8, x: i16, y: i16) {
        self.pointer(x, y);
        self.fake(4, button, 0, 0);
        self.fake(5, button, 0, 0);
    }

    fn key(&self, keysym: u32) {
        let setup = self.desk.conn.setup();
        let count = setup.max_keycode - setup.min_keycode + 1;
        let map = self.desk.conn.get_keyboard_mapping(setup.min_keycode, count).unwrap().reply().unwrap();
        let per = usize::from(map.keysyms_per_keycode);
        let at = map.keysyms.chunks(per).position(|c| c.contains(&keysym)).expect("die Taste gibt es");
        let code = setup.min_keycode + at as u8;
        self.fake(2, code, 0, 0);
        self.fake(3, code, 0, 0);
    }

    /// Öffnet das Menü mit einem Rechtsklick auf die Figur. Sie läuft vielleicht gerade, also mehrmals.
    fn open_menu(&self) -> Seen {
        wait_for("das Menü geht auf", 20.0, || {
            let pet = self.figure()?;
            self.click(3, pet.x + pet.w as i16 / 2, pet.y + pet.h as i16 / 2);
            std::thread::sleep(Duration::from_millis(150));
            self.menu()
        })
    }

    /// Das Menü ist viel größer als die Figur.
    fn menu(&self) -> Option<Seen> {
        self.windows().into_iter().find(|w| w.w > 200 && w.h > 200 && !w.input.is_empty())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

impl Run {
    fn has(&self, text: &str) -> Option<()> {
        self.log.lock().unwrap().contains(text).then_some(())
    }

    /// Wartet auf das Ende; `true`, wenn Clawd zufrieden war.
    fn end(&mut self, what: &str) -> bool {
        wait_for(what, 5.0, || self.child.try_wait().unwrap()).success()
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn clawd_is_on_the_screen() {
    let place = Place::new("figur");
    let focus = || place.desk.conn.get_input_focus().unwrap().reply().unwrap().focus;
    let before = focus();
    let _run = place.start();
    let pet = place.standing();
    assert_eq!(pet.depth, 32, "durchsichtig");
    assert!(pet.y as i32 + i32::from(pet.h) <= 800 + 2, "steht auf dem Boden: {pet:?}");
    let covered: u32 = pet.input.iter().map(|r| u32::from(r.2) * u32::from(r.3)).sum();
    let whole = u32::from(pet.w) * u32::from(pet.h);
    assert!(covered > whole / 10 && covered < whole * 3 / 4, "neben der Figur gehen Klicks durch: {covered}/{whole}");
    let conn = &place.desk.conn;
    let image = conn.get_image(ImageFormat::Z_PIXMAP, pet.id, 0, 0, pet.w, pet.h, !0).unwrap().reply().unwrap();
    let coral = image.data.chunks(4).filter(|p| p[..3] == [ORANGE.b, ORANGE.g, ORANGE.r]).count() as u32;
    assert!(coral > covered / 2, "Clawds Farbe: {coral} von {covered} Pixeln");
    assert_eq!(focus(), before, "nimmt niemandem den Fokus weg");
}

#[test]
fn without_a_compositor_the_edges_are_hard() {
    let place = Place::new("kanten");
    let _run = place.start();
    let pet = place.standing();
    assert_eq!(place.shape(pet.id, SK::BOUNDING), Some(pet.input), "kein schwarzes Rechteck um Clawd");
    // Ein Compositor meldet sich an: ab jetzt weiche Kanten.
    let me = place.desk.window(0, 0, 1, 1);
    let owner = place.desk.atom("_NET_WM_CM_S0");
    place.desk.conn.set_selection_owner(me, owner, x11rb::CURRENT_TIME).unwrap().check().unwrap();
    wait_for("weiche Kanten", 5.0, || {
        let pet = place.figure()?;
        (place.shape(pet.id, SK::BOUNDING)? == [(0, 0, pet.w, pet.h)]).then_some(())
    });
}

#[test]
fn a_second_start_calls_and_ends() {
    let place = Place::new("zweiter");
    let run = place.start();
    place.standing();
    let second = place.call(&[], "");
    assert!(second.status.success());
    wait_for("der Ruf kommt an", 3.0, || run.has("Nachricht: call"));
}

#[test]
fn claude_code_reaches_clawd() {
    let place = Place::new("hook");
    let start = Instant::now();
    let alone = place.call(&["--hook"], PROMPT);
    assert!(alone.status.success() && alone.stdout.is_empty() && alone.stderr.is_empty(), "still ohne Clawd");
    assert!(start.elapsed() < Duration::from_millis(500), "und schnell: {:?}", start.elapsed());

    let run = place.start();
    place.standing();
    let hook = place.call(&["--hook"], PROMPT);
    assert!(hook.status.success() && hook.stdout.is_empty() && hook.stderr.is_empty());
    wait_for("die Nachricht kommt an", 3.0, || run.has(r#"Nachricht: {"kind":"prompt","session":"probe"}"#));
    wait_for("die Denkblase erscheint", 5.0, || place.windows().into_iter().find(|w| w.input.is_empty()));
    assert!(run.has("geheim").is_none(), "der Text der Eingabe bleibt draußen");
}

#[test]
fn the_menu_opens_and_quits() {
    let place = Place::new("menue");
    let mut run = place.start();
    place.standing();
    let menu = place.open_menu();
    assert!(menu.x >= 0 && menu.y >= 0, "{menu:?}");
    assert!(menu.x as i32 + i32::from(menu.w) <= 1280 && menu.y as i32 + i32::from(menu.h) <= 800, "{menu:?}");
    place.key(0xff1b); // Escape
    wait_for("Escape schließt es", 3.0, || place.menu().is_none().then_some(()));

    let menu = place.open_menu();
    let (x, y) = if menu.x > 20 { (5, 5) } else { (1270, 5) };
    place.click(1, x, y);
    wait_for("ein Klick daneben schließt es", 3.0, || place.menu().is_none().then_some(()));

    let menu = place.open_menu();
    place.click(1, menu.x + 60, menu.y + menu.h as i16 - 15); // „Clawd beenden“ steht ganz unten
    assert!(run.end("Clawd endet"));
}

/// Unter Wayland kommen Klicks auf andere Programme nicht an, das Menü darf trotzdem nicht stehen bleiben.
#[test]
fn under_wayland_the_menu_closes_by_itself() {
    let place = Place::new("vonselbst");
    let _run = place.start_with(|command| command.env("WAYLAND_DISPLAY", "wayland-0"));
    place.standing();
    place.open_menu();
    place.pointer(2, 2);
    wait_for("nie betreten: zu nach einer Weile", 6.0, || place.menu().is_none().then_some(()));

    let menu = place.open_menu();
    place.pointer(menu.x + 60, menu.y + 60);
    std::thread::sleep(Duration::from_secs(5));
    let menu = place.menu().expect("offen, solange die Maus darin ist");
    place.pointer(if menu.x > 20 { 2 } else { 1278 }, 2);
    wait_for("verlassen: zu", 3.0, || place.menu().is_none().then_some(()));
}

#[test]
fn the_menu_changes_and_remembers() {
    let place = Place::new("wahl");
    let _run = place.start();
    place.standing();
    let menu = place.open_menu();
    place.click(1, menu.x + 60, menu.y + 15); // „Neuer Clawd“ steht ganz oben
    let figures = || place.windows().iter().filter(|w| !w.input.is_empty()).count();
    wait_for("zwei Clawds", 5.0, || (figures() == 2).then_some(()));
    let settings = place.home.join(".config/clawd/settings.json");
    wait_for("gemerkt", 3.0, || std::fs::read_to_string(&settings).ok()?.contains("\"petCount\": 2").then_some(()));
}

#[test]
fn he_can_be_carried() {
    let place = Place::new("ziehen");
    let _run = place.start();
    place.standing();
    let carried = wait_for("Clawd hängt an der Maus", 20.0, || {
        let pet = place.figure()?;
        place.pointer(pet.x + pet.w as i16 / 2, pet.y + pet.h as i16 / 2);
        place.fake(4, 1, 0, 0);
        for step in 1..=20 {
            place.pointer(600 + step, 300 - step);
            std::thread::sleep(Duration::from_millis(15));
        }
        std::thread::sleep(Duration::from_millis(100));
        let pet = place.figure()?;
        let (dx, dy) = (pet.x + pet.w as i16 / 2 - 620, pet.y + pet.h as i16 / 2 - 280);
        if dx.abs() < 40 && dy.abs() < 60 {
            return Some(pet);
        }
        place.fake(5, 1, 0, 0);
        None
    });
    place.fake(5, 1, 0, 0);
    wait_for("losgelassen fällt er", 5.0, || (place.figure()?.y > carried.y + 100).then_some(()));
}

#[test]
fn he_hides_behind_full_screen() {
    let place = Place::new("vollbild");
    let _run = place.start();
    place.standing();
    let film = place.desk.window(0, 0, 1280, 800);
    let full = place.desk.atom("_NET_WM_STATE_FULLSCREEN");
    place.desk.set(film, "_NET_WM_STATE", AtomEnum::ATOM, &[full]);
    place.desk.stack(&[film]);
    wait_for("versteckt", 4.0, || place.windows().is_empty().then_some(()));
    place.desk.set(film, "_NET_WM_STATE", AtomEnum::ATOM, &[]);
    wait_for("wieder da", 4.0, || place.figure());
    let order = place.desk.conn.query_tree(place.desk.root).unwrap().reply().unwrap().children;
    let at = |id| order.iter().position(|&w| w == id);
    assert!(at(place.figure().unwrap().id) > at(film), "und vor dem Fenster");
}

#[test]
fn he_stays_in_front_of_new_windows() {
    let place = Place::new("vorne");
    let _run = place.start();
    place.standing();
    let window = place.desk.window(0, 0, 1280, 800);
    place.desk.stack(&[window]);
    wait_for("wieder ganz vorne", 3.0, || {
        let order = place.desk.conn.query_tree(place.desk.root).unwrap().reply().unwrap().children;
        let at = |id| order.iter().position(|&w| w == id);
        (at(place.figure()?.id) > at(window)).then_some(())
    });
}

#[test]
fn he_goes_quietly_when_the_desktop_goes() {
    let mut place = Place::new("abmelden");
    let mut run = place.start();
    place.standing();
    place.desk.kill();
    assert!(run.end("Clawd endet mit dem X-Server"));
}

#[test]
fn without_a_screen_he_says_so() {
    let place = Place::new("ohne");
    let out = place.command(&[]).env_remove("DISPLAY").output().unwrap();
    assert!(!out.status.success());
    let text = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(text.contains("X11"), "{text}");
}

#[test]
fn he_needs_little_power() {
    let place = Place::new("last");
    let out = place.call(&["--probe", "6"], "");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    let load = text.split("Rechenlast ").nth(1).and_then(|t| t.split(' ').next()?.parse::<f64>().ok());
    // Ungeschliffen gebaut und neben anderen Tests; durchdrehen wären 100 %.
    assert!(load.is_some_and(|l| l < 40.0), "{text}");
}

#[test]
fn the_self_test_passes() {
    let place = Place::new("selbsttest");
    let out = place.call(&["--selftest", "--debug"], "");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{text}");
    assert!(!text.contains('✗'), "{text}");
}

#[test]
fn the_tray_shows_the_menu() {
    let (place, bus) = (Place::new("leiste"), Bus::new());
    let tray = bus.tray();
    let mut run = place.start_on(&bus);
    let item = tray.item(5.0);
    let titles: Vec<String> = item.menu().into_iter().map(|(_, title, _)| title).collect();
    assert_eq!(titles.first().map(String::as_str), Some("Neuer Clawd"), "{titles:?}");
    assert!(titles.iter().any(|t| t == "Größe") && titles.iter().any(|t| t == "Groß"), "{titles:?}");
    assert!(item.icon_sizes().contains(&(22, 22)), "{:?}", item.icon_sizes());

    let checked = |title: &str| item.menu().into_iter().find(|(_, t, _)| t == title).unwrap().2;
    assert!(checked("Mittel") && !checked("Groß"));
    item.choose("Groß");
    wait_for("der Haken wandert", 5.0, || (checked("Groß") && !checked("Mittel")).then_some(()));
    item.choose("Clawd beenden");
    assert!(run.end("Clawd endet"));
}

#[test]
fn trouble_is_shown_as_a_notification() {
    let (place, bus) = (Place::new("meldung"), Bus::new());
    let (tray, notes) = (bus.tray(), bus.notifications());
    let claude = place.home.join(".claude");
    std::fs::create_dir_all(&claude).unwrap();
    std::fs::write(claude.join("settings.json"), "{ kaputt").unwrap();
    let _run = place.start_on(&bus);
    tray.item(5.0).choose("Bei Claude Code mitdenken");
    let text = notes.recv_timeout(Duration::from_secs(5)).expect("eine Meldung erscheint");
    assert!(text.contains("settings.json"), "{text}");
    assert_eq!(std::fs::read_to_string(claude.join("settings.json")).unwrap(), "{ kaputt", "bleibt, wie sie ist");
}

#[test]
fn he_follows_the_desktop_colors() {
    let (place, bus) = (Place::new("farben"), Bus::new());
    let portal = bus.portal(2);
    let run = place.start_on(&bus);
    wait_for("am Anfang hell", 5.0, || run.has("Erscheinungsbild: hell"));
    portal.change(1);
    wait_for("dann dunkel", 5.0, || run.has("Erscheinungsbild: dunkel"));
}

#[test]
fn under_wayland_gnome_counts_the_idle_time() {
    let (place, bus) = (Place::new("leerlauf"), Bus::new());
    let _gnome = bus.gnome_idle(20 * 60 * 1000);
    let run = place.start_with(|command| {
        command.env("DBUS_SESSION_BUS_ADDRESS", &bus.address).env("WAYLAND_DISPLAY", "wayland-0")
    });
    wait_for("er weiß, dass niemand da ist", 8.0, || run.has("Leerlauf laut Desktop"));
    wait_for("und legt sich schlafen", 30.0, || run.has("→ sleep"));
}
