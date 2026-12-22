//! Die Welt mit allen Clawds (Port von `World` aus Clawd.swift, ohne Systemcode).
//!
//! Die System-Schicht liefert Zeit, Maus, Leerlauf, Bildschirme, Fensterliste und Claude-Ereignisse
//! und setzt um, was hier entsteht: wo die Clawds stehen, das Menü und die Einstellungen zum Speichern.
//! Jedes Bild: `scan_due` fragen und bei Bedarf `set_windows` geben, dann `tick`.

use super::claude::{ClaudeEvent, ClaudeWatch, EventKind, Phase, verb_for_tool};
use super::geometry::{FALLBACK_SCREEN, Point, Screen};
use super::ledges::{Ledges, WindowInfo};
use super::pet::{Pet, Senses};
use super::rng::Rng;
use super::settings::{MAX_PETS, SIZES, Settings};
use super::{trace, words};

/// Was ein Menüpunkt auslöst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuAction {
    AddPet,
    /// Diesen Clawd (`Some(id)`) oder irgendeinen (`None`) wegschicken – der letzte bleibt.
    RemovePet(Option<usize>),
    ToggleSleep,
    CallAll,
    ToggleWindows,
    ToggleBubbles,
    ToggleClaude,
    /// Klein 3, Mittel 5, Groß 7.
    SetSize(f64),
    /// Erledigt die System-Schicht; `perform` lässt es liegen.
    StartAtLogin,
    /// Erledigt die System-Schicht; `perform` lässt es liegen.
    Quit,
}

/// Ein Eintrag im Menü der Menüleiste oder im Kontextmenü eines Clawds.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuEntry {
    Item { title: String, action: MenuAction, checked: Option<bool>, enabled: bool, key: Option<char> },
    Submenu { title: String, children: Vec<MenuEntry> },
    Separator,
}

/// So lange nach dem Start eines Clawds kommt beim Programmstart der nächste dazu.
const DROP_IN_GAP: f64 = 0.8;
const MAX_DT: f64 = 1.0 / 20.0;
/// So oft vergisst Claude still gewordene Sitzungen.
const PRUNE_EVERY: f64 = 5.0;

pub struct World {
    settings: Settings,
    pets: Vec<Pet>,
    /// Clawds, die beim Start noch hereinfallen; der nächste kommt um `next_drop_in`.
    waiting: usize,
    next_drop_in: Option<f64>,
    next_pet_id: usize,
    screens: Vec<Screen>,
    ledges: Ledges,
    /// Wie viele Kanten das Protokoll zuletzt nannte; es meldet nur Änderungen.
    traced_ledges: Option<usize>,
    stale: bool,
    last_scan: f64,
    ground_moved_at: f64,
    mouse: Point,
    user_idle: f64,
    claude: ClaudeWatch,
    thinking_verb: String,
    last_claude_event: f64,
    next_prune: f64,
    rng: Rng,
}

impl World {
    /// Legt den ersten Clawd gleich an; die übrigen fallen im Abstand von 0,8 s herein.
    pub fn new(mut settings: Settings, screens: Vec<Screen>, seed: u64) -> World {
        settings.pet_count = settings.pet_count.clamp(1, MAX_PETS);
        if !SIZES.contains(&settings.unit) {
            settings.unit = 5.0;
        }
        let mut rng = Rng::new(seed);
        let thinking_verb = format!("{}…", rng.pick(words::VERBS));
        let waiting = settings.pet_count - 1;
        let mut world = World {
            settings,
            pets: Vec::new(),
            waiting,
            next_drop_in: None,
            next_pet_id: 1,
            screens,
            ledges: Ledges::default(),
            traced_ledges: None,
            stale: true,
            last_scan: f64::NEG_INFINITY,
            ground_moved_at: f64::NEG_INFINITY,
            mouse: Point::default(),
            user_idle: 0.0,
            claude: ClaudeWatch::default(),
            thinking_verb,
            last_claude_event: f64::NEG_INFINITY,
            next_prune: 0.0,
            rng,
        };
        world.add_pet();
        world
    }

    // ---- Jedes Bild ----

    /// Ein Bild: Clawds bewegen, Claude aufräumen. Gibt die Bilder pro Sekunde für den Takt zurück.
    pub fn tick(&mut self, now: f64, dt: f64, mouse: Point, user_idle: f64) -> f64 {
        let dt = dt.clamp(0.0, MAX_DT);
        self.mouse = mouse;
        self.user_idle = user_idle;
        self.drop_in_waiting(now);
        if now >= self.next_prune {
            self.next_prune = now + PRUNE_EVERY;
            self.claude.prune(now);
        }
        let follow = self.settings.follow_claude;
        let senses = Senses {
            now,
            mouse,
            user_idle,
            since_claude: now - self.last_claude_event,
            claude_working: follow && self.claude.is_working(),
            claude_needs_you: follow && self.claude.needs_you(),
            claude_verb: claude_verb(&self.claude, &self.thinking_verb),
            bubbles: self.settings.thought_bubbles,
            walk_on_windows: self.settings.walk_on_windows,
            screens: &self.screens,
            ledges: &self.ledges,
        };
        for pet in &mut self.pets {
            let news = pet.tick(&senses, dt);
            if news.ground_moved {
                self.ground_moved_at = now; // jemand zieht ein Fenster: genauer hinschauen
            }
            if news.rescan {
                self.stale = true;
            }
        }
        self.pets.iter().map(Pet::desired_fps).reduce(f64::max).unwrap_or(20.0)
    }

