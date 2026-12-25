//! Sprechblasen, der drehende Kringel und die kleinen Effekte über Clawds Kopf (Port von `OverlayArt` und
//! `OverlayView` aus Clawd.swift). Lage und Maße kommen aus `core::bubble`; gemalt wird in Punkten mal `scale`.

use super::{glyphs, rounded_rect, text, Canvas};
use crate::core::art::{Rgba, ORANGE};
use crate::core::bubble::{
    bubble_rect, effect_anchor, effect_look, tail_x, text_origin, Bubble, Effect, EffectLook, EffectShape, ADVANCE,
    BASELINE, CORNER, OVERLAY_H, OVERLAY_W, TEXT_SIZE,
};
use crate::core::geometry::{Point, Rect};
use crate::core::words;
use tiny_skia as sk;

/// Schatten der Blase wie `NSShadow` in der Mac-App: Schwarz mit 28 %, Unschärfe 6, 1 Punkt nach unten.
const SHADOW: Rgba = Rgba::new(0, 0, 0, 71);
const PINK: Rgba = Rgba::new(247, 102, 120, 255);
/// Umriss von „z“ und „!“ (Weiß 0,08), 4 % der Schriftgröße breit.
const OUTLINE: Rgba = Rgba::new(20, 20, 20, 255);
const HEART_ROWS: [&str; 6] = [".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."];

/// Füllung, Rand und Worte einer Blase im dunklen oder hellen Erscheinungsbild.
pub fn bubble_colors(dark: bool) -> (Rgba, Rgba, Rgba) {
    if dark {
        (Rgba::new(33, 31, 28, 245), Rgba::new(255, 255, 255, 41), Rgba::new(237, 237, 237, 255))
    } else {
        (Rgba::new(255, 255, 255, 247), Rgba::new(0, 0, 0, 36), Rgba::new(31, 31, 31, 255))
    }
}

/// Ein Pfad durch die Punkte; mit `close` geschlossen.
fn polyline(points: &[(f64, f64)], close: bool) -> Option<sk::Path> {
    let mut path = sk::PathBuilder::new();
    for (i, &(x, y)) in points.iter().enumerate() {
        if i == 0 {
            path.move_to(x as f32, y as f32);
        } else {
            path.line_to(x as f32, y as f32);
        }
    }
    if close {
        path.close();
    }
    path.finish()
}

/// Malt die Sprechblase wie die Mac-App: Schatten, Füllung, Rand, Spitze, Worte und, wenn `star` ein Bild
/// des Kringels ist, den Kringel. Gibt zurück, wo die Blase hinkam.
pub fn draw_bubble(
    canvas: &mut Canvas,
    b: &Bubble,
    anchor: Point,
    bounds: Rect,
    star: Option<&str>,
    dark: bool,
    scale: f64,
) -> Rect {
    let (fill, edge, ink) = bubble_colors(dark);
    let rect = bubble_rect(b, anchor, bounds);
    let tx = tail_x(anchor, rect);
    let (bottom, tip_y) = (rect.bottom(), anchor.y - 1.0);
    let box_path = rounded_rect(rect, CORNER);
    let tip = polyline(&[(tx - 5.0, bottom - 1.0), (tx - 1.0, tip_y), (tx + 5.0, bottom - 1.0)], true);
    let sides = polyline(&[(tx - 5.0, bottom), (tx - 1.0, tip_y), (tx + 5.0, bottom)], false);

    // Wie in der Mac-App wirft jede gefüllte Form ihren eigenen Schatten.
    for path in [&box_path, &tip].into_iter().flatten() {
        canvas.soft_shadow(path, SHADOW, 6.0, 1.0, scale);
    }
    for path in [&box_path, &tip].into_iter().flatten() {
        canvas.fill_path(path, fill, scale);
    }
    if let Some(path) = &box_path {
        canvas.stroke_path(path, edge, 1.0, scale);
    }
    if let Some(path) = &tip {
        canvas.fill_path(path, fill, scale); // verdeckt den Rand, wo die Spitze ansetzt
    }
    if let Some(path) = &sides {
        canvas.stroke_path(path, edge, 1.0, scale);
    }

    text::draw(canvas, &b.text, text_origin(b, rect), TEXT_SIZE, ADVANCE, ink, scale);
    if let (true, Some(frame)) = (b.spinner, star) {
        draw_star(canvas, frame, rect, scale);
    }
    rect
}

