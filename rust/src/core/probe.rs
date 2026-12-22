//! Der Probebau: ein Clawd, der unten am Bildschirm hin und her läuft, sich ziehen und werfen
//! lässt und bei einem Klick hüpft. Die Zahlen stammen aus Clawd.swift; y wächst hier nach unten.

use super::art::{self, CANVAS_W, Eyes, GROUND_ROW, Pose};

/// Ein Arbeitsbereich (Bildschirm ohne Menü-, Task- oder Dockleiste) in Punkten, y nach unten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Wohin die Leinwand der Pose gehört (linke obere Ecke in Punkten) und welche Pose sie zeigt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub left: f64,
    pub top: f64,
    pub pose: Pose,
}

impl Area {
    fn right(&self) -> f64 {
        self.x + self.w
    }

    fn bottom(&self) -> f64 {
        self.y + self.h
    }
}

/// Pixel pro Rastereinheit: immer ganze Gerätepixel, damit die Pixel-Art auch bei 125 % scharf bleibt.
pub fn unit_px(unit: f64, scale: f64) -> u32 {
    ((unit * scale).round() as u32).max(1)
}

/// Rundet eine Lage in Punkten auf ganze Gerätepixel.
pub fn snap(v: f64, scale: f64) -> f64 {
    (v * scale).round() / scale
}

/// Lauftempo im Probebau in Einheiten pro Sekunde (die Mac-App würfelt zwischen 6,5 und 10).
const SPEED_UNITS: f64 = 8.0;
const GRAVITY: f64 = 2300.0;
const MAX_FALL: f64 = 2600.0;
const MIN_THROW: f64 = 120.0;
const MAX_THROW: f64 = 2600.0;
const HOP: f64 = -560.0;
/// So weit muss die Maus wandern, bis aus einem Klick ein Ziehen wird.
const DRAG_START: f64 = 3.0;
const MAX_DT: f64 = 1.0 / 20.0;
const LEG_FRAMES: [[i32; 4]; 4] = [[2, 1, 2, 1], [2, 2, 2, 2], [1, 2, 1, 2], [2, 2, 2, 2]];

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Walk,
    Drag,
    /// In der Luft; `happy` nach einem Klick, sonst nach Loslassen.
    Fly { happy: bool },
}

struct Press {
    start: (f64, f64),
    /// Abstand vom Mauszeiger zur Mitte der Füße.
    grab: (f64, f64),
    dragging: bool,
}

pub struct ProbeApp {
    unit: f64,
    /// Mitte der Füße.
    pos: (f64, f64),
    /// 1 rechts, −1 links.
    dir: f64,
    walk_phase: f64,
    vel: (f64, f64),
    state: State,
    press: Option<Press>,
    /// Die letzten Mauspositionen beim Ziehen, für den Schwung beim Loslassen.
    samples: Vec<(f64, (f64, f64))>,
}

impl ProbeApp {
    /// Clawd steht in der Mitte des Bodens und läuft nach rechts.
    pub fn new(unit: f64, area: Area) -> Self {
        Self {
            unit,
            pos: (area.x + area.w / 2.0, area.bottom()),
            dir: 1.0,
            walk_phase: 0.0,
            vel: (0.0, 0.0),
            state: State::Walk,
            press: None,
            samples: Vec::new(),
        }
    }

    pub fn tick(&mut self, dt: f64, area: Area) -> Placement {
        let dt = dt.clamp(0.0, MAX_DT);
        match self.state {
            State::Walk => self.walk(dt, area),
            State::Fly { .. } => self.fly(dt, area),
            State::Drag => {}
        }
        self.placement()
    }

    fn walk(&mut self, dt: f64, area: Area) {
        let u = self.unit;
        let step = self.dir * SPEED_UNITS * u * dt;
        self.pos.0 += step;
        self.walk_phase += step.abs() / (1.6 * u);
        let (lo, hi) = (area.x + 10.0 * u, area.right() - 10.0 * u);
        if self.pos.0 < lo {
            self.pos.0 = lo;
            self.dir = 1.0;
        } else if self.pos.0 > hi {
            self.pos.0 = hi;
            self.dir = -1.0;
        }
        self.pos.1 = area.bottom();
    }

    fn fly(&mut self, dt: f64, area: Area) {
        let u = self.unit;
        self.vel.1 = (self.vel.1 + GRAVITY * dt).min(MAX_FALL);
        self.vel.0 *= (1.0 - 0.7 * dt).max(0.0);
        self.pos.0 += self.vel.0 * dt;
        self.pos.1 += self.vel.1 * dt;

        let half = 9.0 * u;
        if self.pos.0 < area.x + half {
            self.pos.0 = area.x + half;
            self.vel.0 = self.vel.0.abs() * 0.5;
        }
        if self.pos.0 > area.right() - half {
            self.pos.0 = area.right() - half;
            self.vel.0 = -self.vel.0.abs() * 0.5;
        }
        let ceiling = area.y + 11.0 * u;
        if self.pos.1 < ceiling && self.vel.1 < 0.0 {
            self.pos.1 = ceiling;
            self.vel.1 *= -0.3;
        }
        if self.vel.1 >= 0.0 && self.pos.1 >= area.bottom() {
            self.pos.1 = area.bottom();
            self.vel = (0.0, 0.0);
            self.state = State::Walk;
        }
    }

