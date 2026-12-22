//! Ein Clawd (Port von `Pet` aus Clawd.swift, mit y nach unten).
//!
//! Er fällt, landet, läuft auf dem Boden oder auf Titelleisten, schaut der Maus nach, sitzt,
//! schläft, hüpft, winkt, denkt laut nach und folgt Claude Code: Er denkt mit, winkt, wenn Claude
//! dich braucht, und freut sich, wenn Claude fertig ist. Die Welt gibt ihm in jedem Bild seine
//! `Senses`; was sie von ihm wissen muss, steht in `PetNews`.

use super::art::{CANVAS_W, Eyes, GROUND_ROW, Pose};
use super::bubble::{Bubble, Effect, EffectKind};
use super::geometry::{Point, Rect, Screen, is_on_screen, screen_near};
use super::ledges::Ledges;
use super::rng::Rng;
use super::{trace, words};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Idle,
    Walk,
    Look,
    Sit,
    Sleep,
    Think,
    Wave,
    Hop,
    Fall,
    Land,
    Wake,
    /// Sitzt und denkt mit, während Claude Code arbeitet.
    Ponder,
}

impl Mood {
    /// Der Name im Protokoll, wie in der Mac-App.
    pub fn name(self) -> &'static str {
        match self {
            Mood::Idle => "idle",
            Mood::Walk => "walk",
            Mood::Look => "look",
            Mood::Sit => "sit",
            Mood::Sleep => "sleep",
            Mood::Think => "think",
            Mood::Wave => "wave",
            Mood::Hop => "hop",
            Mood::Fall => "fall",
            Mood::Land => "land",
            Mood::Wake => "wake",
            Mood::Ponder => "ponder",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Air,
    Floor,
    Window(u64),
}

/// Wie die Mac-App im Protokoll: `air`, `floor`, `window(123)`.
impl fmt::Display for Ground {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Ground::Air => f.write_str("air"),
            Ground::Floor => f.write_str("floor"),
            Ground::Window(id) => write!(f, "window({id})"),
        }
    }
}

/// Was Clawd in jedem Bild von der Welt wissen muss.
pub struct Senses<'a> {
    pub now: f64,
    pub mouse: Point,
    pub user_idle: f64,
    pub since_claude: f64,
    pub claude_working: bool,
    pub claude_needs_you: bool,
    /// Die Worte in der Denkblase, während Claude arbeitet.
    pub claude_verb: &'a str,
    pub bubbles: bool,
    pub walk_on_windows: bool,
    pub screens: &'a [Screen],
    pub ledges: &'a Ledges,
}

/// Was die Welt nach einem Bild von Clawd wissen muss.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PetNews {
    /// Ein Fenster, auf dem er steht, hat sich bewegt: Fenster jetzt öfter abfragen.
    pub ground_moved: bool,
    /// Die Fensterliste sollte gleich neu abgefragt werden.
    pub rescan: bool,
}

/// Zeit für ein Nickerchen, wenn eine Weile niemand etwas getan hat – weder du noch Claude.
pub fn nap_due(user_idle: f64, since_claude: f64, claude_busy: bool) -> bool {
    !claude_busy && user_idle > 150.0 && since_claude > 150.0
}

/// Hart genug für ein längeres Zusammensacken und ein „Uff!“. Ein fröhlicher Hüpfer landet bei etwa 560.
pub fn is_hard_landing(impact: f64) -> bool {
    impact > 1100.0
}