/// Malt ein Bild des Kringels in die Kringel-Spalte der Blase `bubble`.
pub fn draw_star(canvas: &mut Canvas, frame: &str, bubble: Rect, scale: f64) {
    let line = Point::new(bubble.x + 9.0, bubble.bottom() - BASELINE);
    if let Some(path) = glyphs::star(frame, glyphs::star_center(line), TEXT_SIZE) {
        canvas.fill_path(&path, ORANGE, scale);
    }
}

/// Die Farbe mit `alpha` (0 bis 1) mal ihrer eigenen Deckkraft.
fn faded(color: Rgba, alpha: f64) -> Rgba {
    Rgba { a: (f64::from(color.a) * alpha.clamp(0.0, 1.0)).round() as u8, ..color }
}

/// Malt ein Herz, ein „z“ oder ein „!“.
pub fn draw_effect(canvas: &mut Canvas, look: &EffectLook, scale: f64) {
    let (path, color, size) = match look.shape {
        EffectShape::Heart { center, cell } => {
            // Wie `Art.drawHeart`: ganze Zellen um die Mitte, ohne Kantenglättung.
            for (row, line) in (0..).zip(HEART_ROWS) {
                for (col, _) in (0..).zip(line.chars()).filter(|&(_, ch)| ch == '#') {
                    let (x, y) = (center.x + (f64::from(col) - 3.5) * cell, center.y + (f64::from(row) - 3.0) * cell);
                    canvas.fill_rect(x * scale, y * scale, cell * scale, cell * scale, faded(PINK, look.alpha));
                }
            }
            return;
        }
        EffectShape::Zee { center, size } => (glyphs::zee(center, size), Rgba::new(255, 255, 255, 255), size),
        EffectShape::Bang { center, size } => (glyphs::bang(center, size), ORANGE, size),
    };
    if let Some(path) = path {
        canvas.fill_path(&path, faded(color, look.alpha), scale);
        canvas.stroke_path(&path, faded(OUTLINE, look.alpha), 0.04 * size, scale);
    }
}