    fn pose(&self) -> Pose {
        let airborne = Pose { left_arm_up: true, right_arm_up: true, shadow: false, ..Pose::default() };
        match self.state {
            State::Walk => Pose {
                legs: LEG_FRAMES[self.walk_phase as usize % LEG_FRAMES.len()],
                look_x: self.dir as i32,
                ..Pose::default()
            },
            State::Drag => Pose { lift: 3, legs: [3, 2, 3, 2], eyes: Eyes::Wide, ..airborne },
            State::Fly { happy: true } => Pose { legs: [1; 4], eyes: Eyes::Happy, ..airborne },
            State::Fly { happy: false } => Pose {
                lift: 3,
                legs: [3; 4],
                eyes: Eyes::Wide,
                look_y: if self.vel.1 > 0.0 { 1 } else { -1 },
                ..airborne
            },
        }
    }

    pub fn placement(&self) -> Placement {
        let u = self.unit;
        Placement {
            left: self.pos.0 - f64::from(CANVAS_W) / 2.0 * u,
            top: self.pos.1 - f64::from(GROUND_ROW) * u,
            pose: self.pose(),
        }
    }

    /// Liegt der Punkt (in Punkten) auf Clawd selbst?
    pub fn hits(&self, x: f64, y: f64) -> bool {
        let p = self.placement();
        art::is_solid(&p.pose, (x - p.left) / self.unit, (y - p.top) / self.unit)
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_some()
    }

    /// Ein Druck auf die Maustaste. `true`, wenn er Clawd getroffen hat.
    pub fn mouse_down(&mut self, now: f64, x: f64, y: f64) -> bool {
        if !self.hits(x, y) {
            return false;
        }
        self.press = Some(Press { start: (x, y), grab: (x - self.pos.0, y - self.pos.1), dragging: false });
        self.samples.clear();
        self.samples.push((now, (x, y)));
        true
    }

    pub fn mouse_drag(&mut self, now: f64, x: f64, y: f64) {
        let Some(press) = self.press.as_mut() else { return };
        if !press.dragging {
            if (x - press.start.0).hypot(y - press.start.1) <= DRAG_START {
                return;
            }
            press.dragging = true;
            self.state = State::Drag;
            self.vel = (0.0, 0.0);
        }
        self.pos = (x - press.grab.0, y - press.grab.1);
        self.samples.push((now, (x, y)));
        if self.samples.len() > 16 {
            self.samples.remove(0);
        }
    }

    pub fn mouse_up(&mut self, now: f64, _x: f64, _y: f64) {
        let Some(press) = self.press.take() else { return };
        if press.dragging {
            self.vel = self.release_velocity(now);
            self.state = State::Fly { happy: false };
        } else if self.state == State::Walk {
            self.vel = (0.0, HOP);
            self.state = State::Fly { happy: true };
        }
    }

    /// Der Schwung aus den letzten 0,08 s des Ziehens, wie in der Mac-App.
    fn release_velocity(&self, now: f64) -> (f64, f64) {
        let mut recent = self.samples.iter().filter(|(t, _)| now - t <= 0.08);
        let (Some(a), Some(b)) = (recent.next(), self.samples.last()) else { return (0.0, 0.0) };
        let dt = b.0 - a.0;
        if dt <= 0.01 {
            return (0.0, 0.0);
        }
        let (vx, vy) = ((b.1.0 - a.1.0) / dt, (b.1.1 - a.1.1) / dt);
        let speed = vx.hypot(vy);
        if speed < MIN_THROW {
            (0.0, 0.0)
        } else if speed > MAX_THROW {
            (vx * MAX_THROW / speed, vy * MAX_THROW / speed)
        } else {
            (vx, vy)
        }
    }

