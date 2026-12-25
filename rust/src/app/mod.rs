//! Die App-Schicht: treibt die Welt aus `core`, ohne selbst mit dem Betriebssystem zu sprechen.
//!
//! Pro Bild sagt sie der System-Schicht, wo das Fenster jedes Clawds und seiner Blase hingehört und
//! welches Bild neu gemalt werden muss (wie `Pet.render` und `updateOverlay` der Mac-App). Menüpunkte
//! führt sie selbst aus; was das System erledigen muss (Einstellungen speichern, Hooks, Autostart),
//! geht über den schmalen Trait `System`. Pixel sind Gerätepixel: Punkte mal `scale`.

pub mod log;
pub mod mask;
pub mod message;
pub mod popup;
pub mod selftest;
mod view;

use crate::core::geometry::{Point, Screen};
use crate::core::ledges::WindowInfo;
use crate::core::pet::Pet;
use crate::core::settings::Settings;
use crate::core::trace;
use crate::core::world::{MenuAction, MenuEntry, World};
use crate::render::Canvas;
use message::Message;
use view::PetView;

/// Was nur das Betriebssystem kann. Fehlertexte sind für Menschen und auf Deutsch.
pub trait System {
    fn save_settings(&mut self, settings: &Settings);
    /// Stehen Clawds Einträge in Claude Codes Einstellungen?
    fn hooks_installed(&mut self) -> bool;
    fn set_hooks(&mut self, on: bool) -> Result<(), String>;
    /// Nach einem Umzug von Clawd die Einträge auf den neuen Ort bringen (nur wenn nötig).
    fn refresh_hooks(&mut self);
    fn autostart(&mut self) -> bool;
    fn set_autostart(&mut self, on: bool) -> Result<(), String>;
}

/// Ein System nur im Speicher: für den Selbsttest und für Tests.
#[derive(Clone, Debug, Default)]
pub struct DrySystem {
    pub saved: Option<Settings>,
    pub saves: usize,
    pub hooks: bool,
    /// Lässt `set_hooks` scheitern, etwa wie bei einer kaputten `settings.json`.
    pub hooks_fail: bool,
    pub refreshes: usize,
    pub autostart: bool,
}

impl System for DrySystem {
    fn save_settings(&mut self, settings: &Settings) {
        self.saved = Some(settings.clone());
        self.saves += 1;
    }

    fn hooks_installed(&mut self) -> bool {
        self.hooks
    }

    fn set_hooks(&mut self, on: bool) -> Result<(), String> {
        if self.hooks_fail {
            return Err("Claude Codes Einstellungen ließen sich nicht lesen.".to_string());
        }
        self.hooks = on;
        Ok(())
    }

    fn refresh_hooks(&mut self) {
        self.refreshes += 1;
    }

    fn autostart(&mut self) -> bool {
        self.autostart
    }

    fn set_autostart(&mut self, on: bool) -> Result<(), String> {
        self.autostart = on;
        Ok(())
    }
}

/// Ein Rechteck in Gerätepixeln.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl PixelRect {
    /// Liegt die Mitte von `other` in diesem Rechteck (etwa: steht ein Clawd auf diesem Bildschirm)?
    pub fn holds_center_of(&self, other: &PixelRect) -> bool {
        let (cx, cy) = (i64::from(other.x) + i64::from(other.w) / 2, i64::from(other.y) + i64::from(other.h) / 2);
        let (x, y) = (i64::from(self.x), i64::from(self.y));
        (x..x + i64::from(self.w)).contains(&cx) && (y..y + i64::from(self.h)).contains(&cy)
    }
}

/// Das Fenster für Blase und Effekte eines Clawds; `image` nur, wenn es neu gemalt wurde.
pub struct OverlayFrame {
    pub rect: PixelRect,
    pub image: Option<Canvas>,
}

/// Was die System-Schicht für einen Clawd in diesem Bild tun muss.
pub struct PetFrame {
    pub id: usize,
    pub body: PixelRect,
    /// Nur, wenn sich die Pose, die Größe oder der Maßstab geändert hat.
    pub body_image: Option<Canvas>,
    /// Fängt sein Fenster gerade die Maus? Sonst gehen Klicks durch.
    pub catching: bool,
    /// `None`: Blasenfenster verstecken.
    pub overlay: Option<OverlayFrame>,
}