    fn drop_in_waiting(&mut self, now: f64) {
        if self.waiting == 0 {
            return;
        }
        let due = *self.next_drop_in.get_or_insert(now + DROP_IN_GAP);
        if now >= due {
            self.waiting -= 1;
            self.next_drop_in = Some(now + DROP_IN_GAP);
            self.add_pet();
        }
    }

    // ---- Claude Code ----

    pub fn handle_claude(&mut self, event: &ClaudeEvent, now: f64) {
        let before = self.claude.activity().cloned();
        let finished = self.claude.apply(event, now);
        let follow = self.settings.follow_claude;
        if follow && event.kind != EventKind::Idle {
            self.last_claude_event = now;
        }
        if self.claude.activity() == Some(&Phase::Thinking) && before != Some(Phase::Thinking) {
            self.thinking_verb = format!("{}…", self.rng.pick(words::VERBS)); // ein frisches Wort pro Denkphase
        }
        let (working, needs_you) = (self.claude.is_working(), self.claude.needs_you());
        trace::note(|| {
            let tool = event.tool.as_deref().map(|t| format!(" {t}")).unwrap_or_default();
            format!("claude: {}{tool} → working {working}, needs you {needs_you}", event.kind.name())
        });
        if finished && follow {
            let (working, needs_you) = (self.claude.is_working(), self.claude.needs_you());
            for pet in &mut self.pets {
                pet.celebrate(now, self.settings.thought_bubbles, working, needs_you);
            }
        }
    }

    /// Claude arbeitet, und Clawd soll mitdenken.
    pub fn claude_working(&self) -> bool {
        self.settings.follow_claude && self.claude.is_working()
    }

    pub fn claude(&self) -> &ClaudeWatch {
        &self.claude
    }

    // ---- Fenster und Bildschirme ----

    /// Soll die System-Schicht jetzt die Fensterliste holen und mit `set_windows` geben?
    /// Nur solange es zählt, und schnell nur, während ein Fenster wandert.
    pub fn scan_due(&self, now: f64) -> bool {
        if !self.settings.walk_on_windows {
            return false;
        }
        let riding = self.pets.iter().any(Pet::is_on_window);
        let flying = self.pets.iter().any(Pet::is_airborne);
        if !riding && !flying {
            return false;
        }
        let interval = if riding && now - self.ground_moved_at < 1.5 {
            1.0 / 15.0
        } else if flying {
            1.0 / 8.0
        } else {
            1.0 / 4.0
        };
        self.stale || now - self.last_scan >= interval
    }

    /// Vielleicht stehen jetzt ganz andere Fenster da (etwa auf einem anderen Space): gleich nachsehen.
    pub fn windows_moved(&mut self) {
        self.stale = true;
    }

    /// Die sichtbaren Fenster von vorne nach hinten.
    pub fn set_windows(&mut self, windows: &[WindowInfo], now: f64) {
        self.stale = false;
        self.last_scan = now;
        self.ledges = Ledges::scan(windows, &self.screens, 12.0 * self.settings.unit);
        let count = self.ledges.all().len();
        if self.traced_ledges != Some(count) {
            self.traced_ledges = Some(count);
            let all = self.ledges.all();
            trace::note(|| {
                let parts: Vec<String> =
                    all.iter().map(|l| format!("{}–{}@{}", l.min_x as i64, l.max_x as i64, l.y as i64)).collect();
                format!("ledges: {count} [{}]", parts.join(", "))
            });
        }
    }

    /// Die Bildschirme, der Hauptbildschirm zuerst. Wer danach im Leeren steht, fällt neu herein.
    pub fn set_screens(&mut self, screens: Vec<Screen>, now: f64) {
        self.screens = screens;
        self.stale = true;
        for pet in &mut self.pets {
            let spawn = spawn_point(&mut self.rng, &self.screens, self.settings.unit);
            pet.screens_changed(now, &self.screens, spawn);
        }
    }

    /// Die Bildschirme, der Hauptbildschirm zuerst.
    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    // ---- Clawds ----

    fn add_pet(&mut self) {
        let start = spawn_point(&mut self.rng, &self.screens, self.settings.unit);
        let seed = self.rng.next_u64();
        self.pets.push(Pet::new(self.next_pet_id, self.settings.unit, start, seed));
        self.next_pet_id += 1;
    }

