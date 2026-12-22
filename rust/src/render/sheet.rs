//! Der Posenbogen (Port von `Icons.writeSheet` aus Clawd.swift): alle 16 Posen und neun Szenen mit Blasen und
//! Effekten auf einem Bild, so angeordnet wie bei der Mac-App. `--render-sheet` schreibt ihn als PNG.

use super::{overlay, text, Canvas};
use crate::core::art::{self, Eyes, Pose, Rgba};
use crate::core::bubble::{effect_anchor, effect_look, Bubble, Effect, EffectKind};
use crate::core::geometry::{Point, Rect};
use crate::core::words;

/// Zeit der Szenen; der Kringel zeigt dann „✻“.
const NOW: f64 = 100.5;
const POSE_UNIT: f64 = 6.0;
const SCENE_UNIT: f64 = 5.0;
const COLS: u32 = 5;
/// Zelle einer Pose: ihre Leinwand (120 × 78 Punkte) mit Rand und Beschriftung.
const CELL_W: f64 = 144.0;
const CELL_H: f64 = 112.0;
const SCENE_COLS: u32 = 3;
const SCENE_W: f64 = 240.0;
const SCENE_H: f64 = 175.0;
const BACKGROUND: Rgba = Rgba::new(38, 38, 41, 255);
const LABEL: Rgba = Rgba::new(217, 217, 217, 255);
const LABEL_SIZE: f64 = 12.0;

/// Eine Szene des Bogens: Beschriftung, Pose, Blase und Effekte zur Zeit `NOW`.
pub struct Scene {
    pub label: &'static str,
    pub pose: Pose,
    pub bubble: Option<Bubble>,
    pub effects: Vec<Effect>,
}

/// Die neun Szenen der Mac-App, mit denselben Posen, Blasen und Effekten.
pub fn scenes() -> Vec<Scene> {
    let stand = Pose::default();
    let flying = Pose { left_arm_up: true, right_arm_up: true, shadow: false, ..stand };
    let pondering = Pose { lift: 0, legs: [0; 4], look_y: -1, ..stand };
    let waving = Pose { right_arm_up: true, eyes: Eyes::Happy, ..stand };
    let hopping = Pose { legs: [1; 4], eyes: Eyes::Happy, ..flying };
    let says = |text: &str, spinner: bool| Some(Bubble { text: text.to_string(), spinner, until: f64::INFINITY });
    let effect =
        |kind, age: f64, life, (dx, dy), (drift, rise)| Effect { kind, born: NOW - age, life, dx, dy, drift, rise };
    let zee = |age| effect(EffectKind::Zee, age, 2.4, (25.0, 4.0), (9.0, 16.0));
    let heart = effect(EffectKind::Heart, 0.35, 1.1, (2.0, 4.0), (6.0, 44.0));
    let bang = effect(EffectKind::Bang, 0.3, 0.8, (0.0, 12.0), (0.0, 8.0));
    let scene = |label, pose, bubble, effects| Scene { label, pose, bubble, effects };
    vec![
        scene("denkt nach", Pose { look_y: -1, ..stand }, says("Pondering…", true), vec![]),
        scene("grüßt", waving, says("Moin!", false), vec![]),
        scene("schläft", Pose { lift: 0, legs: [0; 4], eyes: Eyes::Closed, ..stand }, None, vec![zee(0.5), zee(1.9)]),
        scene("angeklickt", hopping, None, vec![heart]),
        scene("hochgehoben", Pose { lift: 3, legs: [3, 2, 3, 2], eyes: Eyes::Wide, ..flying }, None, vec![bang]),
        scene("Claude liest", pondering, says("Liest…", true), vec![]),
        scene("Claude im Terminal", pondering, says("Führt Befehl aus…", true), vec![]),
        scene("Claude braucht dich", waving, says("Claude braucht dich!", false), vec![bang]),
        scene("Claude ist fertig", hopping, says("Fertig!", false), vec![heart]),
    ]
}