pub struct Frame {
    /// So viele Bilder pro Sekunde braucht der lebhafteste Clawd gerade.
    pub fps: f64,
    pub pets: Vec<PetFrame>,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Done,
    Quit,
    /// Das System konnte es nicht; der Text gehört in eine Meldung.
    Failed(String),
}

/// Wie oft gemalt wurde (für den Selbsttest: die Blase selten, der Kringel oft).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub overlay_draws: u64,
    pub star_turns: u64,
}

/// Was alle Ansichten in einem Bild brauchen.
pub(crate) struct Look<'a> {
    pub scale: f64,
    pub dark: bool,
    pub screens: &'a [Screen],
}

pub struct App {
    world: World,
    views: Vec<PetView>,
    scale: f64,
    dark: bool,
    stats: Stats,
}

impl App {
    /// Unter Windows ist der Haken „Bei Claude Code mitdenken“ dasselbe wie Clawds Einträge in Claude Codes
    /// Einstellungen. Stehen sie drin, kommen sie nach einem Umzug auf den neuen Ort.
    pub fn new(
        settings: Settings,
        screens: Vec<Screen>,
        scale: f64,
        dark: bool,
        seed: u64,
        sys: &mut dyn System,
    ) -> App {
        let installed = sys.hooks_installed();
        if installed {
            sys.refresh_hooks();
        }
        let settings = Settings { follow_claude: installed, ..settings };
        App { world: World::new(settings, screens, seed), views: Vec::new(), scale, dark, stats: Stats::default() }
    }

    /// Ein Bild: die Welt bewegen und sagen, was die Fenster zeigen.
    pub fn frame(&mut self, now: f64, dt: f64, mouse: Point, idle: f64) -> Frame {
        let fps = self.world.tick(now, dt, mouse, idle);
        let mut old = std::mem::take(&mut self.views);
        let look = Look { scale: self.scale, dark: self.dark, screens: self.world.screens() };
        let mut pets = Vec::with_capacity(self.world.pets().len());
        for pet in self.world.pets() {
            let mut view = match old.iter().position(|v| v.id == pet.id()) {
                Some(i) => old.swap_remove(i),
                None => PetView::new(pet.id()),
            };
            pets.push(view.update(pet, now, mouse, &look, &mut self.stats));
            self.views.push(view);
        }
        for line in trace::take() {
            log::line(&line);
        }
        Frame { fps, pets }
    }

    pub fn scan_due(&self, now: f64) -> bool {
        self.world.scan_due(now)
    }

    pub fn set_windows(&mut self, windows: &[WindowInfo], now: f64) {
        self.world.set_windows(windows, now);
    }

    /// Es könnten jetzt andere Fenster zu sehen sein: beim nächsten Bild danach fragen.
    pub fn windows_moved(&mut self) {
        self.world.windows_moved();
    }

    /// Hält gerade jemand einen Clawd mit der Maus hoch?
    pub fn is_dragging(&self) -> bool {
        self.world.pets().iter().any(Pet::is_dragging)
    }

    /// Neue Bildschirme oder ein neuer Maßstab: wer im Leeren steht, fällt neu herein; alles wird neu gemalt.
    pub fn set_screens(&mut self, screens: Vec<Screen>, scale: f64, now: f64) {
        if scale != self.scale {
            self.scale = scale;
            self.views.clear();
        }
        self.world.set_screens(screens, now);
    }

    /// Hell oder dunkel: die Blasen bekommen die passenden Farben.
    pub fn set_dark(&mut self, dark: bool) {
        if dark != self.dark {
            self.dark = dark;
            self.views.iter_mut().for_each(PetView::forget_overlay);
        }
    }

    pub fn message(&mut self, message: Message, now: f64) {
        match message {
            Message::Claude(event) => self.world.handle_claude(&event, now),
            Message::Call => self.world.perform(MenuAction::CallAll, now),
        }
    }

    pub fn press(&mut self, pet: usize, now: f64, p: Point) {
        self.world.press(pet, now, p);
    }

    pub fn drag(&mut self, pet: usize, now: f64, p: Point) {
        self.world.drag(pet, now, p);
    }

    pub fn release(&mut self, pet: usize, now: f64) {
        self.world.release(pet, now);
    }