    fn room_for_one_more(&self) -> bool {
        self.pets.len() + self.waiting < MAX_PETS
    }

    pub fn pets(&self) -> &[Pet] {
        &self.pets
    }

    /// Zum Speichern.
    pub fn settings(&self) -> Settings {
        self.settings.clone()
    }

    // ---- Maus ----

    pub fn press(&mut self, pet: usize, now: f64, p: Point) {
        if let Some(pet) = self.pets.iter_mut().find(|q| q.id() == pet) {
            pet.press(now, p);
        }
    }

    pub fn drag(&mut self, pet: usize, now: f64, p: Point) {
        let bubbles = self.settings.thought_bubbles;
        if let Some(pet) = self.pets.iter_mut().find(|q| q.id() == pet) {
            pet.drag(now, p, bubbles);
        }
    }

    pub fn release(&mut self, pet: usize, now: f64) {
        let bubbles = self.settings.thought_bubbles;
        if let Some(pet) = self.pets.iter_mut().find(|q| q.id() == pet) {
            pet.release(now, bubbles);
        }
    }

    // ---- Menü ----

    /// Das Menü der Menüleiste (`None`) oder eines Clawds; ob Clawd beim Anmelden startet, weiß nur das System.
    pub fn menu(&self, for_pet: Option<usize>, starts_at_login: bool) -> Vec<MenuEntry> {
        let many = self.pets.len() > 1;
        let all_asleep = !self.pets.is_empty() && self.pets.iter().all(Pet::is_asleep);
        let mut menu = vec![MenuEntry::Item {
            title: "Neuer Clawd".into(),
            action: MenuAction::AddPet,
            checked: None,
            enabled: self.room_for_one_more(),
            key: Some('n'),
        }];
        if many {
            let title = if for_pet.is_none() { "Einen Clawd wegschicken" } else { "Diesen Clawd wegschicken" };
            menu.push(item(title, MenuAction::RemovePet(for_pet), None));
        }
        menu.push(MenuEntry::Separator);
        let sleep = match (all_asleep, many) {
            (true, true) => "Alle aufwecken",
            (true, false) => "Aufwecken",
            (false, true) => "Alle schlafen legen",
            (false, false) => "Schlafen legen",
        };
        menu.push(item(sleep, MenuAction::ToggleSleep, None));
        menu.push(item(if many { "Alle zu mir rufen" } else { "Zu mir rufen" }, MenuAction::CallAll, None));
        menu.push(MenuEntry::Separator);
        menu.push(item("Auf Fenstern laufen", MenuAction::ToggleWindows, Some(self.settings.walk_on_windows)));
        menu.push(item("Gedankenblasen", MenuAction::ToggleBubbles, Some(self.settings.thought_bubbles)));
        menu.push(item("Bei Claude Code mitdenken", MenuAction::ToggleClaude, Some(self.settings.follow_claude)));
        let sizes = [("Klein", SIZES[0]), ("Mittel", SIZES[1]), ("Groß", SIZES[2])];
        let children = sizes.iter().map(|&(title, u)| item(title, MenuAction::SetSize(u), Some(self.settings.unit == u))).collect();
        menu.push(MenuEntry::Submenu { title: "Größe".into(), children });
        menu.push(item("Beim Anmelden starten", MenuAction::StartAtLogin, Some(starts_at_login)));
        menu.push(MenuEntry::Separator);
        menu.push(MenuEntry::Item {
            title: "Clawd beenden".into(),
            action: MenuAction::Quit,
            checked: None,
            enabled: true,
            key: Some('q'),
        });
        menu
    }

    pub fn perform(&mut self, action: MenuAction, now: f64) {
        match action {
            MenuAction::AddPet => {
                if self.room_for_one_more() {
                    self.add_pet();
                    self.settings.pet_count = self.pets.len();
                }
            }
            MenuAction::RemovePet(which) => {
                if self.pets.len() > 1 {
                    let index = match which {
                        Some(id) => self.pets.iter().position(|p| p.id() == id),
                        None => Some(self.pets.len() - 1),
                    };
                    if let Some(i) = index {
                        self.pets.remove(i);
                    }
                    self.settings.pet_count = self.pets.len();
                }
            }
            MenuAction::ToggleSleep => {
                let all_asleep = self.pets.iter().all(Pet::is_asleep);
                let bubbles = self.settings.thought_bubbles;
                for pet in &mut self.pets {
                    if all_asleep {
                        pet.wake_now(now, bubbles);
                    } else {
                        pet.sleep_now(now);
                    }
                }
            }
            MenuAction::CallAll => {
                let spread = (self.pets.len() as f64 - 1.0) * 14.0;
                let mouse = self.mouse;
                for (i, pet) in self.pets.iter_mut().enumerate() {
                    pet.drop_at(Point::new(mouse.x + i as f64 * 28.0 - spread, mouse.y), now);
                }
            }
            MenuAction::ToggleWindows => {
                self.settings.walk_on_windows = !self.settings.walk_on_windows;
                self.stale = true;
            }
            MenuAction::ToggleBubbles => self.settings.thought_bubbles = !self.settings.thought_bubbles,
            MenuAction::ToggleClaude => self.settings.follow_claude = !self.settings.follow_claude,
            MenuAction::SetSize(unit) => {
                if SIZES.contains(&unit) {
                    self.settings.unit = unit;
                    for pet in &mut self.pets {
                        pet.resize(unit);
                    }
                }
            }
            MenuAction::StartAtLogin | MenuAction::Quit => {} // erledigt die System-Schicht
        }
    }
}