    /// Bilder pro Sekunde, die Clawd gerade braucht.
    pub fn desired_fps(&self) -> f64 {
        if self.press.is_some() || self.state != State::Walk { 60.0 } else { 30.0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const U: f64 = 5.0;

    fn area() -> Area {
        Area { x: 0.0, y: 0.0, w: 1000.0, h: 600.0 }
    }

    /// Mitte der Füße: die halbe Leinwand (10 Einheiten) rechts von der linken Kante.
    fn feet_x(a: &ProbeApp) -> f64 {
        a.placement().left + 10.0 * U
    }

    fn run(a: &mut ProbeApp, seconds: f64, area: Area) {
        for _ in 0..(seconds * 60.0).round() as usize {
            a.tick(1.0 / 60.0, area);
        }
    }

    /// Ein Punkt mitten auf dem Körper.
    fn body(a: &ProbeApp) -> (f64, f64) {
        let p = a.placement();
        (p.left + 9.5 * U, p.top + 5.5 * U)
    }

    #[test]
    fn stands_on_the_floor() {
        let a = ProbeApp::new(U, area());
        assert_eq!(a.placement().top, 600.0 - 12.0 * U);
    }

    #[test]
    fn walks_right_at_eight_units_per_second() {
        let mut a = ProbeApp::new(U, area());
        let x0 = a.placement().left;
        a.tick(0.05, area());
        assert!((a.placement().left - x0 - 2.0).abs() < 1e-9);
    }

    #[test]
    fn legs_change_every_1_6_units() {
        let mut a = ProbeApp::new(U, area());
        assert_eq!(a.placement().pose.legs, [2, 1, 2, 1]);
        for _ in 0..4 {
            a.tick(0.05, area()); // 4 × 2 pt = 8 pt = 1,6 Einheiten
        }
        assert_eq!(a.placement().pose.legs, [2, 2, 2, 2]);
    }

    #[test]
    fn turns_at_the_edge() {
        let mut a = ProbeApp::new(U, area());
        run(&mut a, 15.0, area()); // 450 pt bis zum Rand bei 40 pt/s, dann 3,75 s zurück
        assert!(feet_x(&a) < 950.0 - 100.0);
        assert_eq!(a.placement().pose.look_x, -1);
    }

    #[test]
    fn walks_inside_offset_area() {
        let a2 = Area { x: 100.0, y: 40.0, w: 800.0, h: 500.0 };
        let mut a = ProbeApp::new(U, a2);
        for _ in 0..2000 {
            a.tick(1.0 / 60.0, a2);
            let x = feet_x(&a);
            assert!((150.0 - 1e-9..=850.0 + 1e-9).contains(&x), "{x}");
            assert_eq!(a.placement().top, 540.0 - 12.0 * U);
        }
    }

    #[test]
    fn big_dt_is_clamped() {
        let mut a = ProbeApp::new(U, area());
        let x0 = a.placement().left;
        a.tick(5.0, area());
        assert!(a.placement().left - x0 <= 8.0 * U * 0.05 + 1e-9);
    }

    #[test]
    fn click_on_body_hops() {
        let mut a = ProbeApp::new(U, area());
        let (bx, by) = body(&a);
        assert!(a.mouse_down(0.0, bx, by));
        assert!(a.is_pressed());
        a.mouse_up(0.05, bx, by);
        assert!(!a.is_pressed());
        a.tick(1.0 / 60.0, area());
        assert!(a.placement().top < 540.0, "in der Luft");
        assert_eq!(a.desired_fps(), 60.0);
        run(&mut a, 2.0, area());
        assert_eq!(a.placement().top, 540.0, "wieder gelandet");
        assert_eq!(a.desired_fps(), 30.0);
    }

    #[test]
    fn click_beside_is_ignored() {
        let mut a = ProbeApp::new(U, area());
        let p = a.placement();
        assert!(!a.mouse_down(0.0, p.left - 1.0, p.top + 5.5 * U));
        assert!(!a.is_pressed());
        assert_eq!(a.placement(), p);
    }

    #[test]
    fn drag_moves_and_falls_back() {
        let mut a = ProbeApp::new(U, area());
        let start = a.placement();
        let (bx, by) = body(&a);
        assert!(a.mouse_down(0.0, bx, by));
        a.mouse_drag(0.5, bx, by - 200.0);
        let carried = a.placement();
        let expected = Pose {
            left_arm_up: true,
            right_arm_up: true,
            lift: 3,
            legs: [3, 2, 3, 2],
            eyes: Eyes::Wide,
            shadow: false,
            ..Pose::default()
        };
        assert_eq!(carried.pose, expected);
        assert!((carried.top - (start.top - 200.0)).abs() < 1e-9);
        a.mouse_up(1.0, bx, by - 200.0); // lange stillgehalten: kein Schwung
        run(&mut a, 2.0, area());
        assert_eq!(a.placement().top, 540.0);
    }

    #[test]
    fn throw_bounces_off_walls() {
        let mut a = ProbeApp::new(U, area());
        let (bx, by) = body(&a);
        assert!(a.mouse_down(0.0, bx, by));
        a.mouse_drag(0.02, bx - 50.0, by - 20.0);
        a.mouse_drag(0.04, bx - 100.0, by - 40.0); // 2500 pt/s nach links
        a.mouse_up(0.04, bx - 100.0, by - 40.0);
        for _ in 0..600 {
            a.tick(1.0 / 60.0, area());
            assert!(feet_x(&a) >= 9.0 * U - 1e-9, "{}", feet_x(&a));
        }
    }

    #[test]
    fn unit_px_is_whole_pixels() {
        assert_eq!(unit_px(5.0, 1.25), 6);
        assert_eq!(unit_px(5.0, 1.5), 8);
        assert_eq!(unit_px(5.0, 2.0), 10);
        assert_eq!(unit_px(0.1, 1.0), 1);
    }

    #[test]
    fn snap_rounds_to_device_pixels() {
        assert!((snap(10.3, 1.25) - 10.4).abs() < 1e-9);
    }
}
