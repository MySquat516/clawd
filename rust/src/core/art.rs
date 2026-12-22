//! Clawds Aussehen als Daten: die Posen und woraus sie gemalt werden (Port von `Art` in Clawd.swift).
//!
//! Clawd ist das kleine Wesen aus dem Begrüßungsbildschirm von Claude Code: ein Körper aus
//! 12 × 8 Einheiten mit zwei Augen, Stummelarmen an den Seiten und vier kurzen Beinen.
//! Die Leinwand ist 20 × 13 Einheiten groß, Clawd steht auf Reihe 12, y wächst nach unten.

pub const CANVAS_W: i32 = 20;
pub const CANVAS_H: i32 = 13;
pub const GROUND_ROW: i32 = 12;
pub const MARGIN: i32 = 1;
pub const LEG_COLUMNS: [i32; 4] = [4, 6, 11, 13];

/// Eine Farbe in sRGB mit gerader, nicht vormultiplizierter Deckkraft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

pub const ORANGE: Rgba = Rgba::new(215, 119, 87, 255);
/// (0.07, 0.06, 0.05) aus Clawd.swift, auf 0–255 gerundet.
pub const INK: Rgba = Rgba::new(18, 15, 13, 255);
/// Schwarz mit Deckkraft 0.22.
pub const SHADOW: Rgba = Rgba::new(0, 0, 0, 56);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Eyes {
    Open,
    Half,
    Closed,
    Happy,
    Wide,
}

/// Ein Bild von Clawd, in Rastereinheiten beschrieben.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    /// Abstand zwischen Körperunterseite und Boden.
    pub lift: i32,
    /// Beinlängen von links nach rechts.
    pub legs: [i32; 4],
    pub left_arm_up: bool,
    pub right_arm_up: bool,
    pub eyes: Eyes,
    /// −1 links, 0 geradeaus, 1 rechts.
    pub look_x: i32,
    /// −1 hoch, 0 geradeaus, 1 runter.
    pub look_y: i32,
    pub shadow: bool,
}

impl Default for Pose {
    /// Stehen.
    fn default() -> Self {
        Self {
            lift: 2,
            legs: [2; 4],
            left_arm_up: false,
            right_arm_up: false,
            eyes: Eyes::Open,
            look_x: 0,
            look_y: 0,
            shadow: true,
        }
    }
}

/// Ein Stück der Zeichnung, in Rastereinheiten mit Rand, y nach unten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    /// Ein Rechteck aus ganzen Rasterzellen.
    Cell { x: i32, y: i32, w: i32, h: i32, color: Rgba },
    /// Der Schatten unter den Füßen: eine Ellipse um (cx, cy).
    Shadow { cx: f64, cy: f64, w: f64, h: f64 },
}

/// Woraus die Pose gemalt wird, in Malreihenfolge: Schatten, Beine, Körper, Arme, Augen.
pub fn shapes(p: &Pose) -> Vec<Shape> {
    let mut out = Vec::with_capacity(16);
    if p.shadow {
        out.push(Shape::Shadow { cx: f64::from(MARGIN + 9), cy: f64::from(GROUND_ROW), w: 13.0, h: 1.4 });
    }
    let mut cell = |x: i32, y: i32, w: i32, h: i32, color: Rgba| {
        out.push(Shape::Cell { x: MARGIN + x, y, w, h, color });
    };
    let top = GROUND_ROW - p.lift - 8;

    for (x, &len) in LEG_COLUMNS.iter().zip(&p.legs) {
        if len > 0 {
            cell(*x, top + 8, 1, len, ORANGE);
        }
    }
    cell(3, top, 12, 8, ORANGE);
    if p.left_arm_up {
        cell(1, top + 2, 2, 2, ORANGE);
        cell(1, top + 1, 1, 1, ORANGE);
    } else {
        cell(1, top + 4, 2, 2, ORANGE);
    }
    if p.right_arm_up {
        cell(15, top + 2, 2, 2, ORANGE);
        cell(16, top + 1, 1, 1, ORANGE);
    } else {
        cell(15, top + 4, 2, 2, ORANGE);
    }

    let (lx, rx, ey) = (5 + p.look_x, 12 + p.look_x, top + 2 + p.look_y);
    match p.eyes {
        Eyes::Open => {
            cell(lx, ey, 1, 2, INK);
            cell(rx, ey, 1, 2, INK);
        }
        Eyes::Half => {
            cell(lx, ey + 1, 1, 1, INK);
            cell(rx, ey + 1, 1, 1, INK);
        }
        Eyes::Closed => {
            cell(lx - 1, ey + 1, 2, 1, INK);
            cell(rx, ey + 1, 2, 1, INK);
        }
        Eyes::Happy => {
            for (dx, dy) in [(-1, 1), (0, 0), (1, 1)] {
                cell(lx + dx, ey + dy, 1, 1, INK);
                cell(rx + dx, ey + dy, 1, 1, INK);
            }
        }
        Eyes::Wide => {
            cell(lx, ey - 1, 1, 3, INK);
            cell(rx, ey - 1, 1, 3, INK);
        }
    }
    out
}