fn item(title: &str, action: MenuAction, checked: Option<bool>) -> MenuEntry {
    MenuEntry::Item { title: title.into(), action, checked, enabled: true, key: None }
}

/// Die Worte in der Denkblase, während Claude arbeitet.
fn claude_verb<'a>(claude: &ClaudeWatch, thinking: &'a str) -> &'a str {
    if let Some(Phase::Tool(tool)) = claude.activity()
        && let Some(verb) = verb_for_tool(tool)
    {
        return verb;
    }
    thinking
}

/// Wo ein neuer Clawd hereinfällt: irgendwo oben über dem Hauptbildschirm.
fn spawn_point(rng: &mut Rng, screens: &[Screen], unit: f64) -> Point {
    let vf = screens.first().unwrap_or(&FALLBACK_SCREEN).visible;
    let lo = vf.x + 14.0 * unit;
    let hi = lo.max(vf.right() - 14.0 * unit);
    Point::new(rng.range(lo, hi), vf.y + 4.0 * unit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::geometry::Rect;
    use crate::core::pet::Mood;
    use crate::core::words;

    const DT: f64 = 1.0 / 60.0;

    fn screen() -> Screen {
        Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 25.0, 1440.0, 875.0) }
    }

    /// Eine Welt im Takt von 60 Bildern pro Sekunde, wie die System-Schicht sie treiben wird.
    struct Run {
        world: World,
        now: f64,
        mouse: Point,
        idle: f64,
        windows: Vec<WindowInfo>,
        scans: usize,
    }

    impl Run {
        /// `pets` Clawds, alle hereingefallen und gelandet.
        fn new(pets: usize) -> Run {
            Run::with(pets, vec![])
        }

        fn with(pets: usize, windows: Vec<WindowInfo>) -> Run {
            let settings = Settings { pet_count: pets, ..Settings::default() };
            let world = World::new(settings, vec![screen()], 7);
            let mut r = Run { world, now: 100.0, mouse: Point::new(-5000.0, -5000.0), idle: 0.0, windows, scans: 0 };
            r.run(pets as f64 * 0.8 + 3.0);
            r
        }

        fn step(&mut self) -> f64 {
            self.now += DT;
            if self.world.scan_due(self.now) {
                self.world.set_windows(&self.windows, self.now);
                self.scans += 1;
            }
            self.world.tick(self.now, DT, self.mouse, self.idle)
        }

        fn run(&mut self, seconds: f64) {
            for _ in 0..(seconds / DT).round() as usize {
                self.step();
            }
        }

        fn claude(&mut self, kind: EventKind, tool: Option<&str>) {
            self.world.handle_claude(&ClaudeEvent::new(kind, "selftest", tool), self.now);
        }

        fn perform(&mut self, action: MenuAction) {
            self.world.perform(action, self.now);
        }

        fn first(&self) -> &Pet {
            &self.world.pets()[0]
        }

        fn said(&self) -> String {
            self.first().bubble().map(|b| b.text.clone()).unwrap_or_default()
        }

        fn ids(&self) -> Vec<usize> {
            self.world.pets().iter().map(Pet::id).collect()
        }

        fn click_first(&mut self) {
            let (id, at) = (self.first().id(), self.first().pos());
            self.world.press(id, self.now, at);
            self.world.release(id, self.now + 0.05);
        }
    }

    fn titles(menu: &[MenuEntry]) -> String {
        let title = |e: &MenuEntry| match e {
            MenuEntry::Item { title, .. } | MenuEntry::Submenu { title, .. } => title.clone(),
            MenuEntry::Separator => "—".to_string(),
        };
        menu.iter().map(title).collect::<Vec<_>>().join(" | ")
    }

    fn entry<'a>(menu: &'a [MenuEntry], wanted: &str) -> &'a MenuEntry {
        let found = |e: &&MenuEntry| matches!(e, MenuEntry::Item { title, .. } | MenuEntry::Submenu { title, .. } if title == wanted);
        menu.iter().find(found).unwrap_or_else(|| panic!("kein Eintrag „{wanted}“"))
    }

    fn checked(menu: &[MenuEntry], wanted: &str) -> Option<bool> {
        match entry(menu, wanted) {
            MenuEntry::Item { checked, .. } => *checked,
            _ => None,
        }
    }

    #[test]
    fn claude_events_and_ledges_are_traced_like_the_mac_app() {
        let mut r = Run::new(1);
        crate::core::trace::listen();
        r.claude(EventKind::Prompt, None);
        r.claude(EventKind::ToolStart, Some("Read"));
        let rect = Rect::new(100.0, 500.0, 600.0, 300.0);
        let window = WindowInfo { id: 9, rect, layer: 0, alpha: 1.0, own: false };
        r.world.set_windows(&[window], r.now);
        r.world.set_windows(&[window], r.now + 0.5);
        r.world.set_windows(&[], r.now + 1.0);
        assert_eq!(
            crate::core::trace::take(),
            [
                "claude: prompt → working true, needs you false",
                "claude: toolStart Read → working true, needs you false",
                "ledges: 1 [100–700@500]",
                "ledges: 0 []",
            ]
        );
        crate::core::trace::stop();
    }

    // ---- Die Schritte aus runSelfTest der Mac-App ----

    #[test]
    fn add_pet() {
        let mut r = Run::new(1);
        r.perform(MenuAction::AddPet);
        assert_eq!(r.world.pets().len(), 2);
        assert_eq!(r.world.settings().pet_count, 2);
        assert_ne!(r.ids()[0], r.ids()[1]);
        assert!(r.world.pets()[1].is_airborne(), "fällt oben herein");
    }

    #[test]
    fn sizes() {
        let mut r = Run::new(2);
        for u in [3.0, 7.0, 5.0] {
            r.perform(MenuAction::SetSize(u));
            assert!(r.world.pets().iter().all(|p| p.unit() == u));
            assert_eq!(r.world.settings().unit, u);
        }
        r.perform(MenuAction::SetSize(4.0));
        assert_eq!(r.world.settings().unit, 5.0, "nur Klein, Mittel und Groß");
        let menu = r.world.menu(None, false);
        let MenuEntry::Submenu { children, .. } = entry(&menu, "Größe") else { panic!("Größe ist ein Untermenü") };
        assert_eq!(titles(children), "Klein | Mittel | Groß");
        assert_eq!(checked(children, "Mittel"), Some(true));
        assert_eq!(checked(children, "Groß"), Some(false));
    }

    #[test]
    fn toggle_sleep_and_wake_all_with_woken_words() {
        let mut r = Run::new(2);
        r.perform(MenuAction::ToggleSleep);
        r.run(1.5);
        assert!(r.world.pets().iter().all(Pet::is_asleep));
        r.perform(MenuAction::ToggleSleep);
        let heard: Vec<String> = r.world.pets().iter().map(|p| p.bubble().map(|b| b.text.clone()).unwrap_or_default()).collect();
        assert!(heard.iter().all(|t| words::WOKEN.contains(&t.as_str())), "{heard:?}");
        assert!(r.world.pets().iter().all(|p| !p.is_asleep()));
    }

    #[test]
    fn click_says_clicked_word() {
        let mut r = Run::new(1);
        r.click_first();
        assert!(words::CLICKED.contains(&r.said().as_str()), "{}", r.said());
    }

    #[test]
    fn call_all_drops_them_at_the_mouse() {
        let mut r = Run::new(3);
        r.mouse = Point::new(600.0, 300.0);
        r.step();
        r.perform(MenuAction::CallAll);
        let xs: Vec<f64> = r.world.pets().iter().map(|p| p.pos().x).collect();
        assert_eq!(xs, [572.0, 600.0, 628.0]);
        assert!(r.world.pets().iter().all(|p| p.is_airborne() && p.pos().y == 300.0));
        r.run(3.0);
        assert!(r.world.pets().iter().all(|p| !p.is_airborne()));
    }

    #[test]
    fn toggles() {
        type Switch = fn(&Settings) -> bool;
        let mut r = Run::new(1);
        let cases: [(MenuAction, &str, Switch); 3] = [
            (MenuAction::ToggleWindows, "Auf Fenstern laufen", |s| s.walk_on_windows),
            (MenuAction::ToggleBubbles, "Gedankenblasen", |s| s.thought_bubbles),
            (MenuAction::ToggleClaude, "Bei Claude Code mitdenken", |s| s.follow_claude),
        ];
        for (action, title, read) in cases {
            assert!(read(&r.world.settings()), "{title} ist anfangs an");
            r.perform(action);
            assert!(!read(&r.world.settings()));
            assert_eq!(checked(&r.world.menu(None, false), title), Some(false));
            r.perform(action);
            assert!(read(&r.world.settings()));
            assert_eq!(checked(&r.world.menu(None, false), title), Some(true));
        }
    }

    #[test]
    fn claude_prompt_ponders() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Ponder);
        assert!(r.said().ends_with('…'), "{}", r.said());
        assert!(r.world.claude_working());
    }

    #[test]
    fn claude_reads() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        r.claude(EventKind::ToolStart, Some("Read"));
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Ponder);
        assert_eq!(r.said(), "Liest…");
    }

    #[test]
    fn claude_asks_and_gets_answered() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        r.claude(EventKind::ToolStart, Some("AskUserQuestion"));
        r.run(1.5);
        assert!([Mood::Wave, Mood::Idle].contains(&r.first().mood()));
        assert!(words::CALLS.contains(&r.said().as_str()), "{}", r.said());
        r.claude(EventKind::ToolEnd, Some("AskUserQuestion"));
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Ponder);
    }

    #[test]
    fn bubbles_off_and_quiet_click() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        r.perform(MenuAction::ToggleBubbles);
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Ponder);
        assert!(r.first().bubble().is_none());
        r.click_first();
        assert!(r.first().bubble().is_none(), "Blasen aus: er behält es für sich");
        r.perform(MenuAction::ToggleBubbles);
        r.run(1.5);
        assert!(r.said().ends_with('…'), "{}", r.said());
    }

    #[test]
    fn claude_done_celebrates() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        r.claude(EventKind::Stop, None);
        r.run(1.5);
        assert!(words::DONE.contains(&r.said().as_str()), "{}", r.said());
        assert!(!r.world.claude().is_working());
    }

    #[test]
    fn sleep_then_prompt_keeps_sleeping() {
        let mut r = Run::new(1);
        r.perform(MenuAction::ToggleSleep);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Sleep);
        assert!(r.first().bubble().is_none());
        r.perform(MenuAction::ToggleSleep);
        r.claude(EventKind::Stop, None);
        r.run(1.5);
        assert!(!r.first().is_asleep());
    }

    #[test]
    fn claude_off_ignores_prompt() {
        let mut r = Run::new(1);
        r.perform(MenuAction::ToggleClaude);
        r.claude(EventKind::Prompt, None);
        r.run(1.5);
        assert_ne!(r.first().mood(), Mood::Ponder);
        assert!(!r.world.claude_working() && r.world.claude().is_working());
        r.perform(MenuAction::ToggleClaude);
        r.run(1.5);
        assert_eq!(r.first().mood(), Mood::Ponder);
        assert!(r.world.claude_working());
        r.claude(EventKind::Stop, None);
        r.run(1.5);
        assert!(!r.world.claude_working());
    }

    #[test]
    fn nobody_here_naps_and_claude_wakes() {
        let mut r = Run::new(2);
        r.idle = 999.0;
        r.run(1.5);
        assert!(r.world.pets().iter().all(Pet::is_asleep));
        r.claude(EventKind::Prompt, None); // etwa vom Handy aus: aufwachen und mitdenken
        r.run(1.5);
        assert!(r.world.pets().iter().all(|p| !p.is_asleep()));
        assert_eq!(r.first().mood(), Mood::Ponder);
        r.idle = 0.0;
        r.claude(EventKind::Stop, None);
        r.run(1.5);
        assert!(!r.world.claude_working());
    }

    #[test]
    fn menu_titles() {
        let mut r = Run::new(1);
        let tail = "— | Auf Fenstern laufen | Gedankenblasen | Bei Claude Code mitdenken | Größe | Beim Anmelden starten | — | Clawd beenden";
        assert_eq!(titles(&r.world.menu(None, false)), format!("Neuer Clawd | — | Schlafen legen | Zu mir rufen | {tail}"));
        r.perform(MenuAction::ToggleSleep);
        assert_eq!(titles(&r.world.menu(None, false)), format!("Neuer Clawd | — | Aufwecken | Zu mir rufen | {tail}"));
        r.perform(MenuAction::ToggleSleep);
        r.perform(MenuAction::AddPet);
        let id = r.ids()[0];
        assert_eq!(
            titles(&r.world.menu(None, false)),
            format!("Neuer Clawd | Einen Clawd wegschicken | — | Alle schlafen legen | Alle zu mir rufen | {tail}")
        );
        let menu = r.world.menu(Some(id), true);
        assert_eq!(
            titles(&menu),
            format!("Neuer Clawd | Diesen Clawd wegschicken | — | Alle schlafen legen | Alle zu mir rufen | {tail}")
        );
        assert_eq!(
            entry(&menu, "Diesen Clawd wegschicken"),
            &MenuEntry::Item {
                title: "Diesen Clawd wegschicken".into(),
                action: MenuAction::RemovePet(Some(id)),
                checked: None,
                enabled: true,
                key: None
            }
        );
        assert_eq!(checked(&menu, "Beim Anmelden starten"), Some(true));
        assert!(matches!(entry(&menu, "Neuer Clawd"), MenuEntry::Item { key: Some('n'), action: MenuAction::AddPet, .. }));
        assert!(matches!(entry(&menu, "Clawd beenden"), MenuEntry::Item { key: Some('q'), action: MenuAction::Quit, .. }));
        r.perform(MenuAction::ToggleSleep);
        assert!(titles(&r.world.menu(None, false)).contains("| Alle aufwecken |"));
    }

    #[test]
    fn remove_pet() {
        let mut r = Run::new(3);
        let [a, b, c] = r.ids()[..] else { panic!("drei Clawds") };
        r.perform(MenuAction::RemovePet(Some(b)));
        assert_eq!(r.ids(), [a, c]);
        assert_eq!(r.world.settings().pet_count, 2);
        r.perform(MenuAction::RemovePet(None));
        assert_eq!(r.ids(), [a], "ohne Angabe geht der letzte");
        r.perform(MenuAction::RemovePet(None));
        assert_eq!(r.ids(), [a], "einer bleibt immer");
        assert!(!titles(&r.world.menu(None, false)).contains("wegschicken"));
        r.run(1.0);
    }

    // ---- Dazu ----

    #[test]
    fn lost_screen_drops_him_back_in() {
        let mut r = Run::new(1);
        let before = r.first().pos();
        r.world.set_screens(vec![screen()], r.now);
        assert_eq!(r.first().pos(), before, "sein Bildschirm ist noch da");
        assert!(!r.first().is_airborne());

        let small = Screen { frame: Rect::new(0.0, 0.0, 800.0, 600.0), visible: Rect::new(0.0, 25.0, 800.0, 575.0) };
        r.world.set_windows(&[], r.now);
        r.world.set_screens(vec![small], r.now);
        assert!(r.world.scan_due(r.now), "neue Bildschirme: Fenster gleich neu abfragen");
        let p = r.first().pos();
        assert!(r.first().is_airborne());
        assert!((14.0 * 5.0..=800.0 - 14.0 * 5.0).contains(&p.x) && p.y == 25.0 + 4.0 * 5.0, "{p:?}");
        r.run(3.0);
        assert_eq!(r.first().pos().y, 600.0);
    }

    #[test]
    fn a_change_of_space_makes_a_scan_due() {
        let mut r = Run::with(1, vec![]);
        r.perform(MenuAction::CallAll); // er fällt: Fenster zählen
        r.step();
        assert!(r.first().is_airborne());
        let t = r.now;
        r.world.set_windows(&[], t);
        assert!(!r.world.scan_due(t + 0.01));
        r.world.windows_moved();
        assert!(r.world.scan_due(t + 0.01), "auf dem neuen Space stehen andere Fenster");
    }

    #[test]
    fn a_vanished_pet_is_ignored() {
        let mut r = Run::new(2);
        r.perform(MenuAction::RemovePet(Some(99))); // das Menü war offen, der Clawd ist schon weg
        assert_eq!(r.world.pets().len(), 2);
        r.world.press(99, r.now, Point::default());
        r.world.drag(99, r.now, Point::default());
        r.world.release(99, r.now);
        assert_eq!(r.world.pets().len(), 2);
    }

    #[test]
    fn scan_interval_depends_on_riding() {
        let window = WindowInfo { id: 9, rect: Rect::new(0.0, 500.0, 1440.0, 300.0), layer: 0, alpha: 1.0, own: false };
        let mut r = Run::with(1, vec![window]);
        r.perform(MenuAction::ToggleSleep);
        r.run(1.0);
        assert!(r.first().is_on_window());

        // still auf dem Fenster: viermal pro Sekunde
        let t = r.now;
        r.world.set_windows(&r.windows, t);
        assert!(!r.world.scan_due(t + 0.2) && r.world.scan_due(t + 0.26));

        // das Fenster wandert: fünfzehnmal pro Sekunde
        r.windows[0].rect.x += 40.0;
        r.world.set_windows(&r.windows, r.now);
        r.step();
        let t = r.now;
        r.world.set_windows(&r.windows, t);
        assert!(!r.world.scan_due(t + 0.05) && r.world.scan_due(t + 0.07));
        // 1,5 s nach der letzten Bewegung wieder viermal pro Sekunde
        let later = t + 1.6;
        r.world.set_windows(&r.windows, later);
        assert!(!r.world.scan_due(later + 0.07) && r.world.scan_due(later + 0.26), "nach 1,5 s wieder ruhig");

        // in der Luft: achtmal pro Sekunde, nach einem Absprung sofort
        r.perform(MenuAction::ToggleSleep);
        r.click_first();
        r.step();
        assert!(r.first().is_airborne());
        let t = r.now;
        r.world.set_windows(&r.windows, t);
        assert!(!r.world.scan_due(t + 0.1) && r.world.scan_due(t + 0.13));

        // Fenster aus: nie; wieder an: sofort
        r.perform(MenuAction::ToggleWindows);
        assert!(!r.world.scan_due(t + 1.0));
        r.perform(MenuAction::ToggleWindows);
        assert!(r.world.scan_due(t + 0.01), "gleich nach dem Einschalten");
    }

    #[test]
    fn floor_only_needs_no_window_list() {
        let mut r = Run::new(2);
        r.perform(MenuAction::ToggleSleep);
        r.run(1.0);
        let scans = r.scans;
        r.run(3.0);
        assert_eq!(r.scans, scans, "alle schlafen am Boden: keine Abfrage");
    }

    #[test]
    fn at_most_twelve() {
        let settings = Settings { pet_count: 30, ..Settings::default() };
        let world = World::new(settings, vec![screen()], 3);
        let mut r = Run { world, now: 0.0, mouse: Point::new(-5000.0, -5000.0), idle: 0.0, windows: vec![], scans: 0 };
        r.run(15.0);
        assert_eq!(r.world.pets().len(), 12);
        r.perform(MenuAction::AddPet);
        assert_eq!(r.world.pets().len(), 12);
        assert!(matches!(entry(&r.world.menu(None, false), "Neuer Clawd"), MenuEntry::Item { enabled: false, .. }));
        r.perform(MenuAction::RemovePet(None));
        r.perform(MenuAction::AddPet);
        assert_eq!(r.world.pets().len(), 12);
    }

    #[test]
    fn pets_drop_in_one_after_another() {
        let settings = Settings { pet_count: 3, ..Settings::default() };
        let world = World::new(settings, vec![screen()], 5);
        let mut r = Run { world, now: 0.0, mouse: Point::new(-5000.0, -5000.0), idle: 0.0, windows: vec![], scans: 0 };
        assert_eq!(r.world.pets().len(), 1);
        r.run(0.7);
        assert_eq!(r.world.pets().len(), 1);
        r.run(0.2);
        assert_eq!(r.world.pets().len(), 2);
        r.run(0.8);
        assert_eq!(r.world.pets().len(), 3);
        assert_eq!(r.world.settings().pet_count, 3);
    }

    #[test]
    fn clock_follows_the_busiest_pet() {
        let mut r = Run::new(2);
        r.perform(MenuAction::ToggleSleep);
        r.run(3.0);
        assert_eq!(r.step(), 20.0, "alle schlafen");
        r.perform(MenuAction::ToggleSleep);
        r.click_first();
        assert_eq!(r.step(), 60.0, "einer hüpft");
    }

    #[test]
    fn fresh_thinking_word_for_each_stretch() {
        let mut r = Run::new(1);
        let mut seen = Vec::new();
        for _ in 0..4 {
            r.claude(EventKind::Prompt, None);
            r.run(1.5);
            let verb = r.said();
            assert!(verb.ends_with('…') && words::VERBS.contains(&verb.trim_end_matches('…')), "{verb}");
            if !seen.contains(&verb) {
                seen.push(verb);
            }
            r.claude(EventKind::Stop, None);
            r.run(3.0);
        }
        assert!(seen.len() >= 2, "{seen:?}");
    }

    #[test]
    fn forgets_a_session_that_went_quiet() {
        let mut r = Run::new(1);
        r.claude(EventKind::Prompt, None);
        r.now += 590.0;
        r.step();
        assert!(r.world.claude().is_working());
        r.now += 20.0;
        r.step();
        assert!(!r.world.claude().is_working(), "Esc gedrückt, kein Stop gekommen");
    }

    #[test]
    fn a_long_pause_does_not_teleport_them() {
        let world = World::new(Settings::default(), vec![screen()], 2);
        let mut r = Run { world, now: 0.0, mouse: Point::new(-5000.0, -5000.0), idle: 0.0, windows: vec![], scans: 0 };
        let y0 = r.first().pos().y;
        r.now += 5.0;
        r.world.tick(r.now, 5.0, r.mouse, 0.0);
        assert!(r.first().pos().y - y0 < 10.0, "höchstens eine Zwanzigstelsekunde Fall: {}", r.first().pos().y);
    }

    #[test]
    fn mouse_goes_to_the_right_pet() {
        let mut r = Run::new(2);
        let b = r.ids()[1];
        let start = r.world.pets()[1].pos();
        let grab = Point::new(start.x, start.y - 25.0);
        r.world.press(b, r.now, grab);
        r.world.drag(b, r.now + 0.01, Point::new(grab.x + 100.0, grab.y - 200.0));
        let lifted = &r.world.pets()[1];
        assert!(lifted.is_pressed() && lifted.is_airborne());
        assert_eq!(lifted.pos(), Point::new(start.x + 100.0, start.y - 200.0));
        assert!(words::LIFTED.contains(&lifted.bubble().map(|b| b.text.as_str()).unwrap_or("")));
        assert!(!r.world.pets()[0].is_pressed());
        r.world.release(b, r.now + 0.02);
        assert!(!r.world.pets()[1].is_pressed());
        r.world.press(999, r.now, grab);
        assert!(r.world.pets().iter().all(|p| !p.is_pressed()), "einen Clawd 999 gibt es nicht");
    }

    #[test]
    fn idle_reminders_do_not_keep_him_awake() {
        let mut r = Run::new(1);
        r.idle = 999.0;
        r.claude(EventKind::Idle, None);
        r.run(1.5);
        assert!(r.first().is_asleep());
    }
}