/// Mit Schwung losgelassen, nicht nur abgesetzt.
pub fn is_throw(v: Point) -> bool {
    v.x.hypot(v.y) > 900.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClaudeMode {
    Off,
    Thinking,
    Calling,
}

fn wanted_mode(working: bool, needs_you: bool) -> ClaudeMode {
    if needs_you {
        ClaudeMode::Calling
    } else if working {
        ClaudeMode::Thinking
    } else {
        ClaudeMode::Off
    }
}

const LEG_FRAMES: [[i32; 4]; 4] = [[2, 1, 2, 1], [2, 2, 2, 2], [1, 2, 1, 2], [2, 2, 2, 2]];

pub struct Pet {
    id: usize,
    unit: f64,
    /// Mitte der Füße.
    pos: Point,
    vel: Point,
    ground: Ground,
    ground_rect: Option<Rect>,
    mood: Mood,
    mood_until: f64,
    /// Schläft weiter, bis ihn etwas weckt.
    hold_sleep: bool,
    /// Schläft, weil niemand am Rechner ist.
    away_nap: bool,
    dir: f64,
    speed: f64,
    walk_phase: f64,
    walk_off_edge: bool,
    next_blink: f64,
    blink_until: f64,
    look_x: i32,
    look_y: i32,
    next_look: f64,
    next_zee: f64,
    bubble: Option<Bubble>,
    effects: Vec<Effect>,
    claude_mode: ClaudeMode,
    call_wave: bool,
    call_text: &'static str,
    pressed: bool,
    dragging: bool,
    press_point: Point,
    grab: Point,
    samples: Vec<(f64, Point)>,
    rng: Rng,
    /// Gesammelt, bis die Welt sie mit dem nächsten Bild abholt.
    news: PetNews,
}

impl Pet {
    pub fn new(id: usize, unit: f64, start: Point, seed: u64) -> Pet {
        let mut rng = Rng::new(seed);
        let dir = rng.sign();
        Pet {
            id,
            unit,
            pos: start,
            vel: Point::default(),
            ground: Ground::Air,
            ground_rect: None,
            mood: Mood::Fall,
            mood_until: f64::INFINITY,
            hold_sleep: false,
            away_nap: false,
            dir,
            speed: 0.0,
            walk_phase: 0.0,
            walk_off_edge: false,
            next_blink: 0.0,
            blink_until: 0.0,
            look_x: 0,
            look_y: 0,
            next_look: 0.0,
            next_zee: 0.0,
            bubble: None,
            effects: Vec::new(),
            claude_mode: ClaudeMode::Off,
            call_wave: false,
            call_text: words::CALLS[0],
            pressed: false,
            dragging: false,
            press_point: Point::default(),
            grab: Point::default(),
            samples: Vec::new(),
            rng,
            news: PetNews::default(),
        }
    }

    // ---- Jedes Bild ----

    pub fn tick(&mut self, s: &Senses, dt: f64) -> PetNews {
        let now = s.now;
        if self.dragging {
            self.pos = Point::new(s.mouse.x - self.grab.x, s.mouse.y - self.grab.y);
            self.record(now, s.mouse);
        } else if self.ground == Ground::Air {
            self.fly(s, dt);
        } else {
            self.stick_to_ground(s);
            if self.ground != Ground::Air {
                self.behave(s, dt);
            }
        }
        self.move_eyes(s);
        self.effects.retain(|e| now - e.born <= e.life);
        if self.bubble.as_ref().is_some_and(|b| now >= b.until) {
            self.bubble = None;
        }
        std::mem::take(&mut self.news)
    }

    // ---- Physik ----

    fn fly(&mut self, s: &Senses, dt: f64) {
        let u = self.unit;
        self.vel.y = (self.vel.y + 2300.0 * dt).min(2600.0);
        self.vel.x *= (1.0 - 0.7 * dt).max(0.0);
        let from_y = self.pos.y;
        self.pos.x += self.vel.x * dt;
        self.pos.y += self.vel.y * dt;

        let vf = screen_near(s.screens, self.pos).visible;
        let half = 9.0 * u;
        if self.pos.x < vf.x + half {
            self.pos.x = vf.x + half;
            self.vel.x = self.vel.x.abs() * 0.5;
        }
        if self.pos.x > vf.right() - half {
            self.pos.x = vf.right() - half;
            self.vel.x = -self.vel.x.abs() * 0.5;
        }
        let ceiling = vf.y + 11.0 * u;
        if self.pos.y < ceiling && self.vel.y < 0.0 {
            self.pos.y = ceiling;
            self.vel.y *= -0.3;
        }

        if self.vel.y < 0.0 {
            return; // steigt noch
        }
        let impact = self.vel.y;
        let ledge = if s.walk_on_windows { s.ledges.landing(self.pos.x, from_y, self.pos.y, 2.0 * u) } else { None };
        if let Some(ledge) = ledge {
            self.pos.y = ledge.y;
            self.land(Ground::Window(ledge.window), s.ledges.rect(ledge.window), impact, s);
        } else if self.pos.y >= vf.bottom() {
            self.pos.y = vf.bottom();
            self.land(Ground::Floor, None, impact, s);
        }
    }

    fn land(&mut self, ground: Ground, rect: Option<Rect>, impact: f64, s: &Senses) {
        self.ground = ground;
        self.ground_rect = rect;
        self.vel = Point::default();
        let hard = is_hard_landing(impact);
        self.set(Mood::Land, s.now, if hard { 0.35 } else { 0.16 });
        if hard {
            self.say(words::LANDED, s.now, s.bubbles);
        }
        let (id, x, y) = (self.id, self.pos.x as i64, self.pos.y as i64);
        trace::note(|| format!("pet {id}: landed on {ground} at {x},{y} (impact {})", impact as i64));
    }

    /// Hält ihn auf dem, worauf er steht; fährt mit, wenn ein Fenster wandert, fällt, wenn es weg ist.
    fn stick_to_ground(&mut self, s: &Senses) {
        let u = self.unit;
        match self.ground {
            Ground::Air => {}
            Ground::Floor => {
                let vf = screen_near(s.screens, self.pos).visible;
                if self.pos.y < vf.bottom() - 1.0 {
                    self.fall(s.now);
                    return;
                }
                self.pos.y = vf.bottom();
                self.pos.x = self.pos.x.max(vf.x + 9.0 * u).min(vf.right() - 9.0 * u);
            }
            Ground::Window(id) => {
                let Some(rect) = s.ledges.rect(id).filter(|_| s.walk_on_windows) else {
                    self.fall(s.now);
                    return;
                };
                if let Some(old) = self.ground_rect
                    && old != rect
                {
                    self.news.ground_moved = true; // jemand zieht das Fenster: genauer hinschauen
                    if old.w == rect.w && old.h == rect.h {
                        self.pos.x += rect.x - old.x;
                    }
                }
                self.ground_rect = Some(rect);
                self.pos.y = rect.y;
                if s.ledges.ledge_of(id, self.pos.x, 3.0 * u).is_none() {
                    self.fall(s.now);
                }
            }
        }
    }

    fn fall(&mut self, now: f64) {
        let walking = self.mood == Mood::Walk;
        self.ground = Ground::Air;
        self.ground_rect = None;
        self.vel = if walking { Point::new(self.dir * self.speed, -60.0) } else { Point::default() };
        self.set(Mood::Fall, now, f64::INFINITY);
        self.news.rescan = true;
    }

    // ---- Verhalten ----

    fn behave(&mut self, s: &Senses, dt: f64) {
        let now = s.now;
        let busy = s.claude_working || s.claude_needs_you;
        if nap_due(s.user_idle, s.since_claude, busy) && !self.is_asleep() && self.mood != Mood::Land {
            self.away_nap = true; // niemand da – Zeit für ein Nickerchen
            self.hold_sleep = true;
            self.set(Mood::Sleep, now, f64::INFINITY);
        } else if self.away_nap && (s.user_idle < 2.0 || busy) {
            self.wake(now, s.bubbles); // willkommen zurück – oder Claude legt los (etwa vom Handy aus)
        }
        self.follow_claude(s);

        match self.mood {
            Mood::Walk => self.walk(s, dt),
            Mood::Sleep if now >= self.next_zee => {
                self.add_effect(EffectKind::Zee, now);
                self.next_zee = now + 1.4;
            }
            Mood::Ponder => self.show_claude_bubble(s.claude_verb, true, now, s.bubbles), // folgt jedem neuen Werkzeug
            _ => {}
        }
        if now >= self.mood_until {
            self.next(s);
        }
    }

    /// Reagiert sofort, wenn Claude loslegt, dich braucht oder aufhört – außer er wurde schlafen gelegt.
    fn follow_claude(&mut self, s: &Senses) {
        let wanted = wanted_mode(s.claude_working, s.claude_needs_you);
        if wanted == self.claude_mode {
            return;
        }
        self.claude_mode = wanted;
        if wanted == ClaudeMode::Calling {
            self.call_text = self.rng.pick(words::CALLS); // eine Bitte pro Warten, solange er winkt
        }
        if self.bubble.as_ref().is_some_and(Bubble::lasting) {
            self.bubble = None; // die Blase, die zum alten Zustand gehörte
        }
        if !self.hold_sleep && self.mood != Mood::Land && self.mood != Mood::Wake {
            self.next(s);
        }
    }

    fn next(&mut self, s: &Senses) {
        let now = s.now;
        if self.hold_sleep {
            self.set(Mood::Sleep, now, f64::INFINITY);
            return;
        }
        if self.mood == Mood::Sleep {
            self.wake(now, s.bubbles);
            return;
        }
        match self.claude_mode {
            ClaudeMode::Calling => return self.call_for_you(now, s.bubbles),
            ClaudeMode::Thinking => return self.think_along(s),
            ClaudeMode::Off => {}
        }
        if self.mood == Mood::Sit && self.rng.chance(0.3) {
            let duration = self.rng.range(9.0, 20.0);
            self.set(Mood::Sleep, now, duration);
            return;
        }
        let r = self.rng.f64();
        if r < 0.44 {
            self.start_walk(s);
        } else if r < 0.56 {
            let duration = self.rng.range(1.5, 4.0);
            self.set(Mood::Idle, now, duration);
        } else if r < 0.67 {
            let duration = self.rng.range(1.6, 2.6);
            self.set(Mood::Look, now, duration);
        } else if r < 0.79 {
            let duration = self.rng.range(4.0, 9.0);
            self.set(Mood::Sit, now, duration);
        } else if r < 0.90 && s.bubbles && self.bubble.is_none() {
            self.think(now);
        } else if r < 0.95 {
            self.hop(now, false);
        } else {
            self.wave(now, s.bubbles);
        }
    }

    fn set(&mut self, mood: Mood, now: f64, duration: f64) {
        if mood != self.mood {
            let (id, from) = (self.id, self.mood);
            trace::note(|| format!("pet {id}: {} → {}", from.name(), mood.name()));
        }
        self.mood = mood;
        self.mood_until = now + duration;
        if self.bubble.as_ref().is_some_and(|b| b.spinner) && mood != Mood::Think && mood != Mood::Ponder {
            self.bubble = None;
        }
        if mood == Mood::Sleep {
            self.next_zee = now + 0.3;
        }
    }

    // ---- Claude Code ----

    fn think_along(&mut self, s: &Senses) {
        self.set(Mood::Ponder, s.now, 2.0);
        self.show_claude_bubble(s.claude_verb, true, s.now, s.bubbles);
    }

    /// Winkt mit „!“, steht dann einen Moment – bis Claude seine Antwort hat.
    fn call_for_you(&mut self, now: f64, bubbles: bool) {
        self.call_wave = !self.call_wave;
        if self.call_wave {
            self.set(Mood::Wave, now, 1.4);
            self.add_effect(EffectKind::Bang, now);
        } else {
            self.set(Mood::Idle, now, 2.2);
        }
        self.show_claude_bubble(self.call_text, false, now, bubbles);
    }

    /// Claudes Blasen bleiben, bis sich Claudes Zustand ändert, und schneiden nie „Fertig!“ oder einen Gruß ab.
    fn show_claude_bubble(&mut self, text: &str, spinner: bool, now: f64, bubbles: bool) {
        if !bubbles {
            if self.bubble.as_ref().is_some_and(Bubble::lasting) {
                self.bubble = None;
            }
            return;
        }
        if let Some(b) = &self.bubble
            && !b.spinner
            && !b.lasting()
            && now < b.until
        {
            return;
        }
        let same = self.bubble.as_ref().is_some_and(|b| b.text == text && b.spinner == spinner && b.lasting());
        if !same {
            self.bubble = Some(Bubble { text: text.to_string(), spinner, until: f64::INFINITY });
        }
    }

    /// Claude Code ist fertig: ein Herz, ein „Fertig!“ und ein Freudensprung.
    pub fn celebrate(&mut self, now: f64, bubbles: bool, claude_working: bool, claude_needs_you: bool) {
        if self.hold_sleep || self.dragging {
            return;
        }
        self.claude_mode = wanted_mode(claude_working, claude_needs_you); // damit die Landung nicht als zweiter Wechsel zählt
        self.add_effect(EffectKind::Heart, now);
        if bubbles {
            let text = self.rng.pick(words::DONE);
            self.bubble = Some(Bubble { text: text.to_string(), spinner: false, until: now + 2.4 });
        }
        if self.ground != Ground::Air {
            self.hop(now, true);
        }
    }

    // ---- Kleine Tätigkeiten ----

    fn start_walk(&mut self, s: &Senses) {
        let (lo, hi, ledge) = self.walk_range(s);
        let room = 25.0 * self.unit;
        if self.pos.x - lo < room {
            self.dir = 1.0;
        } else if hi - self.pos.x < room {
            self.dir = -1.0;
        } else if self.rng.chance(0.5) {
            self.dir = -self.dir;
        }
        self.speed = self.rng.range(6.5, 10.0) * self.unit;
        self.walk_off_edge = ledge && self.rng.chance(0.35);
        let duration = self.rng.range(2.5, 7.0);
        self.set(Mood::Walk, s.now, duration);
    }

    fn walk(&mut self, s: &Senses, dt: f64) {
        let step = self.dir * self.speed * dt;
        self.pos.x += step;
        self.walk_phase += step.abs() / (1.6 * self.unit);
        let (lo, hi, ledge) = self.walk_range(s);
        if ledge && self.walk_off_edge {
            return; // weiterlaufen und über die Kante hinunter
        }
        if self.pos.x < lo {
            self.pos.x = lo;
            self.dir = 1.0;
        } else if self.pos.x > hi {
            self.pos.x = hi;
            self.dir = -1.0;
        }
    }

    /// Wo er laufen darf: auf seiner Fensterkante oder am Boden des Bildschirms.
    fn walk_range(&self, s: &Senses) -> (f64, f64, bool) {
        let u = self.unit;
        if let Ground::Window(id) = self.ground
            && let Some(l) = s.ledges.ledge_of(id, self.pos.x, 3.0 * u)
        {
            let (lo, hi) = (l.min_x + 4.0 * u, l.max_x - 4.0 * u);
            if lo <= hi {
                return (lo, hi, true);
            }
            let mid = (l.min_x + l.max_x) / 2.0;
            return (mid, mid, true);
        }
        let vf = screen_near(s.screens, self.pos).visible;
        (vf.x + 10.0 * u, vf.right() - 10.0 * u, false)
    }

    fn think(&mut self, now: f64) {
        let duration = self.rng.range(3.5, 6.0);
        self.set(Mood::Think, now, duration);
        let verb = self.rng.pick(words::VERBS);
        self.bubble = Some(Bubble { text: format!("{verb}…"), spinner: true, until: now + duration });
    }

    fn wave(&mut self, now: f64, bubbles: bool) {
        let duration = self.rng.range(1.2, 1.8);
        self.set(Mood::Wave, now, duration);
        if bubbles && self.bubble.is_none() && self.rng.chance(0.5) {
            let greeting = self.rng.pick(words::GREETINGS);
            self.bubble = Some(Bubble { text: greeting.to_string(), spinner: false, until: now + duration });
        }
    }

    fn hop(&mut self, now: f64, happy: bool) {
        self.ground = Ground::Air;
        self.ground_rect = None;
        self.vel = if happy { Point::new(0.0, -560.0) } else { Point::new(self.dir * 45.0, -430.0) };
        self.set(Mood::Hop, now, f64::INFINITY);
        self.news.rescan = true;
    }

    fn wake(&mut self, now: f64, bubbles: bool) {
        self.hold_sleep = false;
        self.away_nap = false;
        self.add_effect(EffectKind::Bang, now);
        self.say(words::WOKEN, now, bubbles);
        self.set(Mood::Wake, now, 0.9);
    }

    // ---- Befehle aus dem Menü ----

    pub fn sleep_now(&mut self, now: f64) {
        self.hold_sleep = true;
        if self.ground != Ground::Air {
            self.set(Mood::Sleep, now, f64::INFINITY);
        }
    }

    pub fn wake_now(&mut self, now: f64, bubbles: bool) {
        if self.is_asleep() {
            self.wake(now, bubbles);
        }
    }

    /// Lässt ihn an `p` neu hineinfallen (zu mir rufen, Bildschirm weg).
    pub fn drop_at(&mut self, p: Point, now: f64) {
        self.pressed = false;
        self.dragging = false;
        self.hold_sleep = false;
        self.away_nap = false;
        self.pos = p;
        self.ground = Ground::Air;
        self.ground_rect = None;
        let vx = self.rng.range(-90.0, 90.0);
        self.vel = Point::new(vx, -180.0);
        self.set(Mood::Fall, now, f64::INFINITY);
        self.news.rescan = true;
    }

    /// Steht er nach einer Änderung der Bildschirme im Leeren, fällt er an `spawn` neu herein.
    pub fn screens_changed(&mut self, now: f64, screens: &[Screen], spawn: Point) {
        if !is_on_screen(screens, self.pos) {
            self.drop_at(spawn, now);
        }
    }

    pub fn resize(&mut self, unit: f64) {
        self.unit = unit;
    }

    // ---- Maus ----

    pub fn press(&mut self, now: f64, p: Point) {
        self.pressed = true;
        self.press_point = p;
        self.grab = Point::new(p.x - self.pos.x, p.y - self.pos.y);
        self.samples = vec![(now, p)];
    }

    pub fn drag(&mut self, now: f64, p: Point, bubbles: bool) {
        if !self.pressed {
            return;
        }
        if !self.dragging {
            if (p.x - self.press_point.x).hypot(p.y - self.press_point.y) <= 3.0 {
                return;
            }
            self.dragging = true;
            self.ground = Ground::Air;
            self.ground_rect = None;
            self.hold_sleep = false;
            self.away_nap = false;
            self.set(Mood::Fall, now, f64::INFINITY);
            self.add_effect(EffectKind::Bang, now);
            self.say(words::LIFTED, now, bubbles);
            let id = self.id;
            trace::note(|| format!("pet {id}: picked up"));
        }
        self.pos = Point::new(p.x - self.grab.x, p.y - self.grab.y);
        self.record(now, p);
    }

    pub fn release(&mut self, now: f64, bubbles: bool) {
        let (was_dragging, was_pressed) = (self.dragging, self.pressed);
        self.pressed = false;
        self.dragging = false;
        if was_dragging {
            self.vel = self.release_velocity(now);
            if is_throw(self.vel) {
                self.say(words::THROWN, now, bubbles);
            }
            self.news.rescan = true;
            let (id, v) = (self.id, self.vel);
            trace::note(|| format!("pet {id}: let go with velocity {},{}", v.x as i64, v.y as i64));
        } else if was_pressed {
            self.clicked(now, bubbles);
        }
    }

    fn clicked(&mut self, now: f64, bubbles: bool) {
        let id = self.id;
        trace::note(|| format!("pet {id}: clicked"));
        if self.is_asleep() {
            self.wake(now, bubbles);
            return;
        }
        self.add_effect(EffectKind::Heart, now);
        self.say(words::CLICKED, now, bubbles);
        if self.ground != Ground::Air {
            self.hop(now, true);
        }
    }

    /// Ein kurzer Spruch wie „Hihi!“ oder „Uff!“ – falls Gedankenblasen an sind.
    fn say(&mut self, texts: &[&'static str], now: f64, bubbles: bool) {
        if !bubbles {
            return;
        }
        let text = self.rng.pick(texts);
        self.bubble = Some(Bubble { text: text.to_string(), spinner: false, until: now + 2.0 });
    }

    fn record(&mut self, t: f64, p: Point) {
        self.samples.push((t, p));
        if self.samples.len() > 16 {
            let extra = self.samples.len() - 16;
            self.samples.drain(..extra);
        }
    }

    /// Der Schwung aus den letzten 0,08 s des Ziehens.
    fn release_velocity(&self, now: f64) -> Point {
        let recent: Vec<&(f64, Point)> = self.samples.iter().filter(|(t, _)| now - t <= 0.08).collect();
        let (Some(a), Some(b)) = (recent.first(), recent.last()) else { return Point::default() };
        let dt = b.0 - a.0;
        if dt <= 0.01 {
            return Point::default();
        }
        let v = Point::new((b.1.x - a.1.x) / dt, (b.1.y - a.1.y) / dt);
        let speed = v.x.hypot(v.y);
        if speed < 120.0 {
            Point::default()
        } else if speed > 2600.0 {
            Point::new(v.x * 2600.0 / speed, v.y * 2600.0 / speed)
        } else {
            v
        }
    }

    // ---- Gesicht und Aussehen ----

    fn move_eyes(&mut self, s: &Senses) {
        let (now, u) = (s.now, self.unit);
        if now >= self.next_blink {
            self.blink_until = now + 0.12;
            self.next_blink = now + if self.rng.chance(0.15) { 0.3 } else { self.rng.range(2.2, 5.5) };
        }
        let m = s.mouse;
        let head = Point::new(self.pos.x, self.pos.y - 6.0 * u);
        if !self.dragging && (m.x - head.x).hypot(m.y - head.y) < 260.0 {
            // Die Maus ist nah: hinschauen.
            self.look_x = if m.x < head.x - 3.0 * u { -1 } else if m.x > head.x + 3.0 * u { 1 } else { 0 };
            self.look_y = if m.y < head.y - 5.0 * u { -1 } else if m.y > self.pos.y { 1 } else { 0 };
            self.next_look = now + 0.8;
        } else if now >= self.next_look {
            if self.mood == Mood::Look {
                self.look_x = if self.look_x <= 0 { 1 } else { -1 };
                self.look_y = 0;
                self.next_look = now + self.rng.range(0.5, 0.9);
            } else {
                self.look_x = *self.rng.pick(&[-1, 0, 0, 1]);
                self.look_y = if self.rng.chance(0.15) { -1 } else { 0 };
                self.next_look = now + self.rng.range(1.2, 3.5);
            }
        }
    }

    pub fn pose(&self, now: f64) -> Pose {
        let mut p = Pose {
            look_x: self.look_x,
            look_y: self.look_y,
            shadow: self.ground != Ground::Air && !self.dragging,
            ..Pose::default()
        };
        if self.dragging {
            // baumelt und strampelt
            p.lift = 3;
            p.legs = if (now * 8.0) as i64 % 2 == 0 { [3, 2, 3, 2] } else { [2, 3, 2, 3] };
            p.left_arm_up = true;
            p.right_arm_up = true;
            p.eyes = Eyes::Wide;
            p.look_x = 0;
            p.look_y = 0;
            return p;
        }
        if self.ground == Ground::Air {
            p.left_arm_up = true;
            p.right_arm_up = true;
            if self.mood == Mood::Hop {
                p.legs = [1; 4];
                p.eyes = Eyes::Happy;
            } else {
                p.lift = 3;
                p.legs = [3; 4];
                p.eyes = Eyes::Wide;
                p.look_y = if self.vel.y > 0.0 { 1 } else { -1 };
            }
            return p;
        }
        match self.mood {
            Mood::Walk => {
                p.legs = LEG_FRAMES[self.walk_phase as usize % LEG_FRAMES.len()];
                p.look_x = if self.dir > 0.0 { 1 } else { -1 };
                p.look_y = 0;
            }
            Mood::Sit => {
                p.lift = 0;
                p.legs = [0; 4];
            }
            Mood::Sleep => {
                p.lift = 0;
                p.legs = [0; 4];
                p.eyes = Eyes::Closed;
                p.look_x = 0;
                p.look_y = 0;
            }
            Mood::Land => {
                p.lift = 1;
                p.legs = [1; 4];
                p.eyes = Eyes::Closed;
            }
            Mood::Think => p.look_y = -1,
            Mood::Ponder => {
                p.lift = 0;
                p.legs = [0; 4];
                p.look_y = -1;
            }
            Mood::Wave => {
                p.eyes = Eyes::Happy;
                let up = (now * 5.0) as i64 % 2 == 0;
                if self.dir > 0.0 {
                    p.right_arm_up = up;
                } else {
                    p.left_arm_up = up;
                }
            }
            Mood::Wake => {
                p.eyes = Eyes::Wide;
                p.left_arm_up = true;
                p.right_arm_up = true;
                p.look_y = -1;
            }
            Mood::Hop => {
                p.eyes = Eyes::Happy;
                p.left_arm_up = true;
                p.right_arm_up = true;
            }
            Mood::Idle | Mood::Look | Mood::Fall => {}
        }
        if p.eyes == Eyes::Open && now < self.blink_until {
            p.eyes = Eyes::Closed;
        }
        p
    }

    /// Oberkante seines Kopfes in der Mitte, dort zeigt die Spitze der Sprechblase hin.
    pub fn head(&self, now: f64) -> Point {
        Point::new(self.pos.x, self.pos.y - f64::from(self.pose(now).lift + 8) * self.unit)
    }

    /// Linke obere Ecke seiner Leinwand in Punkten.
    pub fn placement(&self) -> (f64, f64) {
        (self.pos.x - f64::from(CANVAS_W) / 2.0 * self.unit, self.pos.y - f64::from(GROUND_ROW) * self.unit)
    }

    /// Fängt er die Maus an dieser Stelle? (Der Kasten um ihn wie in der Mac-App.)
    pub fn catches(&self, mouse: Point, now: f64) -> bool {
        if self.pressed || self.dragging {
            return true;
        }
        let u = self.unit;
        let top = self.pos.y - (f64::from(self.pose(now).lift) + 9.0) * u;
        (mouse.x - self.pos.x).abs() <= 8.0 * u && mouse.y >= top && mouse.y <= self.pos.y + u
    }

    fn add_effect(&mut self, kind: EffectKind, now: f64) {
        let effect = match kind {
            EffectKind::Heart => {
                let dx = self.rng.range(-8.0, 8.0);
                let drift = self.rng.range(-14.0, 14.0);
                Effect { kind, born: now, life: 1.1, dx, dy: 4.0, drift, rise: 44.0 }
            }
            EffectKind::Zee => Effect { kind, born: now, life: 2.4, dx: 5.0 * self.unit, dy: 4.0, drift: 9.0, rise: 16.0 },
            EffectKind::Bang => Effect { kind, born: now, life: 0.8, dx: 0.0, dy: 12.0, drift: 0.0, rise: 8.0 },
        };
        self.effects.push(effect);
    }

    // ---- Zustand für die Welt ----

    pub fn id(&self) -> usize {
        self.id
    }

    pub fn pos(&self) -> Point {
        self.pos
    }

    pub fn unit(&self) -> f64 {
        self.unit
    }

    pub fn mood(&self) -> Mood {
        self.mood
    }

    pub fn ground(&self) -> Ground {
        self.ground
    }

    pub fn is_asleep(&self) -> bool {
        self.mood == Mood::Sleep || self.hold_sleep
    }

    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Hält ihn gerade jemand mit der Maus hoch?
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    pub fn is_airborne(&self) -> bool {
        self.ground == Ground::Air
    }

    pub fn is_on_window(&self) -> bool {
        matches!(self.ground, Ground::Window(_))
    }

    pub fn bubble(&self) -> Option<&Bubble> {
        self.bubble.as_ref()
    }

    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    /// Wie flüssig er gerade sein muss: Fliegen und Herzen 60, Bummeln 30, Herumstehen 20.
    pub fn desired_fps(&self) -> f64 {
        if self.pressed || self.dragging || self.ground == Ground::Air || self.effects.iter().any(|e| e.kind != EffectKind::Zee) {
            return 60.0;
        }
        if matches!(self.mood, Mood::Walk | Mood::Wave | Mood::Land | Mood::Hop | Mood::Wake) {
            return 30.0;
        }
        20.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art;
    use crate::core::bubble::EffectKind;
    use crate::core::geometry::Rect;
    use crate::core::ledges::WindowInfo;
    use crate::core::words;

    const U: f64 = 5.0;
    const DT: f64 = 1.0 / 60.0;

    struct Env {
        screens: Vec<Screen>,
        ledges: Ledges,
        mouse: Point,
        user_idle: f64,
        since_claude: f64,
        working: bool,
        needs_you: bool,
        verb: String,
        bubbles: bool,
        walk_on_windows: bool,
        now: f64,
    }

    impl Env {
        fn new() -> Self {
            Env {
                screens: vec![Screen {
                    frame: Rect::new(0.0, 0.0, 1440.0, 900.0),
                    visible: Rect::new(0.0, 25.0, 1440.0, 875.0),
                }],
                ledges: Ledges::default(),
                mouse: Point::new(-10_000.0, -10_000.0),
                user_idle: 0.0,
                since_claude: 1e9,
                working: false,
                needs_you: false,
                verb: "Pondering…".into(),
                bubbles: true,
                walk_on_windows: true,
                now: 0.0,
            }
        }

        fn windows(&mut self, list: &[(u64, Rect)]) {
            let infos: Vec<WindowInfo> =
                list.iter().map(|&(id, rect)| WindowInfo { id, rect, layer: 0, alpha: 1.0, own: false }).collect();
            self.ledges = Ledges::scan(&infos, &self.screens, 12.0 * U);
        }

        fn step(&mut self, p: &mut Pet) -> PetNews {
            self.now += DT;
            let s = Senses {
                now: self.now,
                mouse: self.mouse,
                user_idle: self.user_idle,
                since_claude: self.since_claude,
                claude_working: self.working,
                claude_needs_you: self.needs_you,
                claude_verb: &self.verb,
                bubbles: self.bubbles,
                walk_on_windows: self.walk_on_windows,
                screens: &self.screens,
                ledges: &self.ledges,
            };
            p.tick(&s, DT)
        }

        fn run(&mut self, p: &mut Pet, seconds: f64) {
            for _ in 0..(seconds / DT).round() as usize {
                self.step(p);
            }
        }

        /// Läuft, bis `done` gilt (höchstens `seconds`); `true`, wenn es soweit kam.
        fn until(&mut self, p: &mut Pet, seconds: f64, done: impl Fn(&Pet) -> bool) -> bool {
            for _ in 0..(seconds / DT).round() as usize {
                if done(p) {
                    return true;
                }
                self.step(p);
            }
            done(p)
        }
    }

    /// Ein Clawd, der auf dem Boden steht und mit dem Landen fertig ist.
    fn settled(env: &mut Env) -> Pet {
        let mut p = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Floor && p.mood() != Mood::Land));
        p
    }

    /// Ein Punkt mitten auf seinem Körper.
    fn body(p: &Pet) -> Point {
        Point::new(p.pos().x, p.pos().y - 5.0 * U)
    }

    fn text(p: &Pet) -> String {
        p.bubble().map(|b| b.text.clone()).unwrap_or_default()
    }

    fn has(p: &Pet, kind: EffectKind) -> bool {
        p.effects().iter().any(|e| e.kind == kind)
    }

    fn click(env: &mut Env, p: &mut Pet) {
        let at = body(p);
        p.press(env.now, at);
        p.release(env.now + 0.05, env.bubbles);
    }

    #[test]
    fn events_are_traced_like_the_mac_app() {
        let mut env = Env::new();
        crate::core::trace::listen();
        let mut p = settled(&mut env);
        let lines = crate::core::trace::take();
        assert!(lines.contains(&"pet 1: fall → land".to_string()), "{lines:?}");
        let landed = lines.iter().find(|l| l.starts_with("pet 1: landed on floor at 700,900 (impact "));
        assert!(landed.is_some(), "{lines:?}");

        let at = body(&p);
        p.press(env.now, at);
        p.release(env.now + 0.05, env.bubbles);
        assert!(crate::core::trace::take().contains(&"pet 1: clicked".to_string()));

        env.run(&mut p, 2.0);
        crate::core::trace::take();
        let at = body(&p);
        p.press(env.now, at);
        p.drag(env.now + 0.05, Point::new(at.x + 30.0, at.y - 60.0), env.bubbles);
        p.release(env.now + 0.1, env.bubbles);
        let lines = crate::core::trace::take();
        assert!(lines.contains(&"pet 1: picked up".to_string()), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("pet 1: let go with velocity ")), "{lines:?}");
        crate::core::trace::stop();
    }

    #[test]
    fn head_is_the_top_of_the_body() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let check = |p: &Pet, now: f64| {
            let (pose, head, (left, top)) = (p.pose(now), p.head(now), p.placement());
            let (gx, gy) = ((head.x - left) / U, (head.y - top) / U);
            assert_eq!(head.x, p.pos().x);
            assert!(
                art::is_solid(&pose, gx, gy + 0.5) && !art::is_solid(&pose, gx, gy - 0.5),
                "{pose:?}: Kopf bei {head:?}"
            );
        };
        check(&p, env.now);
        p.sleep_now(env.now);
        env.run(&mut p, 0.5);
        assert_eq!(p.pose(env.now).lift, 0, "schläft: liegt tiefer");
        check(&p, env.now);
    }

    #[test]
    fn falls_and_lands_on_the_floor() {
        let mut env = Env::new();
        let mut p = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        assert!(p.is_airborne());
        assert_eq!(p.mood(), Mood::Fall);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Floor));
        assert_eq!(p.pos().y, 900.0);
    }

    #[test]
    fn hard_landing_says_uff() {
        let mut env = Env::new();
        let mut p = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        assert!(env.until(&mut p, 5.0, |p| !p.is_airborne()));
        assert_eq!(p.mood(), Mood::Land);
        assert!(words::LANDED.contains(&text(&p).as_str()), "{}", text(&p));
    }

    #[test]
    fn walks_inside_the_floor_range() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let mut walked = false;
        for _ in 0..3600 {
            env.step(&mut p);
            walked |= p.mood() == Mood::Walk;
            if p.ground() == Ground::Floor {
                assert!((9.0 * U..=1440.0 - 9.0 * U).contains(&p.pos().x), "{}", p.pos().x);
            }
        }
        assert!(walked, "in einer Minute ist er wenigstens einmal gelaufen");
    }

    #[test]
    fn lands_on_a_ledge_and_walks_on_it() {
        let mut env = Env::new();
        env.windows(&[(1, Rect::new(300.0, 500.0, 600.0, 300.0))]);
        let mut p = Pet::new(1, U, Point::new(600.0, 200.0), 1);
        assert!(env.until(&mut p, 5.0, |p| !p.is_airborne()));
        assert_eq!(p.ground(), Ground::Window(1));
        assert_eq!(p.pos().y, 500.0);
        assert!(p.is_on_window());
        for _ in 0..600 {
            env.step(&mut p);
            if p.ground() == Ground::Window(1) {
                assert_eq!(p.pos().y, 500.0);
                // bis zu 3 Einheiten über die Kante, wenn er absichtlich hinunterspringt
                assert!((300.0 - 3.0 * U..=900.0 + 3.0 * U).contains(&p.pos().x), "{}", p.pos().x);
            }
        }
    }

    #[test]
    fn vanished_window_drops_him() {
        let mut env = Env::new();
        env.windows(&[(1, Rect::new(300.0, 500.0, 600.0, 300.0))]);
        let mut p = Pet::new(1, U, Point::new(600.0, 200.0), 1);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Window(1)));
        env.windows(&[]);
        let news = env.step(&mut p);
        assert!(p.is_airborne() && news.rescan);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Floor));
    }

    #[test]
    fn rides_a_moving_window() {
        let mut env = Env::new();
        env.windows(&[(1, Rect::new(300.0, 500.0, 600.0, 300.0))]);
        let mut p = Pet::new(1, U, Point::new(600.0, 200.0), 1);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Window(1)));
        p.sleep_now(env.now);
        env.step(&mut p);
        let x0 = p.pos().x;
        env.windows(&[(1, Rect::new(400.0, 500.0, 600.0, 300.0))]);
        let news = env.step(&mut p);
        assert!(news.ground_moved);
        assert_eq!(p.ground(), Ground::Window(1));
        assert!((p.pos().x - (x0 + 100.0)).abs() < 1e-9);
    }

    #[test]
    fn click_hops_with_a_heart_and_a_word() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 10.0, |p| !p.is_airborne() && p.mood() != Mood::Land));
        click(&mut env, &mut p);
        assert!(words::CLICKED.contains(&text(&p).as_str()), "{}", text(&p));
        assert!(has(&p, EffectKind::Heart));
        assert!(p.is_airborne());
        assert_eq!(p.mood(), Mood::Hop);
        assert!(!p.is_pressed());
    }

    #[test]
    fn click_wakes_a_sleeper() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        env.step(&mut p);
        assert!(p.is_asleep());
        click(&mut env, &mut p);
        assert!(!p.is_asleep());
        assert_eq!(p.mood(), Mood::Wake);
        assert!(words::WOKEN.contains(&text(&p).as_str()));
        assert!(has(&p, EffectKind::Bang));
    }

    #[test]
    fn drag_lifts_and_throw_says_wuiii() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let (t, b) = (env.now, body(&p));
        p.press(t, b);
        p.drag(t + 0.01, Point::new(b.x, b.y - 10.0), true);
        assert_eq!(p.mood(), Mood::Fall);
        assert!(words::LIFTED.contains(&text(&p).as_str()));
        assert!(has(&p, EffectKind::Bang));
        assert!(p.is_pressed());
        p.drag(t + 0.03, Point::new(b.x + 60.0, b.y - 40.0), true);
        p.drag(t + 0.05, Point::new(b.x + 120.0, b.y - 80.0), true);
        p.release(t + 0.05, true);
        assert!(words::THROWN.contains(&text(&p).as_str()), "{}", text(&p));
        assert!(p.is_airborne() && !p.is_pressed());
    }

    #[test]
    fn gentle_release_says_nothing() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let (t, b) = (env.now, body(&p));
        p.press(t, b);
        p.drag(t + 0.01, Point::new(b.x, b.y - 10.0), true);
        p.drag(t + 1.0, Point::new(b.x, b.y - 10.0), true);
        p.release(t + 1.0, true);
        assert!(!words::THROWN.contains(&text(&p).as_str()));
    }

    #[test]
    fn naps_when_nobody_is_there_and_wakes_when_you_return() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        env.user_idle = 200.0;
        env.since_claude = 200.0;
        assert!(env.until(&mut p, 5.0, |p| p.is_asleep()));
        assert_eq!(p.mood(), Mood::Sleep);
        env.run(&mut p, 2.0);
        assert!(has(&p, EffectKind::Zee), "z z z");
        env.user_idle = 1.0;
        env.step(&mut p);
        assert!(!p.is_asleep());
        assert_eq!(p.mood(), Mood::Wake);
        assert!(words::WOKEN.contains(&text(&p).as_str()));
    }

    #[test]
    fn wakes_when_claude_starts() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        env.user_idle = 200.0;
        env.since_claude = 200.0;
        assert!(env.until(&mut p, 5.0, |p| p.is_asleep()));
        env.working = true;
        env.step(&mut p);
        assert!(!p.is_asleep());
        assert!(env.until(&mut p, 3.0, |p| p.mood() == Mood::Ponder), "denkt dann mit");
    }

    #[test]
    fn held_sleep_ignores_claude() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        env.working = true;
        env.run(&mut p, 3.0);
        assert_eq!(p.mood(), Mood::Sleep);
        assert!(p.bubble().is_none());
    }

    #[test]
    fn ponders_with_the_tool_verb() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        env.working = true;
        env.verb = "Liest…".into();
        // Ein Spruch von eben (etwa „Uff!“ nach der Landung) darf erst ausklingen.
        let reading = Bubble { text: "Liest…".into(), spinner: true, until: f64::INFINITY };
        assert!(env.until(&mut p, 5.0, |p| p.mood() == Mood::Ponder && p.bubble() == Some(&reading)));
        env.verb = "Schreibt…".into();
        env.step(&mut p);
        assert_eq!(text(&p), "Schreibt…");
        env.run(&mut p, 5.0);
        assert_eq!(p.mood(), Mood::Ponder, "bleibt beim Mitdenken");
    }

    #[test]
    fn calls_with_bang_while_claude_waits() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        env.needs_you = true;
        assert!(env.until(&mut p, 3.0, |p| p.mood() == Mood::Wave));
        assert!(has(&p, EffectKind::Bang));
        // Ein Spruch von eben (etwa „Uff!“ nach der Landung) darf erst ausklingen.
        assert!(env.until(&mut p, 5.0, |p| words::CALLS.contains(&text(p).as_str())));
        let call = text(&p);
        env.run(&mut p, 4.0);
        assert!([Mood::Wave, Mood::Idle].contains(&p.mood()));
        assert_eq!(text(&p), call, "dieselbe Bitte, solange er winkt");
    }

    #[test]
    fn celebrates_with_heart_and_done_word() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 10.0, |p| !p.is_airborne() && p.mood() != Mood::Land));
        p.celebrate(env.now, true, false, false);
        assert!(has(&p, EffectKind::Heart));
        let b = p.bubble().unwrap();
        assert!(words::DONE.contains(&b.text.as_str()) && !b.lasting());
        assert!(p.is_airborne(), "Freudensprung");
    }

    #[test]
    fn claude_bubble_never_cuts_off_a_short_word() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 10.0, |p| !p.is_airborne() && p.mood() != Mood::Land));
        click(&mut env, &mut p);
        let said = text(&p);
        let until = p.bubble().unwrap().until;
        env.working = true;
        while env.now + DT < until {
            env.step(&mut p);
            assert_eq!(text(&p), said, "„{said}“ wird nicht abgeschnitten");
        }
        assert!(env.until(&mut p, 3.0, |p| text(p) == "Pondering…"));
    }

    #[test]
    fn no_bubbles_when_switched_off() {
        let mut env = Env::new();
        env.bubbles = false;
        let mut p = settled(&mut env);
        assert!(p.bubble().is_none(), "keine harte Landung zu hören");
        assert!(env.until(&mut p, 10.0, |p| !p.is_airborne() && p.mood() != Mood::Land));
        click(&mut env, &mut p);
        assert!(p.bubble().is_none());
        env.working = true;
        assert!(env.until(&mut p, 5.0, |p| p.mood() == Mood::Ponder));
        assert!(p.bubble().is_none());
    }

    #[test]
    fn frame_rate_60_30_20() {
        let mut env = Env::new();
        let mut p = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        env.step(&mut p);
        assert_eq!(p.desired_fps(), 60.0, "in der Luft");
        assert!(env.until(&mut p, 60.0, |p| p.mood() == Mood::Walk));
        assert_eq!(p.desired_fps(), 30.0, "beim Laufen");
        p.sleep_now(env.now);
        env.run(&mut p, 1.0);
        assert_eq!(p.desired_fps(), 20.0, "beim Schlafen (nur z)");
    }

    #[test]
    fn pose_matches_mood() {
        let mut env = Env::new();
        let falling = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        let pose = falling.pose(0.0);
        assert!(pose.left_arm_up && pose.right_arm_up && pose.lift == 3 && pose.legs == [3; 4] && !pose.shadow);
        assert_eq!(pose.eyes, Eyes::Wide);

        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        env.step(&mut p);
        let pose = p.pose(env.now);
        assert!(pose.eyes == Eyes::Closed && pose.lift == 0 && pose.legs == [0; 4] && pose.shadow);

        p.wake_now(env.now, true);
        env.working = true;
        assert!(env.until(&mut p, 3.0, |p| p.mood() == Mood::Ponder));
        let pose = p.pose(env.now);
        assert!(pose.lift == 0 && pose.look_y == -1);

        let b = body(&p);
        p.press(env.now, b);
        p.drag(env.now + 0.01, Point::new(b.x, b.y - 20.0), true);
        let pose = p.pose(env.now);
        assert!(pose.left_arm_up && pose.right_arm_up && pose.eyes == Eyes::Wide && !pose.shadow);
    }

    #[test]
    fn eyes_follow_a_nearby_mouse() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        env.working = true;
        assert!(env.until(&mut p, 3.0, |p| p.mood() == Mood::Ponder));
        env.mouse = Point::new(p.pos().x + 100.0, p.pos().y - 30.0);
        env.step(&mut p);
        assert_eq!(p.pose(env.now).look_x, 1);
        env.mouse = Point::new(p.pos().x - 100.0, p.pos().y - 30.0);
        env.step(&mut p);
        assert_eq!(p.pose(env.now).look_x, -1);
    }

    #[test]
    fn catches_the_mouse_on_him_only() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        env.step(&mut p);
        assert!(p.catches(body(&p), env.now));
        assert!(!p.catches(Point::new(p.pos().x + 9.0 * U, p.pos().y - 5.0 * U), env.now));
        assert!(!p.catches(Point::new(p.pos().x, p.pos().y - 12.0 * U), env.now), "über dem Kopf");
        p.press(env.now, body(&p));
        assert!(p.catches(Point::new(0.0, 0.0), env.now), "gehalten fängt er überall");
    }

    #[test]
    fn placement_and_resize() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let (left, top) = p.placement();
        assert_eq!((left, top), (p.pos().x - 10.0 * U, p.pos().y - 12.0 * U));
        p.resize(7.0);
        assert_eq!(p.unit(), 7.0);
        assert_eq!(p.placement().1, p.pos().y - 12.0 * 7.0);
    }

    #[test]
    fn drop_at_falls_in_again() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        p.drop_at(Point::new(300.0, 200.0), env.now);
        assert!(p.is_airborne() && !p.is_asleep());
        assert_eq!(p.mood(), Mood::Fall);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Floor));
    }

    #[test]
    fn pose_after_landing() {
        let mut env = Env::new();
        let mut p = Pet::new(1, U, Point::new(700.0, 100.0), 1);
        assert!(env.until(&mut p, 5.0, |p| !p.is_airborne()));
        assert_eq!(p.mood(), Mood::Land);
        let pose = p.pose(env.now);
        assert!(pose.lift == 1 && pose.legs == [1; 4] && pose.eyes == Eyes::Closed && pose.shadow);
    }

    #[test]
    fn pose_while_hopping() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 10.0, |p| !p.is_airborne() && p.mood() != Mood::Land));
        click(&mut env, &mut p);
        env.step(&mut p);
        let pose = p.pose(env.now);
        assert!(pose.legs == [1; 4] && pose.eyes == Eyes::Happy && pose.left_arm_up && pose.right_arm_up);
        assert!(!pose.shadow);
    }

    #[test]
    fn pose_while_walking() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 60.0, |p| p.mood() == Mood::Walk));
        let mut frames = Vec::new();
        while p.mood() == Mood::Walk && frames.len() < 4 {
            let pose = p.pose(env.now);
            assert!(pose.look_x != 0 && pose.look_y == 0 && pose.lift == 2, "{pose:?}");
            if !frames.contains(&pose.legs) {
                frames.push(pose.legs);
            }
            env.step(&mut p);
        }
        assert!(frames.len() >= 2, "die Beine bewegen sich: {frames:?}");
    }

    #[test]
    fn pose_while_sitting() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        assert!(env.until(&mut p, 120.0, |p| p.mood() == Mood::Sit));
        let pose = p.pose(env.now);
        assert!(pose.lift == 0 && pose.legs == [0; 4] && !pose.left_arm_up && pose.shadow);
    }

    #[test]
    fn ignores_windows_when_switched_off() {
        let mut env = Env::new();
        env.windows(&[(1, Rect::new(300.0, 500.0, 600.0, 300.0))]);
        env.walk_on_windows = false;
        let mut p = Pet::new(1, U, Point::new(600.0, 200.0), 1);
        assert!(env.until(&mut p, 5.0, |p| !p.is_airborne()));
        assert_eq!(p.ground(), Ground::Floor, "fällt am Fenster vorbei");

        let mut env = Env::new();
        env.windows(&[(1, Rect::new(300.0, 500.0, 600.0, 300.0))]);
        let mut p = Pet::new(1, U, Point::new(600.0, 200.0), 1);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Window(1)));
        env.walk_on_windows = false;
        env.step(&mut p);
        assert!(p.is_airborne(), "Schalter aus: er fällt vom Fenster");
    }

    #[test]
    fn stays_on_screen_when_thrown_hard() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        for (dx, dy) in [(-1.0, -0.3), (1.0, -0.3), (0.2, -1.0)] {
            let (t, b) = (env.now, body(&p));
            p.press(t, b);
            p.drag(t + 0.01, Point::new(b.x, b.y - 10.0), true);
            p.drag(t + 0.03, Point::new(b.x + dx * 60.0, b.y + dy * 60.0), true);
            p.release(t + 0.03, true);
            assert!(env.until(&mut p, 10.0, |p| {
                assert!((9.0 * U..=1440.0 - 9.0 * U).contains(&p.pos().x), "x {}", p.pos().x);
                assert!(p.pos().y >= 25.0 + 11.0 * U, "y {}", p.pos().y);
                !p.is_airborne()
            }));
        }
    }

    #[test]
    fn celebrate_leaves_a_sleeper_and_a_dangling_clawd_alone() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        p.sleep_now(env.now);
        env.step(&mut p);
        p.celebrate(env.now, true, false, false);
        assert!(p.is_asleep() && !p.is_airborne());
        assert!(!has(&p, EffectKind::Heart) && !words::DONE.contains(&text(&p).as_str()));

        let b = body(&p);
        p.press(env.now, b);
        p.drag(env.now + 0.01, Point::new(b.x, b.y - 20.0), true);
        p.celebrate(env.now, true, false, false);
        assert!(!has(&p, EffectKind::Heart) && !words::DONE.contains(&text(&p).as_str()));
    }

    #[test]
    fn screens_changed_drops_him_back_in() {
        let mut env = Env::new();
        let mut p = settled(&mut env);
        let spawn = Point::new(300.0, 45.0);
        p.screens_changed(env.now, &env.screens, spawn);
        assert_eq!(p.ground(), Ground::Floor, "sein Bildschirm ist noch da");

        env.screens = vec![Screen { frame: Rect::new(0.0, 0.0, 600.0, 400.0), visible: Rect::new(0.0, 25.0, 600.0, 375.0) }];
        p.screens_changed(env.now, &env.screens, spawn);
        assert!(p.is_airborne() && p.mood() == Mood::Fall);
        assert_eq!(p.pos(), spawn);
        assert!(env.until(&mut p, 5.0, |p| p.ground() == Ground::Floor));
        assert_eq!(p.pos().y, 400.0);
    }

    #[test]
    fn nap_rule() {
        assert!(nap_due(200.0, 200.0, false), "alles still: Nickerchen");
        assert!(!nap_due(200.0, 10.0, false), "Claude gerade fertig: wach bleiben");
        assert!(!nap_due(200.0, 200.0, true), "Claude arbeitet: wach bleiben");
        assert!(!nap_due(100.0, 200.0, false), "du warst eben noch da: wach bleiben");
    }

    #[test]
    fn throw_and_landing_thresholds() {
        assert!(is_hard_landing(2000.0) && !is_hard_landing(560.0));
        assert!(is_throw(Point::new(1500.0, 400.0)));
        assert!(!is_throw(Point::new(200.0, -150.0)) && !is_throw(Point::new(0.0, 0.0)));
    }
}