/// Das ganze Overlay (220 × 100 Punkte) zur Zeit `now`, wie `OverlayView.draw`: die Blase mit dem Kringel
/// zu dieser Zeit, darüber die Effekte. `anchor` ist die Oberkante des Kopfes im Overlay.
pub fn overlay(
    bubble: Option<&Bubble>,
    effects: &[Effect],
    anchor: Point,
    now: f64,
    unit: f64,
    dark: bool,
    scale: f64,
) -> Canvas {
    let mut canvas = Canvas::new((OVERLAY_W * scale).round() as u32, (OVERLAY_H * scale).round() as u32);
    let bounds = Rect::new(0.0, 0.0, OVERLAY_W, OVERLAY_H);
    let star = words::spinner_frame(now);
    let shown = bubble.map(|b| draw_bubble(&mut canvas, b, anchor, bounds, Some(star), dark, scale));
    let from = effect_anchor(anchor, shown);
    for look in effects.iter().filter_map(|e| effect_look(e, from, now, unit)) {
        draw_effect(&mut canvas, &look, scale);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::bubble::{star_rect, EffectKind, OVERLAY_HEAD};

    const SCALE: f64 = 2.0;
    const HEAD: Point = Point::new(110.0, OVERLAY_HEAD);
    const BOUNDS: Rect = Rect::new(0.0, 0.0, OVERLAY_W, OVERLAY_H);

    fn bubble(text: &str, spinner: bool) -> Bubble {
        Bubble { text: text.to_string(), spinner, until: f64::INFINITY }
    }

    fn effect(kind: EffectKind) -> Effect {
        Effect { kind, born: 10.0, life: 1.0, dx: 0.0, dy: 12.0, drift: 0.0, rise: 0.0 }
    }

    /// Das Pixel unter dem Punkt `p`, mit gerader (nicht vormultiplizierter) Farbe.
    fn at(c: &Canvas, p: Point) -> [u8; 4] {
        let [r, g, b, a] = c.pixel((p.x * SCALE) as u32, (p.y * SCALE) as u32);
        let straight = |v: u8| if a == 0 { 0 } else { ((u32::from(v) * 255 + u32::from(a) / 2) / u32::from(a)) as u8 };
        [straight(r), straight(g), straight(b), a]
    }

    fn near(px: [u8; 4], rgb: [u8; 3], tolerance: u8) -> bool {
        px[..3].iter().zip(rgb).all(|(&v, w)| v.abs_diff(w) <= tolerance)
    }

    /// Alle Pixel im Rechteck (Punkte) mit gerader Farbe.
    fn pixels_in(c: &Canvas, r: Rect) -> Vec<[u8; 4]> {
        let (x0, y0) = ((r.x * SCALE) as u32, (r.y * SCALE) as u32);
        let (x1, y1) = ((r.right() * SCALE) as u32, (r.bottom() * SCALE) as u32);
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| at(c, Point::new((f64::from(x) + 0.5) / SCALE, (f64::from(y) + 0.5) / SCALE)))
            .collect()
    }

    /// Prüft Füllung, Rand und Worte einer „Moin!“-Blase.
    fn check_colors(dark: bool, fill: [u8; 3], edge_lighter: bool, words: [u8; 3]) {
        let b = bubble("Moin!", false);
        let c = overlay(Some(&b), &[], HEAD, 0.0, 5.0, dark, SCALE);
        let r = bubble_rect(&b, HEAD, BOUNDS);
        let inside = at(&c, Point::new(r.x + 5.0, r.y + 11.5));
        assert!(near(inside, fill, 3) && inside[3] >= 245, "Füllung: {inside:?}");
        let edge = at(&c, Point::new(r.x + 30.0, r.y + 0.25));
        let step = i32::from(edge[0]) - i32::from(inside[0]);
        assert!(if edge_lighter { step > 20 } else { step < -20 }, "Rand: {edge:?}, Füllung: {inside:?}");
        let origin = text_origin(&b, r);
        let letter = Rect::new(origin.x, origin.y - 9.0, ADVANCE, 9.0); // das „M“
        let in_letter = pixels_in(&c, letter);
        assert!(in_letter.iter().any(|&px| near(px, words, 3) && px[3] >= 245), "Worte in {words:?}");
    }

    #[test]
    fn dark_bubble_colors() {
        check_colors(true, [33, 31, 28], true, [237, 237, 237]);
    }

    #[test]
    fn light_bubble_colors() {
        check_colors(false, [255, 255, 255], false, [31, 31, 31]);
    }

    #[test]
    fn tail_points_at_the_head() {
        let b = bubble("Moin!", false);
        let c = overlay(Some(&b), &[], HEAD, 0.0, 5.0, true, SCALE);
        let r = bubble_rect(&b, HEAD, BOUNDS);
        let tx = tail_x(HEAD, r);
        assert!(at(&c, Point::new(tx, r.bottom() + 3.0))[3] >= 240, "Spitze unter der Blase");
        assert!(at(&c, Point::new(tx + 3.0, r.bottom() + 3.0))[3] < 160, "neben der Spitze nur Schatten");
    }

    #[test]
    fn shadow_below_the_bubble() {
        let b = bubble("Moin!", false);
        let c = overlay(Some(&b), &[], HEAD, 0.0, 5.0, true, SCALE);
        let r = bubble_rect(&b, HEAD, BOUNDS);
        let shadow = at(&c, Point::new(r.x + 14.0, r.bottom() + 2.0));
        assert!(shadow[3] > 0 && shadow[3] < 71, "weicher Schatten unter der Blase: {shadow:?}");
    }

    #[test]
    fn thinking_bubble_has_an_orange_star() {
        let b = bubble("Pondering…", true);
        let c = overlay(Some(&b), &[], HEAD, 100.5, 5.0, true, SCALE);
        let column = star_rect(bubble_rect(&b, HEAD, BOUNDS));
        assert!(pixels_in(&c, column).iter().any(|&px| near(px, [215, 119, 87], 3) && px[3] >= 245));
    }

    #[test]
    fn heart_pixels_like_the_mac() {
        // heartRows der Mac-App; Zelle bei unit 5: round(5 · 0,55) = 3 Punkte = 6 Pixel.
        let rows = [".##.##.", "#######", "#######", ".#####.", "..###..", "...#..."];
        let mut c = Canvas::new(80, 80);
        let look = effect_look(&effect(EffectKind::Heart), Point::new(20.0, 32.0), 10.2, 5.0).unwrap();
        draw_effect(&mut c, &look, SCALE);
        for (row, line) in rows.iter().enumerate() {
            for (col, ch) in line.chars().enumerate() {
                // Mitte der Zelle: Herz-Mitte (20 | 20) plus (Spalte − 3,5) und (Zeile − 3) Zellen, plus halbe Zelle.
                let p = Point::new(20.0 + (col as f64 - 3.0) * 3.0, 20.0 + (row as f64 - 2.5) * 3.0);
                let px = at(&c, p);
                if ch == '#' {
                    assert!(near(px, [247, 102, 120], 2) && px[3] == 255, "Zeile {row}, Spalte {col}: {px:?}");
                } else {
                    assert_eq!(px[3], 0, "Zeile {row}, Spalte {col} frei");
                }
            }
        }
    }

    #[test]
    fn labels_fade_with_alpha() {
        // Deckkraft der Füllung: der häufigste Wert unter den gemalten Pixeln (der Umriss ist schmaler).
        let fill_alpha = |now: f64| {
            let mut c = Canvas::new(120, 120);
            let look = effect_look(&effect(EffectKind::Zee), Point::new(30.0, 50.0), now, 5.0).unwrap();
            draw_effect(&mut c, &look, SCALE);
            let mut counts = [0u32; 256];
            c.pixels.chunks(4).filter(|p| p[3] > 0).for_each(|p| counts[usize::from(p[3])] += 1);
            (0..=255u8).max_by_key(|&a| counts[usize::from(a)]).unwrap_or(0)
        };
        let (early, late) = (fill_alpha(10.2), fill_alpha(10.8));
        assert_eq!(early, 255);
        assert!(late.abs_diff(128) <= 3, "bei t = 0,8 halb so deckend: {late}");
    }

    #[test]
    fn overlay_is_empty_without_anything() {
        let c = overlay(None, &[], HEAD, 0.0, 5.0, true, SCALE);
        assert_eq!((c.width, c.height), (440, 200));
        assert!(c.pixels.iter().all(|&v| v == 0));
    }

    #[test]
    fn draws_at_fractional_scale() {
        let b = bubble("Führt Befehl aus…", true);
        let effects = [effect(EffectKind::Heart), effect(EffectKind::Zee), effect(EffectKind::Bang)];
        let c = overlay(Some(&b), &effects, HEAD, 10.3, 5.0, true, 1.25);
        assert_eq!((c.width, c.height), (275, 125));
        assert!(c.pixels.chunks(4).filter(|p| p[3] > 0).count() > 1000);
    }
}
