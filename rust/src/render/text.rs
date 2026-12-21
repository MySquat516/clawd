//! Worte in einer eingebetteten Schrift: JetBrains Mono Bold (OFL 1.1), auf Latein verkleinert
//! (siehe `assets/fonts/README.md`). So sehen die Blasen auf jedem System gleich aus.

use super::Canvas;
use crate::core::art::Rgba;
use crate::core::geometry::Point;
use std::sync::OnceLock;
use tiny_skia as sk;
use ttf_parser::{Face, OutlineBuilder};

static FONT: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Bold.ttf");

/// Eigene Zeichenbreite der Schrift je Schriftgröße (600 von 1000 Einheiten).
pub const EM_ADVANCE: f64 = 0.6;

fn face() -> &'static Face<'static> {
    static FACE: OnceLock<Face<'static>> = OnceLock::new();
    FACE.get_or_init(|| Face::parse(FONT, 0).expect("die eingebettete Schrift ist lesbar"))
}

/// Ob die eingebettete Schrift ein Bild für das Zeichen hat.
pub fn has_glyph(c: char) -> bool {
    face().glyph_index(c).is_some()
}

/// Malt `text` in der Größe `size` (Punkte) auf die Grundlinie, die bei `baseline` beginnt. Jedes Zeichen
/// steht mittig in einer Zelle der Breite `cell`; Zeichen ohne Bild bleiben leer.
pub fn draw(canvas: &mut Canvas, text: &str, baseline: Point, size: f64, cell: f64, color: Rgba, scale: f64) {
    let face = face();
    let k = size / f64::from(face.units_per_em());
    let mut path = sk::PathBuilder::new();
    for (i, c) in text.chars().enumerate() {
        let Some(id) = face.glyph_index(c) else { continue };
        let advance = f64::from(face.glyph_hor_advance(id).unwrap_or(0)) * k;
        let x = baseline.x + i as f64 * cell + (cell - advance) / 2.0;
        face.outline_glyph(id, &mut Outline { path: &mut path, x, y: baseline.y, k });
    }
    if let Some(path) = path.finish() {
        canvas.fill_path(&path, color, scale);
    }
}

/// Überträgt die Umrisse einer Glyphe (Schrifteinheiten, y nach oben) in Punkte (y nach unten).
struct Outline<'a> {
    path: &'a mut sk::PathBuilder,
    x: f64,
    y: f64,
    k: f64,
}

impl Outline<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        ((self.x + f64::from(x) * self.k) as f32, (self.y - f64::from(y) * self.k) as f32)
    }
}

impl OutlineBuilder for Outline<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.at(x1, y1), self.at(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::bubble::ADVANCE;
    use crate::core::claude::verb_for_tool;
    use crate::core::{art, words};
    use crate::render::sheet;

    const WHITE: Rgba = Rgba::new(255, 255, 255, 255);

    #[test]
    fn every_character_has_a_glyph() {
        let tools = ["Read", "Edit", "Bash", "Grep", "WebFetch", "TodoWrite"].into_iter().filter_map(verb_for_tool);
        let lists = [
            words::GREETINGS,
            words::DONE,
            words::CALLS,
            words::CLICKED,
            words::WOKEN,
            words::LIFTED,
            words::THROWN,
            words::LANDED,
        ];
        let texts: Vec<String> = (words::VERBS.iter().map(|v| format!("{v}…")))
            .chain(tools.map(String::from))
            .chain(lists.into_iter().flatten().map(|t| t.to_string()))
            .chain(art::named_poses().into_iter().map(|(name, _)| name.to_string()))
            .chain(sheet::scenes().into_iter().map(|scene| scene.label.to_string()))
            .collect();
        let missing: Vec<String> = texts
            .iter()
            .flat_map(|t| t.chars().filter(|&c| c != ' ' && !has_glyph(c)).map(move |c| format!("„{c}“ in „{t}“")))
            .collect();
        assert!(missing.is_empty(), "die Schrift hat kein Bild für: {missing:?}");
    }

    fn ink_rows(c: &Canvas) -> Vec<u32> {
        (0..c.height).filter(|&y| (0..c.width).any(|x| c.pixel(x, y)[3] > 0)).collect()
    }

    #[test]
    fn words_sit_on_the_baseline() {
        let mut c = Canvas::new(120, 60);
        draw(&mut c, "Moin!", Point::new(4.0, 20.0), 12.0, ADVANCE, WHITE, 2.0);
        let rows = ink_rows(&c);
        let (top, bottom) = (rows.first().copied(), rows.last().copied());
        // Großbuchstaben 8,8 pt hoch, der i-Punkt etwas höher; das „o“ ragt kaum unter die Grundlinie (40 Pixel).
        assert!(top.is_some_and(|t| (20..=23).contains(&t)), "oberste Zeile mit Tinte: {top:?}");
        assert!(bottom.is_some_and(|b| (39..=40).contains(&b)), "unterste Zeile mit Tinte: {bottom:?}");
    }

    #[test]
    fn cells_space_the_letters() {
        let mut c = Canvas::new(60, 40);
        draw(&mut c, "ii", Point::new(2.0, 15.0), 12.0, ADVANCE, WHITE, 2.0);
        let split = ((2.0 + ADVANCE) * 2.0) as u32; // Grenze der beiden Zellen in Pixeln
        let center = |xs: std::ops::Range<u32>| {
            let (mut sum, mut weight) = (0.0, 0.0);
            for x in xs {
                for y in 0..c.height {
                    let a = f64::from(c.pixel(x, y)[3]);
                    sum += (f64::from(x) + 0.5) * a;
                    weight += a;
                }
            }
            sum / weight
        };
        let gap = center(split..c.width) - center(0..split);
        assert!((gap - ADVANCE * 2.0).abs() <= 1.0, "Abstand der beiden „i“: {gap} Pixel");
    }

    /// Im Bild der Mac-App (`assets/szenen.png`) bedeckt „Pondering…“ in SF Mono Medium rund 950 Pixel (Maßstab 2);
    /// macOS malt Schrift etwas fetter, darum braucht es hier einen fetteren Schnitt.
    #[test]
    fn words_are_as_heavy_as_on_the_mac() {
        let mut c = Canvas::new(170, 40);
        draw(&mut c, "Pondering…", Point::new(2.0, 14.0), 12.0, ADVANCE, WHITE, 2.0);
        let ink: f64 = c.pixels.chunks(4).map(|p| f64::from(p[3]) / 255.0).sum();
        assert!((860.0..=1050.0).contains(&ink), "Tinte: {ink:.0} Pixel, in der Mac-App rund 950");
    }

    #[test]
    fn font_license_is_in_the_repo() {
        let license =
            std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/fonts/OFL.txt")).unwrap_or_default();
        assert!(
            license.contains("JetBrains Mono") && license.contains("SIL Open Font License"),
            "der Lizenztext der Schrift liegt bei"
        );
    }
}