    /// Das Menü der Leiste (`None`) oder eines Clawds. Vorher wird der Haken „Mitdenken“ mit den Einträgen
    /// abgeglichen, die jemand inzwischen von Hand ein- oder ausgetragen haben könnte.
    pub fn menu(&mut self, for_pet: Option<usize>, sys: &mut dyn System) -> Vec<MenuEntry> {
        if sys.hooks_installed() != self.world.settings().follow_claude {
            self.world.perform(MenuAction::ToggleClaude, 0.0);
        }
        self.world.menu(for_pet, sys.autostart())
    }

    /// Führt einen Menüpunkt aus und speichert, was sich an den Einstellungen geändert hat.
    pub fn choose(&mut self, action: MenuAction, now: f64, sys: &mut dyn System) -> Outcome {
        match action {
            MenuAction::Quit => return Outcome::Quit,
            MenuAction::StartAtLogin => {
                let on = !sys.autostart();
                return match sys.set_autostart(on) {
                    Ok(()) => Outcome::Done,
                    Err(message) => Outcome::Failed(message),
                };
            }
            MenuAction::ToggleClaude => {
                if let Err(message) = sys.set_hooks(!self.world.settings().follow_claude) {
                    return Outcome::Failed(message);
                }
            }
            _ => {}
        }
        let before = self.world.settings();
        self.world.perform(action, now);
        let after = self.world.settings();
        if after != before {
            sys.save_settings(&after);
        }
        Outcome::Done
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn stats(&self) -> Stats {
        self.stats
    }

    pub fn reset_stats(&mut self) {
        self.stats = Stats::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::claude::{ClaudeEvent, EventKind};
    use crate::core::geometry::Rect;
    use crate::core::world::MenuEntry;

    const DT: f64 = 1.0 / 60.0;

    fn screen() -> Screen {
        Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 0.0, 1440.0, 860.0) }
    }

    /// Eine App im Takt von 60 Bildern pro Sekunde.
    struct Run {
        app: App,
        sys: DrySystem,
        now: f64,
        mouse: Point,
    }

    impl Run {
        fn new(pets: usize, hooks: bool) -> Run {
            let mut sys = DrySystem { hooks, ..DrySystem::default() };
            let settings = Settings { pet_count: pets, ..Settings::default() };
            let app = App::new(settings, vec![screen()], 1.0, true, 7, &mut sys);
            Run { app, sys, now: 0.0, mouse: Point::new(5.0, 5.0) }
        }

        fn frame(&mut self) -> Frame {
            self.now += DT;
            self.app.frame(self.now, DT, self.mouse, 0.0)
        }

        fn frames(&mut self, seconds: f64) -> Vec<Frame> {
            (0..(seconds / DT).round() as usize).map(|_| self.frame()).collect()
        }

        fn choose(&mut self, action: MenuAction) -> Outcome {
            self.app.choose(action, self.now, &mut self.sys)
        }

        fn first(&self) -> &crate::core::pet::Pet {
            &self.app.world().pets()[0]
        }

        fn prompt(&mut self) {
            self.app.message(Message::Claude(ClaudeEvent::new(EventKind::Prompt, "s", None)), self.now);
        }
    }

    fn checked(menu: &[MenuEntry], title: &str) -> Option<bool> {
        menu.iter().find_map(|e| match e {
            MenuEntry::Item { title: t, checked, .. } if t == title => *checked,
            _ => None,
        })
    }

    #[test]
    fn pixel_rects_know_whose_center_they_hold() {
        let screen = PixelRect { x: -1920, y: 0, w: 1920, h: 1080 };
        let inside = PixelRect { x: -1000, y: 900, w: 100, h: 65 };
        let straddling_left = PixelRect { x: -60, y: 900, w: 100, h: 65 }; // Mitte bei x = −10
        let straddling_right = PixelRect { x: -40, y: 900, w: 100, h: 65 }; // Mitte bei x = 10
        assert!(screen.holds_center_of(&inside));
        assert!(screen.holds_center_of(&straddling_left));
        assert!(!screen.holds_center_of(&straddling_right));
        assert!(!screen.holds_center_of(&PixelRect { x: -1000, y: 1060, w: 100, h: 65 }), "Mitte unter dem Rand");
    }

