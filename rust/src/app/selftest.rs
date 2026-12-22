//! `--selftest`: jeder Menüpunkt einmal, dazu Claude-Ereignisse, und geprüft wird, was die Clawds tun
//! (wie `runSelfTest` der Mac-App). Die System-Schicht treibt App und Selbsttest im selben Takt.

use super::message::Message;
use super::{App, DrySystem, System, log};
use crate::core::claude::{ClaudeEvent, EventKind};
use crate::core::pet::{Mood, Pet};
use crate::core::words;
use crate::core::world::{MenuAction, MenuEntry};

/// Vorlauf und Wartezeit nach jedem Schritt, wie in der Mac-App.
const PAUSE: f64 = 1.5;
/// So weit stellt „nobody here: nap“ die Uhr der App vor: Claude war lange still.
const LONG_AGO: f64 = 300.0;

/// Was die Schritte sehen und ändern.
struct Ctx<'a> {
    app: &'a mut App,
    sys: &'a mut dyn System,
    /// Die Uhr der App, mit Versatz.
    now: f64,
    notes: &'a mut Notes,
}

/// Was der Selbsttest über die Schritte hinweg festhält.
#[derive(Debug, Default)]
struct Notes {
    /// Was die Clawds gleich nach der Aktion eines Schritts gesagt haben.
    heard: Vec<Option<String>>,
    idle: f64,
    offset: f64,
}

struct Step {
    name: &'static str,
    act: fn(&mut Ctx),
    expect: Option<fn(&Ctx) -> bool>,
}

pub struct SelfTest {
    notes: Notes,
    /// So viele Schritte haben ihre Aktion hinter sich; die Prüfung des letzten steht bei `due` an.
    acted: usize,
    due: Option<f64>,
    failures: usize,
    result: Option<usize>,
}

impl Default for SelfTest {
    fn default() -> Self {
        Self::new()
    }
}

impl SelfTest {
    pub fn new() -> SelfTest {
        SelfTest { notes: Notes::default(), acted: 0, due: None, failures: 0, result: None }
    }

    /// Ein System nur im Speicher, in dem Clawds Hooks als eingetragen gelten: Der Selbsttest beginnt wie die
    /// Mac-App mit „Bei Claude Code mitdenken“ und ändert nichts Echtes.
    pub fn system() -> DrySystem {
        DrySystem { hooks: true, ..DrySystem::default() }
    }

    /// Wie lange der Mensch „weg“ ist; die System-Schicht gibt das statt der echten Leerlaufzeit weiter.
    pub fn idle(&self) -> f64 {
        self.notes.idle
    }

    /// So weit die Uhr der App vorgeht; die System-Schicht zählt es auf `now` von `App::frame` auf.
    pub fn clock_offset(&self) -> f64 {
        self.notes.offset
    }

    /// Einmal pro Bild nach `App::frame`, mit der echten Uhr. Gibt die Zahl der Fehler zurück, sobald alles
    /// durch ist.
    pub fn poll(&mut self, app: &mut App, sys: &mut dyn System, now: f64) -> Option<usize> {
        if self.result.is_some() {
            return self.result;
        }
        if now < *self.due.get_or_insert(now + PAUSE) {
            return None;
        }
        let mut ctx = Ctx { app, sys, now: now + self.notes.offset, notes: &mut self.notes };
        if let Some(step) = self.acted.checked_sub(1).map(|i| &STEPS[i]) {
            let ok = step.expect.is_none_or(|expect| expect(&ctx));
            if !ok {
                self.failures += 1;
            }
            log::line(&report(step.name, ok, &ctx));
        }
        if let Some(step) = STEPS.get(self.acted) {
            ctx.now = now + ctx.notes.offset;
            (step.act)(&mut ctx);
            self.acted += 1;
            self.due = Some(now + PAUSE);
            return None;
        }
        log::line(&match self.failures {
            0 => "selftest done".to_string(),
            n => format!("selftest done: {n} ✗"),
        });
        self.result = Some(self.failures);
        self.result
    }
}

// ---- Die Schritte, wie in der Mac-App ----