/// Der ganze Bogen, 720 × 983 Punkte mit `scale` Pixeln pro Punkt (Posen in ganzen Pixeln pro Rastereinheit).
pub fn sheet(scale: f64) -> Canvas {
    let poses = art::named_poses();
    let scenes = scenes();
    let pose_rows = (poses.len() as u32).div_ceil(COLS);
    let scene_rows = (scenes.len() as u32).div_ceil(SCENE_COLS);
    let (pose_w, pose_h) = (f64::from(art::CANVAS_W) * POSE_UNIT, f64::from(art::CANVAS_H) * POSE_UNIT);
    let scenes_top = CELL_H * f64::from(pose_rows);
    let (width, height) = (CELL_W * f64::from(COLS), scenes_top + SCENE_H * f64::from(scene_rows) + 10.0);

    let mut c = Canvas::new((width * scale).round() as u32, (height * scale).round() as u32);
    c.fill_rect(0.0, 0.0, f64::from(c.width), f64::from(c.height), BACKGROUND);
    let label = |c: &mut Canvas, text: &str, x: f64, baseline: f64| {
        let cell = text::EM_ADVANCE * LABEL_SIZE;
        text::draw(c, text, Point::new(x, baseline), LABEL_SIZE, cell, LABEL, scale);
    };

    for (i, (name, pose)) in (0u32..).zip(&poses) {
        let (left, top) = (f64::from(i % COLS) * CELL_W + 12.0, f64::from(i / COLS) * CELL_H + 10.0);
        c.fill_rect(left * scale, top * scale, pose_w * scale, pose_h * scale, Rgba::new(255, 255, 255, 13));
        c.draw_pose(pose, (POSE_UNIT * scale).round() as u32, left * scale, top * scale);
        label(&mut c, name, left, top + pose_h + 15.0);
    }

    let canvas_w = f64::from(art::CANVAS_W) * SCENE_UNIT;
    for (i, scene) in (0u32..).zip(&scenes) {
        let (row, col) = (i / SCENE_COLS, i % SCENE_COLS);
        let cell = Rect::new(f64::from(col) * SCENE_W, scenes_top + f64::from(row) * SCENE_H, SCENE_W, SCENE_H);
        let shade = if (row + col) % 2 == 0 { 10 } else { 18 };
        c.fill_rect(cell.x * scale, cell.y * scale, cell.w * scale, cell.h * scale, Rgba::new(255, 255, 255, shade));
        let origin = Point::new(cell.mid_x() - canvas_w / 2.0, cell.y + 88.0);
        c.draw_pose(&scene.pose, (SCENE_UNIT * scale).round() as u32, origin.x * scale, origin.y * scale);
        // Oberkante des Kopfes: dort zeigt die Spitze der Blase hin.
        let head = origin.y + f64::from(art::GROUND_ROW - scene.pose.lift - 8) * SCENE_UNIT;
        let anchor = Point::new(cell.mid_x(), head);
        let star = Some(words::spinner_frame(NOW));
        let shown = scene.bubble.as_ref().map(|b| overlay::draw_bubble(&mut c, b, anchor, cell, star, true, scale));
        let from = effect_anchor(anchor, shown);
        for look in scene.effects.iter().filter_map(|e| effect_look(e, from, NOW, SCENE_UNIT)) {
            overlay::draw_effect(&mut c, &look, scale);
        }
        label(&mut c, scene.label, cell.x + 10.0, cell.bottom() - 7.0);
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art::ORANGE;

    fn sheet2() -> &'static Canvas {
        static SHEET: std::sync::OnceLock<Canvas> = std::sync::OnceLock::new();
        SHEET.get_or_init(|| sheet(2.0))
    }

    fn rgba(c: &Canvas, x: u32, y: u32) -> [u8; 4] {
        c.pixel(x, y)
    }

    #[test]
    fn sheet_has_the_mac_size() {
        assert_eq!((sheet2().width, sheet2().height), (1440, 1966));
    }

    #[test]
    fn poses_where_the_mac_puts_them() {
        let c = sheet2();
        assert_eq!(rgba(c, 2, 2), [38, 38, 41, 255], "Hintergrund");
        for (i, (name, pose)) in (0u32..).zip(art::named_poses()) {
            // Leinwand der Pose (unit 6) bei (Spalte · 144 + 12, Reihe · 112 + 10) Punkten.
            let (left, top) = ((i % 5 * 144 + 12) * 2, (i / 5 * 112 + 10) * 2);
            assert_eq!(rgba(c, left + 2, top + 2), [49, 49, 52, 255], "Grund hinter „{name}“");
            // Mitte des Körpers: Spalte 10, zwei Reihen unter den Augen.
            let row = (art::GROUND_ROW - pose.lift - 8 + 6) as u32;
            let [r, g, b, a] = rgba(c, left + 10 * 12 + 6, top + row * 12 + 6);
            assert_eq!([r, g, b, a], [ORANGE.r, ORANGE.g, ORANGE.b, 255], "Körper von „{name}“");
        }
        assert_eq!(rgba(c, 10, (448 + 5) * 2), [47, 47, 49, 255], "Grund der ersten Szene");
        assert_eq!(rgba(c, 490, (448 + 5) * 2), [53, 53, 56, 255], "Grund der zweiten Szene");
    }

    #[test]
    fn scene_bubbles_where_the_mac_puts_them() {
        let c = sheet2();
        // Im Bild der Mac-App beginnt „Moin!“ bei x 332 pt und „Claude braucht dich!“ bei x 277 pt; ihr linker
        // Rand (1 pt breit) ist heller als die Füllung daneben.
        let bubbles = [(448.0 + 79.5, 663, "Moin!"), (798.0 + 79.5, 553, "Claude braucht dich!")];
        for (mid, edge, name) in bubbles {
            let y = (mid * 2.0) as u32;
            let fill = rgba(c, edge + 8, y)[0];
            for x in [edge, edge + 1] {
                assert!(rgba(c, x, y)[0] > fill + 15, "Rand von „{name}“ bei x {x}: {:?}", rgba(c, x, y));
            }
            assert!(rgba(c, edge - 3, y)[0] < rgba(c, edge, y)[0], "links neben „{name}“ keine Blase mehr");
        }
    }
}