    #[test]
    fn frames_hand_the_trace_to_the_log() {
        let mut run = Run::new(1, false);
        run.frames(3.0);
        crate::core::trace::listen();
        run.prompt();
        run.frame();
        assert!(crate::core::trace::take().is_empty(), "das Bild hat die Zeilen abgeholt");
        crate::core::trace::stop();
    }

    #[test]
    fn first_frame_draws_the_body_only() {
        let mut run = Run::new(1, false);
        let frame = run.frame();
        assert_eq!(frame.pets.len(), 1);
        let pet = &frame.pets[0];
        assert_eq!((pet.body.w, pet.body.h), (100, 65), "Mittel bei 100 %: 20 × 13 Zellen zu 5 Pixeln");
        let image = pet.body_image.as_ref().expect("das erste Bild wird gemalt");
        assert_eq!((image.width, image.height), (100, 65));
        assert!(pet.overlay.is_none(), "ohne Blase und Effekte kein Overlay");
    }

    #[test]
    fn body_stands_on_its_feet() {
        let mut run = Run::new(1, false);
        run.frames(4.0);
        let frame = run.frame();
        let pos = run.first().pos();
        let body = frame.pets[0].body;
        assert_eq!(body.y + 12 * 5, pos.y.round() as i32, "die Fußzeile liegt auf dem Boden");
        assert_eq!(body.x + 10 * 5, pos.x.round() as i32, "mittig über ihm");
    }

    #[test]
    fn still_pose_is_not_redrawn() {
        let mut run = Run::new(1, false);
        run.frames(4.0);
        assert_eq!(run.choose(MenuAction::ToggleSleep), Outcome::Done);
        run.frames(2.0);
        for frame in run.frames(1.0) {
            assert!(frame.pets[0].body_image.is_none(), "schlafend ändert sich die Pose nicht");
        }
    }

    #[test]
    fn bubble_is_drawn_once_and_the_star_turns() {
        let mut run = Run::new(1, true);
        run.frames(4.0);
        run.prompt();
        run.frames(1.0);
        run.app.reset_stats();
        let frames = run.frames(1.5);
        assert!(frames.iter().all(|f| f.pets[0].overlay.is_some()), "die Denkblase bleibt");
        let stats = run.app.stats();
        assert!(stats.overlay_draws <= 8, "{stats:?}");
        assert!(stats.star_turns >= 10, "{stats:?}");
    }

    #[test]
    fn overlay_hides_without_bubble_and_effects() {
        let mut run = Run::new(1, false);
        run.choose(MenuAction::ToggleBubbles);
        for frame in run.frames(6.0) {
            assert!(frame.pets[0].overlay.is_none());
        }
    }

    #[test]
    fn scale_change_redraws_at_the_new_size() {
        let mut run = Run::new(1, true);
        run.frames(4.0);
        run.prompt();
        run.frames(1.0);
        run.app.set_screens(vec![screen()], 1.25, run.now);
        let frame = run.frame();
        let pet = &frame.pets[0];
        assert_eq!((pet.body.w, pet.body.h), (120, 78), "125 %: 6 Pixel pro Zelle, scharf");
        assert!(pet.body_image.as_ref().is_some_and(|c| (c.width, c.height) == (120, 78)));
        let overlay = pet.overlay.as_ref().expect("die Denkblase bleibt");
        assert_eq!((overlay.rect.w, overlay.rect.h), (275, 125));
        assert!(overlay.image.as_ref().is_some_and(|c| (c.width, c.height) == (275, 125)), "neu gemalt");
    }

    #[test]
    fn catching_follows_the_mouse() {
        let mut run = Run::new(1, false);
        run.frames(4.0);
        let pos = run.first().pos();
        run.mouse = Point::new(pos.x, pos.y - 10.0);
        assert!(run.frame().pets[0].catching, "über dem Körper");
        run.mouse = Point::new(pos.x + 300.0, pos.y - 400.0);
        assert!(!run.frame().pets[0].catching, "weit weg");
    }

    #[test]
    fn menu_toggles_save_settings() {
        let mut run = Run::new(1, false);
        assert_eq!(run.choose(MenuAction::ToggleBubbles), Outcome::Done);
        assert_eq!(run.sys.saved.as_ref().map(|s| s.thought_bubbles), Some(false));
        let saves = run.sys.saves;
        run.choose(MenuAction::ToggleSleep);
        assert_eq!(run.sys.saves, saves, "Schlafen ändert keine Einstellung");
    }

