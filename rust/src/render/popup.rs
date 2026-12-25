//! Das Bild des Rechtsklick-Menüs, in den Farben der Sprechblasen.

use super::overlay::bubble_colors;
use super::{Canvas, rounded_rect, text};
use crate::app::popup::{CELL, INDENT, LEFT, Popup, TEXT_SIZE};
use crate::core::art::Rgba;
use crate::core::geometry::{Point, Rect};
use tiny_skia as sk;

/// Clawds Orange, etwas dunkler, damit weiße Schrift darauf gut lesbar ist.
const ACTIVE: Rgba = Rgba::new(190, 92, 61, 255);
const WHITE: Rgba = Rgba::new(255, 255, 255, 255);
const CORNER: f64 = 8.0;

pub fn draw(popup: &Popup, dark: bool, scale: f64) -> Canvas {
    let size = popup.rect();
    let mut canvas = Canvas::new((size.w * scale).round() as u32, (size.h * scale).round() as u32);
    let (fill, edge, ink) = bubble_colors(dark);
    if let Some(path) = rounded_rect(Rect::new(0.5, 0.5, size.w - 1.0, size.h - 1.0), CORNER) {
        canvas.fill_path(&path, Rgba { a: 255, ..fill }, scale);
        canvas.stroke_path(&path, edge, 1.0, scale);
    }
    let faint = Rgba { a: 120, ..ink };
    for (i, row) in popup.rows().iter().enumerate() {
        let middle = row.y + row.h / 2.0;
        if row.is_separator() {
            let (from, to) = ((LEFT * scale).round(), ((size.w - 10.0) * scale).round());
            canvas.fill_rect(from, (middle * scale).round(), to - from, scale.round().max(1.0), edge);
            continue;
        }
        let active = popup.active() == Some(i);
        if active && let Some(path) = rounded_rect(Rect::new(4.0, row.y, size.w - 8.0, row.h), 5.0) {
            canvas.fill_path(&path, ACTIVE, scale);
        }
        let color = match (active, row.enabled && row.action.is_some()) {
            (true, _) => WHITE,
            (false, true) => ink,
            (false, false) => faint,
        };
        let x = LEFT + if row.indent { INDENT } else { 0.0 };
        if row.checked && let Some(path) = check(Point::new(x - 13.0, middle)) {
            canvas.stroke_path(&path, color, 1.8, scale);
        }
        // Die Großbuchstaben (0,73 der Schriftgröße hoch) stehen mittig in der Zeile.
        let baseline = Point::new(x, middle + TEXT_SIZE * 0.365);
        text::draw(&mut canvas, &row.title, baseline, TEXT_SIZE, CELL, color, scale);
    }
    canvas
}

/// Ein Haken um `c`; die Schrift hat keinen.
fn check(c: Point) -> Option<sk::Path> {
    let mut path = sk::PathBuilder::new();
    let at = |dx: f64, dy: f64| ((c.x + dx) as f32, (c.y + dy) as f32);
    let ((x1, y1), (x2, y2), (x3, y3)) = (at(-4.0, 0.0), at(-1.0, 3.2), at(4.5, -3.6));
    path.move_to(x1, y1);
    path.line_to(x2, y2);
    path.line_to(x3, y3);
    path.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::Settings;
    use crate::core::world::{MenuEntry, World};

    fn popup(pets: usize) -> Popup {
        let world = World::new(Settings { pet_count: pets, ..Settings::default() }, vec![], 1);
        Popup::new(&world.menu(None, true), Point::new(0.0, 0.0), Rect::new(0.0, 0.0, 2000.0, 2000.0))
    }

    #[test]
    fn the_size_follows_the_scale() {
        let p = popup(1);
        for scale in [1.0, 1.25, 2.0] {
            let c = draw(&p, true, scale);
            assert_eq!(c.width, (p.rect().w * scale).round() as u32);
            assert_eq!(c.height, (p.rect().h * scale).round() as u32);
        }
    }

    #[test]
    fn the_active_row_is_orange() {
        let mut p = popup(1);
        let row = p.rows().iter().position(|r| r.title == "Zu mir rufen").unwrap();
        let y = p.rows()[row].y + p.rows()[row].h / 2.0;
        let pixel = |c: &Canvas| c.pixel((p.rect().w - 8.0) as u32, y as u32);
        let before = pixel(&draw(&p, true, 1.0));
        p.hover(Point::new(40.0, y));
        let after = draw(&p, true, 1.0).pixel((p.rect().w - 8.0) as u32, y as u32);
        assert_ne!(before, after);
        assert_eq!(after, [ACTIVE.r, ACTIVE.g, ACTIVE.b, 255]);
    }

    #[test]
    fn every_title_has_glyphs() {
        fn titles(entries: &[MenuEntry], out: &mut Vec<String>) {
            for e in entries {
                match e {
                    MenuEntry::Item { title, .. } => out.push(title.clone()),
                    MenuEntry::Submenu { title, children } => {
                        out.push(title.clone());
                        titles(children, out);
                    }
                    MenuEntry::Separator => {}
                }
            }
        }
        let mut all = Vec::new();
        for pets in [1, 3] {
            let world = World::new(Settings { pet_count: pets, ..Settings::default() }, vec![], 1);
            titles(&world.menu(None, true), &mut all);
            titles(&world.menu(Some(0), true), &mut all);
        }
        let letters = all.iter().flat_map(|t| t.chars());
        let missing: Vec<char> = letters.filter(|&c| c != ' ' && !text::has_glyph(c)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
