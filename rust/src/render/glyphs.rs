//! Zeichen, die die eingebettete Schrift nicht hat: Claude Codes Kringel und die Buchstaben „z“ und „!“
//! der Effekte. Gezeichnet als Formen nach dem Bild der Mac-App; Pfade in Punkten, y nach unten.

use crate::core::geometry::{Point, Rect};
use std::f64::consts::TAU;
use tiny_skia as sk;

/// Stützpunkte eines Viertelkreises als Bézier-Kurve, als Anteil am Radius.
const KAPPA: f64 = 0.5523;

/// Mitte des Kringels in einer Denkblase; `line` ist der Anfang der Kringel-Spalte auf der Grundlinie.
/// Gemessen im Bild der Mac-App: 3,6 pt rechts vom Spaltenanfang, 3,75 pt über der Grundlinie.
pub fn star_center(line: Point) -> Point {
    Point::new(line.x + 3.6, line.y - 3.75)
}

/// Das Bild des Kringels `frame` (eines aus `words::SPINNER`) in der Schriftgröße `size` um `center`;
/// `None` für jeden anderen Text.
pub fn star(frame: &str, center: Point, size: f64) -> Option<sk::Path> {
    // Speichen: Anzahl, Abstand der runden Spitze von der Mitte, Radius der Spitze, halbe Breite an der Mitte.
    // „✻“ ist im Bild der Mac-App vermessen (bei 12 pt etwa 6,8 × 7,5 pt), die anderen sind ihm nachgebaut.
    let (count, reach, tip, waist) = match frame {
        "·" => return sk::PathBuilder::from_circle(center.x as f32, center.y as f32, (0.09 * size) as f32),
        "✢" => (4, 0.22, 0.09, 0.03),
        "✳" => (8, 0.25, 0.045, 0.045),
        "∗" => (6, 0.24, 0.05, 0.05),
        "✻" => (6, 0.233, 0.079, 0.018),
        "✽" => (6, 0.22, 0.105, 0.05),
        _ => return None,
    };
    let mut path = sk::PathBuilder::new();
    for i in 0..count {
        let angle = TAU * f64::from(i) / f64::from(count);
        spoke(&mut path, center, angle, reach * size, tip * size, waist * size);
    }
    path.finish()
}

/// Eine Speiche von `center` nach außen in Richtung `angle` (0 = nach oben, im Uhrzeigersinn): an der Mitte
/// `waist` halb breit, außen eine runde Spitze mit Radius `tip`, deren Mitte `reach` von `center` liegt.
fn spoke(path: &mut sk::PathBuilder, center: Point, angle: f64, reach: f64, tip: f64, waist: f64) {
    let (out, side) = ((angle.sin(), -angle.cos()), (angle.cos(), angle.sin()));
    let at = |u: f64, v: f64| ((center.x + u * out.0 + v * side.0) as f32, (center.y + u * out.1 + v * side.1) as f32);
    let k = KAPPA * tip;
    let [start, to_tip] = [at(0.0, -waist), at(reach, -tip)];
    path.move_to(start.0, start.1);
    path.line_to(to_tip.0, to_tip.1);
    for [c1, c2, end] in [
        [at(reach + k, -tip), at(reach + tip, -k), at(reach + tip, 0.0)],
        [at(reach + tip, k), at(reach + k, tip), at(reach, tip)],
    ] {
        path.cubic_to(c1.0, c1.1, c2.0, c2.1, end.0, end.1);
    }
    let back = at(0.0, waist);
    path.line_to(back.0, back.1);
    path.close();
}

/// Das „z“ der schlafenden Figur, wie SF Pro Rounded Black in der Mac-App um `center` gesetzt: die Tinte sitzt
/// etwas unter der Mitte, 0,46 × 0,54 der Größe, Balken 0,15 dick (an den Bogen der Mac-App angepasst).
pub fn zee(center: Point, size: f64) -> Option<sk::Path> {
    let (cx, cy) = (center.x - 0.005 * size, center.y + 0.08 * size);
    let (w, h, bar, slant) = (0.23 * size, 0.27 * size, 0.15 * size, 0.225 * size);
    let corners = [
        (-w, -h),
        (w, -h),
        (w, -h + bar),
        (-w + slant, h - bar),
        (w, h - bar),
        (w, h),
        (-w, h),
        (-w, h - bar),
        (w - slant, -h + bar),
        (-w, -h + bar),
    ];
    rounded_polygon(&corners.map(|(x, y)| (cx + x, cy + y)), 0.04 * size)
}

/// Das „!“ der erschrockenen Figur, wie SF Pro Rounded Black in der Mac-App um `center` gesetzt: ein Balken
/// mit runden Enden und ein etwas breiterer runder Punkt, zusammen 0,74 der Größe hoch (an den Bogen der
/// Mac-App angepasst).
pub fn bang(center: Point, size: f64) -> Option<sk::Path> {
    let (x, half) = (center.x - 0.007 * size, 0.095 * size);
    let bar = Rect::new(x - half, center.y - 0.368 * size, 2.0 * half, 0.496 * size);
    let mut path = sk::PathBuilder::new();
    path.push_path(&super::rounded_rect(bar, half)?);
    path.push_circle(x as f32, (center.y + 0.272 * size) as f32, (0.103 * size) as f32);
    path.finish()
}