const STEPS: &[Step] = &[
    Step { name: "add pet", act: |c| choose(c, MenuAction::AddPet), expect: None },
    Step { name: "size small", act: |c| choose(c, MenuAction::SetSize(3.0)), expect: None },
    Step { name: "size large", act: |c| choose(c, MenuAction::SetSize(7.0)), expect: None },
    Step { name: "size medium", act: |c| choose(c, MenuAction::SetSize(5.0)), expect: None },
    Step { name: "toggle sleep", act: |c| choose(c, MenuAction::ToggleSleep), expect: None },
    Step {
        name: "wake all",
        act: |c| {
            choose(c, MenuAction::ToggleSleep);
            c.notes.heard = c.app.world().pets().iter().map(|p| said(p).map(str::to_string)).collect();
        },
        expect: Some(|c| !c.notes.heard.is_empty() && c.notes.heard.iter().all(|h| among(words::WOKEN, h.as_deref()))),
    },
    Step { name: "click", act: click, expect: Some(|c| among(words::CLICKED, c.notes.heard[0].as_deref())) },
    Step { name: "call all", act: |c| choose(c, MenuAction::CallAll), expect: None },
    Step { name: "toggle windows", act: |c| choose(c, MenuAction::ToggleWindows), expect: None },
    Step { name: "toggle windows", act: |c| choose(c, MenuAction::ToggleWindows), expect: None },
    Step { name: "toggle bubbles", act: |c| choose(c, MenuAction::ToggleBubbles), expect: None },
    Step { name: "toggle bubbles", act: |c| choose(c, MenuAction::ToggleBubbles), expect: None },
    Step {
        // Hielt er gerade von selbst ein Nickerchen, steht noch sein „Bin wach!“ (anders als in der Mac-App).
        name: "claude prompt",
        act: |c| claude(c, EventKind::Prompt, None),
        expect: Some(|c| {
            let text = said(first(c));
            first(c).mood() == Mood::Ponder && (text.is_some_and(|t| t.ends_with('…')) || among(words::WOKEN, text))
        }),
    },
    Step {
        name: "claude reads",
        act: |c| claude(c, EventKind::ToolStart, Some("Read")),
        expect: Some(|c| first(c).mood() == Mood::Ponder && said(first(c)) == Some("Liest…")),
    },
    Step {
        // Der Kringel dreht sich, die Blase bleibt stehen.
        name: "pondering is cheap",
        act: |c| c.app.reset_stats(),
        expect: Some(|c| {
            let stats = c.app.stats();
            log::line(&format!(
                "selftest: {} bubble redraws, {} star turns in 1.5 s",
                stats.overlay_draws, stats.star_turns
            ));
            stats.overlay_draws <= 8 && stats.star_turns >= 10
        }),
    },
    Step {
        name: "claude asks",
        act: |c| claude(c, EventKind::ToolStart, Some("AskUserQuestion")),
        expect: Some(|c| matches!(first(c).mood(), Mood::Wave | Mood::Idle) && among(words::CALLS, said(first(c)))),
    },
    Step {
        name: "claude answered",
        act: |c| claude(c, EventKind::ToolEnd, Some("AskUserQuestion")),
        expect: Some(|c| first(c).mood() == Mood::Ponder),
    },
    Step {
        name: "bubbles off",
        act: |c| choose(c, MenuAction::ToggleBubbles),
        expect: Some(|c| first(c).mood() == Mood::Ponder && said(first(c)).is_none()),
    },
    // Ohne Blasen behält er es für sich.
    Step { name: "quiet click", act: click, expect: Some(|c| c.notes.heard.len() == 1 && c.notes.heard[0].is_none()) },
    Step {
        name: "bubbles on",
        act: |c| choose(c, MenuAction::ToggleBubbles),
        expect: Some(|c| said(first(c)).is_some_and(|t| t.ends_with('…'))),
    },
    Step {
        name: "claude done",
        act: |c| claude(c, EventKind::Stop, None),
        expect: Some(|c| among(words::DONE, said(first(c))) && !c.app.world().claude().is_working()),
    },
    Step {
        name: "sleep, then prompt",
        act: |c| {
            choose(c, MenuAction::ToggleSleep);
            claude(c, EventKind::Prompt, None);
        },
        expect: Some(|c| first(c).mood() == Mood::Sleep && said(first(c)).is_none()),
    },
    Step {
        name: "wake, then done",
        act: |c| {
            choose(c, MenuAction::ToggleSleep);
            claude(c, EventKind::Stop, None);
        },
        expect: Some(|c| !first(c).is_asleep()),
    },
    Step {
        name: "claude off, prompt",
        act: |c| {
            choose(c, MenuAction::ToggleClaude);
            claude(c, EventKind::Prompt, None);
        },
        expect: Some(|c| first(c).mood() != Mood::Ponder && !c.app.world().claude_working()),
    },
    Step {
        name: "claude on",
        act: |c| choose(c, MenuAction::ToggleClaude),
        expect: Some(|c| first(c).mood() == Mood::Ponder && c.app.world().claude_working()),
    },
    Step {
        name: "claude done",
        act: |c| claude(c, EventKind::Stop, None),
        expect: Some(|c| !c.app.world().claude_working()),
    },
    Step {
        name: "nobody here: nap",
        act: |c| {
            c.notes.idle = 999.0;
            c.notes.offset += LONG_AGO;
        },
        expect: Some(|c| c.app.world().pets().iter().all(Pet::is_asleep)),
    },
    Step {
        // Etwa vom Handy aus: aufwachen und mitdenken.
        name: "claude starts while you're away",
        act: |c| claude(c, EventKind::Prompt, None),
        expect: Some(|c| !c.app.world().pets().iter().any(Pet::is_asleep) && first(c).mood() == Mood::Ponder),
    },
    Step {
        name: "back, claude done",
        act: |c| {
            c.notes.idle = 0.0;
            claude(c, EventKind::Stop, None);
        },
        expect: Some(|c| !c.app.world().claude_working()),
    },
    Step {
        name: "build menus",
        act: |c| {
            let id = first(c).id();
            let status = c.app.menu(None, &mut *c.sys);
            let pet = c.app.menu(Some(id), &mut *c.sys);
            log::line(&format!("status menu: {}", titles(&status)));
            log::line(&format!("pet menu: {}", titles(&pet)));
        },
        expect: None,
    },
    Step {
        name: "remove pet",
        act: |c| {
            let last = c.app.world().pets().last().map(Pet::id);
            choose(c, MenuAction::RemovePet(last));
        },
        expect: None,
    },
];