/// Liegt der Punkt (in Rastereinheiten) auf Clawd selbst? Der Schatten zählt nicht.
pub fn is_solid(p: &Pose, gx: f64, gy: f64) -> bool {
    shapes(p).iter().any(|s| match *s {
        Shape::Cell { x, y, w, h, .. } => {
            f64::from(x) <= gx && gx < f64::from(x + w) && f64::from(y) <= gy && gy < f64::from(y + h)
        }
        Shape::Shadow { .. } => false,
    })
}

/// Die 16 Posen aus dem Posenbogen der Mac-App, mit denselben Namen und Werten.
pub fn named_poses() -> Vec<(&'static str, Pose)> {
    let stand = Pose::default();
    // Arme hoch und kein Schatten: Clawd ist in der Luft.
    let flying = Pose { left_arm_up: true, right_arm_up: true, shadow: false, ..stand };
    vec![
        ("stehen", stand),
        ("laufen 1", Pose { legs: [2, 1, 2, 1], look_x: 1, ..stand }),
        ("laufen 2", Pose { look_x: 1, ..stand }),
        ("laufen 3", Pose { legs: [1, 2, 1, 2], look_x: 1, ..stand }),
        ("blinzeln", Pose { eyes: Eyes::Closed, ..stand }),
        ("schaut links", Pose { look_x: -1, ..stand }),
        ("schaut hoch", Pose { look_y: -1, ..stand }),
        ("sitzen", Pose { lift: 0, legs: [0; 4], ..stand }),
        ("schlafen", Pose { lift: 0, legs: [0; 4], eyes: Eyes::Closed, ..stand }),
        ("landen", Pose { lift: 1, legs: [1; 4], eyes: Eyes::Closed, ..stand }),
        ("hüpfen", Pose { legs: [1; 4], eyes: Eyes::Happy, ..flying }),
        ("fallen", Pose { lift: 3, legs: [3; 4], eyes: Eyes::Wide, ..flying }),
        ("getragen", Pose { lift: 3, legs: [3, 2, 3, 2], eyes: Eyes::Wide, ..flying }),
        ("winken", Pose { right_arm_up: true, eyes: Eyes::Happy, ..stand }),
        ("aufwachen", Pose { left_arm_up: true, right_arm_up: true, eyes: Eyes::Wide, look_y: -1, ..stand }),
        ("denkt mit", Pose { lift: 0, legs: [0; 4], look_y: -1, ..stand }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standing_body() {
        assert!(shapes(&Pose::default()).contains(&Shape::Cell { x: 4, y: 2, w: 12, h: 8, color: ORANGE }));
    }

    #[test]
    fn standing_legs() {
        for x in [5, 7, 12, 14] {
            assert!(shapes(&Pose::default()).contains(&Shape::Cell { x, y: 10, w: 1, h: 2, color: ORANGE }));
        }
    }

    #[test]
    fn open_eyes_follow_look() {
        let p = Pose { look_x: 1, look_y: -1, ..Pose::default() };
        assert!(shapes(&p).contains(&Shape::Cell { x: 7, y: 3, w: 1, h: 2, color: INK }));
        assert!(shapes(&p).contains(&Shape::Cell { x: 14, y: 3, w: 1, h: 2, color: INK }));
    }

    #[test]
    fn sixteen_named_poses() {
        let n = named_poses();
        assert_eq!(n.len(), 16);
        assert_eq!(n[0].0, "stehen");
        assert_eq!(n[15].0, "denkt mit");
    }

    #[test]
    fn shadow_is_not_solid() {
        assert!(!is_solid(&Pose::default(), 10.0, 12.3));
    }

    #[test]
    fn corner_is_not_solid() {
        assert!(!is_solid(&Pose::default(), 0.5, 0.5));
    }

    #[test]
    fn body_is_solid() {
        assert!(is_solid(&Pose::default(), 9.5, 5.5));
    }
}