/// Ein Vieleck mit gerundeten Ecken (Radius `r`, höchstens die halbe Kantenlänge).
fn rounded_polygon(corners: &[(f64, f64)], r: f64) -> Option<sk::Path> {
    let n = corners.len();
    let mut path = sk::PathBuilder::new();
    for (i, &corner) in corners.iter().enumerate() {
        let toward = |to: (f64, f64)| {
            let (dx, dy) = (to.0 - corner.0, to.1 - corner.1);
            let len = dx.hypot(dy);
            let t = if len > 0.0 { r.min(len / 2.0) / len } else { 0.0 };
            ((corner.0 + dx * t) as f32, (corner.1 + dy * t) as f32)
        };
        let (from, to) = (toward(corners[(i + n - 1) % n]), toward(corners[(i + 1) % n]));
        if i == 0 {
            path.move_to(from.0, from.1);
        } else {
            path.line_to(from.0, from.1);
        }
        path.quad_to(corner.0 as f32, corner.1 as f32, to.0, to.1);
    }
    path.close();
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art::Rgba;
    use crate::core::words::SPINNER;
    use crate::render::Canvas;

    const C: Point = Point::new(20.0, 20.0);
    const WHITE: Rgba = Rgba::new(255, 255, 255, 255);

    /// Abstand von links, oben, rechts und unten zur Mitte `C`.
    fn reach(path: &sk::Path) -> [f64; 4] {
        let b = path.bounds();
        [C.x - f64::from(b.left()), C.y - f64::from(b.top()), f64::from(b.right()) - C.x, f64::from(b.bottom()) - C.y]
    }

    /// Gemalte Fläche in Quadratpunkten.
    fn painted_area(path: &sk::Path) -> f64 {
        let mut c = Canvas::new(160, 160);
        c.fill_path(path, WHITE, 4.0);
        c.pixels.chunks(4).map(|p| f64::from(p[3]) / 255.0).sum::<f64>() / 16.0
    }

    #[test]
    fn star_sits_where_the_mac_draws_it() {
        // Bogen der Mac-App, „Pondering…“: Spalte ab x 75, Grundlinie bei y 84, Kringel-Mitte bei (78,6 | 80,25).
        let c = star_center(Point::new(75.0, 84.0));
        assert!((c.x - 78.6).abs() < 0.01 && (c.y - 80.25).abs() < 0.01, "{c:?}");
    }

    #[test]
    fn every_spinner_frame_has_a_shape() {
        for frame in SPINNER {
            let path = star(frame, C, 12.0);
            assert!(path.is_some(), "kein Bild für „{frame}“");
            for d in reach(&path.unwrap()) {
                assert!((0.0..=4.5).contains(&d), "„{frame}“ reicht {d} pt von der Mitte");
            }
        }
    }

    #[test]
    fn other_text_is_not_a_star() {
        for text in ["", "a", "*", "✻✻", "Pondering…"] {
            assert!(star(text, C, 12.0).is_none(), "„{text}“ ist kein Kringel");
        }
    }

    #[test]
    fn dot_is_smallest_heavy_star_biggest() {
        let area = |frame: &str| painted_area(&star(frame, C, 12.0).unwrap());
        for other in ["✢", "✳", "∗", "✻"] {
            assert!(area("·") < area(other), "„·“ ist kleiner als „{other}“");
            assert!(area("✽") > area(other), "„✽“ ist größer als „{other}“");
        }
    }

    #[test]
    fn zee_and_bang_scale_with_size() {
        for (name, shape) in [("z", zee as fn(Point, f64) -> Option<sk::Path>), ("!", bang)] {
            let (small, big) = (reach(&shape(C, 12.0).unwrap()), reach(&shape(C, 24.0).unwrap()));
            for (s, b) in small.into_iter().zip(big) {
                assert!(s > 0.0 && (b - 2.0 * s).abs() < 1e-3, "„{name}“: {small:?} bei 12, {big:?} bei 24");
            }
        }
    }

    #[test]
    fn bang_has_a_separate_dot() {
        let mut c = Canvas::new(60, 80);
        c.fill_path(&bang(Point::new(15.0, 20.0), 24.0).unwrap(), WHITE, 2.0);
        let ink: Vec<bool> = (0..c.height).map(|y| (0..c.width).any(|x| c.pixel(x, y)[3] > 0)).collect();
        let (first, last) = (ink.iter().position(|&i| i).unwrap(), ink.iter().rposition(|&i| i).unwrap());
        assert!(ink[first..=last].contains(&false), "zwischen Balken und Punkt bleibt eine Zeile frei");
    }
}
