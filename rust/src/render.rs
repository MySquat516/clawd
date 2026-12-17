//! Malt Clawd in ein Pixelbild: RGBA mit vormultiplizierter Deckkraft, Zeilen von oben nach unten.
//! So erwarten es die Fenster unter macOS und Windows; für PNG-Dateien wird umgerechnet.

use crate::core::art::{self, Pose, Rgba, Shape};
use std::path::Path;

pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// RGBA, vormultipliziert, Zeile für Zeile von oben.
    pub pixels: Vec<u8>,
}

/// x · a / 255, gerundet.
fn mul255(x: u32, a: u32) -> u32 {
    (x * a + 127) / 255
}

impl Canvas {
    /// Eine durchsichtige Leinwand.
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height, pixels: vec![0; (width * height * 4) as usize] }
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }

    /// Legt die Farbe über das Pixel („source over“).
    fn blend(&mut self, x: u32, y: u32, c: Rgba) {
        let i = ((y * self.width + x) * 4) as usize;
        let a = u32::from(c.a);
        let src = [mul255(c.r.into(), a), mul255(c.g.into(), a), mul255(c.b.into(), a), a];
        for (k, s) in src.into_iter().enumerate() {
            let dst = u32::from(self.pixels[i + k]);
            self.pixels[i + k] = (s + mul255(dst, 255 - a)).min(255) as u8;
        }
    }

    /// Spalten oder Zeilen, deren Pixelmitte in [from, to) liegt, auf die Leinwand beschnitten.
    fn span(from: f64, to: f64, limit: u32) -> std::ops::Range<u32> {
        let clamp = |v: f64| (v.ceil() as i64).clamp(0, i64::from(limit)) as u32;
        clamp(from - 0.5)..clamp(to - 0.5)
    }

    /// Füllt alle Pixel, deren Mittelpunkt im Rechteck liegt („source over“).
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Rgba) {
        for py in Self::span(y, y + h, self.height) {
            for px in Self::span(x, x + w, self.width) {
                self.blend(px, py, color);
            }
        }
    }

    /// Füllt alle Pixel, deren Mittelpunkt in der Ellipse um (cx, cy) liegt („source over“).
    pub fn fill_ellipse(&mut self, cx: f64, cy: f64, w: f64, h: f64, color: Rgba) {
        let (rx, ry) = (w / 2.0, h / 2.0);
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        for py in Self::span(cy - ry, cy + ry + 1.0, self.height) {
            let dy = (f64::from(py) + 0.5 - cy) / ry;
            for px in Self::span(cx - rx, cx + rx + 1.0, self.width) {
                let dx = (f64::from(px) + 0.5 - cx) / rx;
                if dx * dx + dy * dy <= 1.0 {
                    self.blend(px, py, color);
                }
            }
        }
    }

    /// Malt die Pose mit `unit_px` Pixeln pro Rastereinheit, die Leinwand der Pose links oben bei (left, top).
    pub fn draw_pose(&mut self, pose: &Pose, unit_px: u32, left: f64, top: f64) {
        let u = f64::from(unit_px);
        for shape in art::shapes(pose) {
            match shape {
                Shape::Cell { x, y, w, h, color } => self.fill_rect(
                    left + f64::from(x) * u,
                    top + f64::from(y) * u,
                    f64::from(w) * u,
                    f64::from(h) * u,
                    color,
                ),
                // Wie in der Mac-App ist der Schatten mindestens 2 Pixel hoch.
                Shape::Shadow { cx, cy, w, h } => {
                    self.fill_ellipse(left + cx * u, top + cy * u, w * u, (h * u).max(2.0), art::SHADOW)
                }
            }
        }
    }

    /// Speichert das Bild als PNG (mit gerader Deckkraft, wie PNG es verlangt).
    pub fn write_png(&self, path: &Path) -> std::io::Result<()> {
        let mut straight = self.pixels.clone();
        for px in straight.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer.write_image_data(&straight).map_err(std::io::Error::other)?;
        writer.finish().map_err(std::io::Error::other)
    }
}

/// Alle 16 Posen auf einem dunklen Bogen, fünf pro Reihe, wie in der Mac-App (ohne Beschriftung).
pub fn pose_sheet(unit_px: u32) -> Canvas {
    let poses = art::named_poses();
    let (pose_w, pose_h) = (art::CANVAS_W as u32 * unit_px, art::CANVAS_H as u32 * unit_px);
    let (cell_w, cell_h) = (pose_w + 24, pose_h + 34);
    let cols = 5;
    let rows = (poses.len() as u32).div_ceil(cols);
    let mut sheet = Canvas::new(cell_w * cols, cell_h * rows);
    let (w, h) = (f64::from(sheet.width), f64::from(sheet.height));
    sheet.fill_rect(0.0, 0.0, w, h, Rgba::new(38, 38, 41, 255)); // (0.15, 0.15, 0.16)
    for (i, (_, pose)) in (0u32..).zip(&poses) {
        let left = f64::from(i % cols * cell_w + 12);
        let top = f64::from(i / cols * cell_h + 10);
        sheet.fill_rect(left, top, f64::from(pose_w), f64::from(pose_h), Rgba::new(255, 255, 255, 13));
        sheet.draw_pose(pose, unit_px, left, top);
    }
    sheet
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art::SHADOW;

    #[test]
    fn canvas_starts_clear() {
        assert_eq!(Canvas::new(3, 2).pixel(2, 1), [0, 0, 0, 0]);
    }

    #[test]
    fn pose_pixels() {
        let mut c = Canvas::new(20, 13);
        c.draw_pose(&Pose::default(), 1, 0.0, 0.0);
        assert_eq!(c.pixel(9, 5), [215, 119, 87, 255]); // Körper
        assert_eq!(c.pixel(6, 4), [18, 15, 13, 255]); // linkes Auge (5 + Rand, 2 + 2)
        assert_eq!(c.pixel(0, 0), [0, 0, 0, 0]); // Ecke frei
    }

    #[test]
    fn source_over_premultiplies() {
        let mut c = Canvas::new(1, 1);
        c.fill_rect(0.0, 0.0, 1.0, 1.0, SHADOW);
        assert_eq!(c.pixel(0, 0), [0, 0, 0, 56]);
    }

    #[test]
    fn sheet_size() {
        let s = pose_sheet(2);
        assert_eq!((s.width, s.height), (5 * (40 + 24), 4 * (26 + 34)));
    }
}