    #[test]
    fn claude_switch_installs_and_removes_hooks() {
        let mut run = Run::new(1, false);
        assert!(!run.app.world().settings().follow_claude);
        assert_eq!(run.choose(MenuAction::ToggleClaude), Outcome::Done);
        assert!(run.sys.hooks && run.app.world().settings().follow_claude);
        assert_eq!(run.sys.saved.as_ref().map(|s| s.follow_claude), Some(true));
        run.choose(MenuAction::ToggleClaude);
        assert!(!run.sys.hooks && !run.app.world().settings().follow_claude);
    }

    #[test]
    fn failed_hooks_leave_the_switch_alone() {
        let mut run = Run::new(1, false);
        run.sys.hooks_fail = true;
        let Outcome::Failed(message) = run.choose(MenuAction::ToggleClaude) else { panic!("Fehler erwartet") };
        assert!(!message.is_empty());
        assert!(!run.sys.hooks && !run.app.world().settings().follow_claude);
        assert_eq!(run.sys.saves, 0);
    }

    #[test]
    fn follow_mirrors_hooks_at_start_and_in_the_menu() {
        let mut run = Run::new(1, false);
        assert!(!run.app.world().settings().follow_claude, "Einstellung sagt an, Einträge fehlen: aus");
        run.sys.hooks = true; // von außen eingetragen, etwa mit --claude-hooks an
        let menu = run.app.menu(None, &mut run.sys);
        assert_eq!(checked(&menu, "Bei Claude Code mitdenken"), Some(true));
        assert!(run.app.world().settings().follow_claude);
    }

    #[test]
    fn start_refreshes_moved_hooks() {
        assert_eq!(Run::new(1, true).sys.refreshes, 1, "eingetragen: neuen Ort prüfen");
        assert_eq!(Run::new(1, false).sys.refreshes, 0, "nicht eingetragen: nichts anfassen");
    }

    #[test]
    fn start_at_login_toggles_autostart() {
        let mut run = Run::new(1, false);
        assert_eq!(run.choose(MenuAction::StartAtLogin), Outcome::Done);
        assert!(run.sys.autostart);
        assert_eq!(checked(&run.app.menu(None, &mut run.sys), "Beim Anmelden starten"), Some(true));
        run.choose(MenuAction::StartAtLogin);
        assert!(!run.sys.autostart);
    }

    #[test]
    fn quit_quits() {
        assert_eq!(Run::new(1, false).choose(MenuAction::Quit), Outcome::Quit);
    }

    #[test]
    fn call_brings_everyone_to_the_mouse() {
        let mut run = Run::new(3, false);
        run.frames(4.0);
        run.mouse = Point::new(700.0, 300.0);
        run.frame();
        run.app.message(Message::Call, run.now);
        let xs: Vec<f64> = run.app.world().pets().iter().map(|p| p.pos().x).collect();
        assert_eq!(xs.len(), 3);
        assert!(xs.iter().all(|x| (x - 700.0).abs() <= 30.0), "{xs:?}");
    }

    #[test]
    fn claude_messages_reach_the_world() {
        let mut run = Run::new(1, true);
        run.frames(1.0);
        run.prompt();
        assert!(run.app.world().claude_working());
    }

    #[test]
    fn removed_pets_leave_the_frame() {
        let mut run = Run::new(1, false);
        run.frames(1.0);
        run.choose(MenuAction::AddPet);
        let ids: Vec<usize> = run.frame().pets.iter().map(|p| p.id).collect();
        assert_eq!(ids.len(), 2);
        assert_ne!(ids[0], ids[1]);
        run.choose(MenuAction::RemovePet(Some(ids[1])));
        let left: Vec<usize> = run.frame().pets.iter().map(|p| p.id).collect();
        assert_eq!(left, vec![ids[0]]);
    }

    #[test]
    fn dragging_is_seen() {
        let mut run = Run::new(1, false);
        run.frames(4.0);
        let (id, at) = (run.first().id(), run.first().pos());
        assert!(!run.app.is_dragging());
        run.app.press(id, run.now, at);
        assert!(!run.app.is_dragging(), "nur gedrückt");
        run.app.drag(id, run.now, Point::new(at.x + 5.0, at.y));
        assert!(run.app.is_dragging());
        run.app.release(id, run.now);
        assert!(!run.app.is_dragging());
    }
}