fn choose(c: &mut Ctx, action: MenuAction) {
    c.app.choose(action, c.now, &mut *c.sys);
}

fn claude(c: &mut Ctx, kind: EventKind, tool: Option<&str>) {
    c.app.message(Message::Claude(ClaudeEvent::new(kind, "selftest", tool)), c.now);
}

/// Ein Klick auf den ersten Clawd; was er sagt, landet in `heard`.
fn click(c: &mut Ctx) {
    let (id, pos) = (first(c).id(), first(c).pos());
    c.app.press(id, c.now, pos);
    c.app.release(id, c.now);
    c.notes.heard = vec![said(first(c)).map(str::to_string)];
}

fn first<'a>(c: &'a Ctx) -> &'a Pet {
    &c.app.world().pets()[0]
}

fn said(pet: &Pet) -> Option<&str> {
    pet.bubble().map(|b| b.text.as_str())
}

fn among(list: &[&str], text: Option<&str>) -> bool {
    text.is_some_and(|t| list.contains(&t))
}

fn titles(menu: &[MenuEntry]) -> String {
    let title = |entry: &MenuEntry| match entry {
        MenuEntry::Item { title, .. } | MenuEntry::Submenu { title, .. } => title.clone(),
        MenuEntry::Separator => "—".to_string(),
    };
    menu.iter().map(title).collect::<Vec<_>>().join(" | ")
}

/// Die Protokollzeile nach jedem Schritt, wie in der Mac-App.
fn report(name: &str, ok: bool, c: &Ctx) -> String {
    let world = c.app.world();
    let settings = world.settings();
    let looks: Vec<String> = world
        .pets()
        .iter()
        .map(|p| format!("{}/{}", format!("{:?}", p.mood()).to_lowercase(), said(p).unwrap_or("-")))
        .collect();
    format!(
        "selftest {}{name}: pets {} [{}], asleep {}, unit {:?}, windows {}, bubbles {}, claude {} working {} \
         needs {}, saved count {}",
        if ok { "" } else { "✗ " },
        world.pets().len(),
        looks.join(" "),
        world.pets().iter().filter(|p| p.is_asleep()).count(),
        settings.unit,
        settings.walk_on_windows,
        settings.thought_bubbles,
        settings.follow_claude,
        world.claude().is_working(),
        world.claude().needs_you(),
        settings.pet_count,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::geometry::{Point, Rect, Screen};
    use crate::core::settings::Settings;

    const DT: f64 = 1.0 / 60.0;

    /// Treibt App und Selbsttest wie die System-Schicht mit 60 Bildern pro Sekunde; `meddle` darf vor jedem
    /// Bild dazwischenfunken. Gibt die Fehler und die Spielzeit zurück.
    fn run(seed: u64, meddle: impl Fn(&mut App)) -> (usize, f64) {
        let mut sys = SelfTest::system();
        let screen = Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 25.0, 1440.0, 875.0) };
        let mut app = App::new(Settings::default(), vec![screen], 1.0, false, seed, &mut sys);
        let mut test = SelfTest::new();
        let mut now = 0.0;
        while now < 120.0 {
            now += DT;
            meddle(&mut app);
            app.frame(now + test.clock_offset(), DT, Point::new(720.0, 400.0), test.idle());
            if let Some(failures) = test.poll(&mut app, &mut sys, now) {
                return (failures, now);
            }
        }
        panic!("Der Selbsttest wurde nicht fertig");
    }

    #[test]
    fn selftest_passes_headless() {
        let (failures, took) = run(7, |_| {});
        assert_eq!(failures, 0);
        assert!((45.0..55.0).contains(&took), "Spielzeit {took} s");
    }

    #[test]
    fn selftest_lets_a_napping_clawd_wake_first() {
        // Mit diesem Startwert schläft der erste Clawd gerade von selbst, als Claude loslegt: Er sagt erst
        // „Bin wach!“, die Blase steht 2 s, dann denkt er mit.
        let (failures, _) = run(26, |_| {});
        assert_eq!(failures, 0);
    }

    #[test]
    fn selftest_counts_a_failure() {
        // Wer den Zähler vor jedem Bild leert, lässt genau „pondering is cheap“ scheitern.
        let (failures, _) = run(7, App::reset_stats);
        assert_eq!(failures, 1);
    }
}
