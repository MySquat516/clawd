//! Malt Clawd in ein Pixelbild: RGBA mit vormultiplizierter Deckkraft, Zeilen von oben nach unten.
//! So erwarten es die Fenster unter macOS und Windows; für PNG-Dateien wird umgerechnet.

use crate::core::art::{self, Pose, Rgba, Shape};
use crate::core::geometry::Rect;
use tiny_skia as sk;

pub mod glyphs;
pub mod icon;
pub mod overlay;
pub mod popup;
pub mod sheet;
pub mod text;

#[derive(Clone, Debug, PartialEq)]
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

    /// Macht alle Pixel durchsichtig, deren Mittelpunkt im Rechteck liegt (ausstanzen).
    pub fn clear_rect(&mut self, x: f64, y: f64, w: f64, h: f64) {
        for py in Self::span(y, y + h, self.height) {
            for px in Self::span(x, x + w, self.width) {
                let i = ((py * self.width + px) * 4) as usize;
                self.pixels[i..i + 4].fill(0);
            }
        }
    }

    /// Füllt alle Pixel, deren Mittelpunkt im Rechteck liegt („source over“).
    pub fn fill_rect(&mut self, x: f64, y: f64, w: f64, h: f64, color: Rgba) {
        for py in Self::span(y, y + h, self.height) {
            for px in Self::span(x, x + w, self.width) {
                self.blend(px, py, color);
            }
        }
    }

    /// Füllt die Ellipse um (cx, cy) mit Kantenglättung („source over“), alles in Pixeln.
    pub fn fill_ellipse(&mut self, cx: f64, cy: f64, w: f64, h: f64, color: Rgba) {
        let oval = sk::Rect::from_xywh((cx - w / 2.0) as f32, (cy - h / 2.0) as f32, w as f32, h as f32);
        if let Some(path) = oval.and_then(sk::PathBuilder::from_oval) {
            self.fill_path(&path, color, 1.0);
        }
    }

    /// Die Pixel als tiny-skia-Bild (gleiche Anordnung: RGBA, vormultipliziert, Zeilen von oben).
    fn pixmap(&mut self) -> Option<sk::PixmapMut<'_>> {
        sk::PixmapMut::from_bytes(&mut self.pixels, self.width, self.height)
    }

    fn paint(color: Rgba) -> sk::Paint<'static> {
        let mut paint = sk::Paint { anti_alias: true, ..sk::Paint::default() };
        paint.set_color_rgba8(color.r, color.g, color.b, color.a);
        paint
    }

    /// Füllt eine Form mit Kantenglättung; die Form ist in Punkten, `scale` sind Pixel pro Punkt.
    pub fn fill_path(&mut self, path: &sk::Path, color: Rgba, scale: f64) {
        let transform = sk::Transform::from_scale(scale as f32, scale as f32);
        if let Some(mut pixmap) = self.pixmap() {
            pixmap.fill_path(path, &Self::paint(color), sk::FillRule::Winding, transform, None);
        }
    }

    /// Füllt eine Form in Pixeln mit einem Verlauf von ihrer Oberkante bis zu ihrer Unterkante.
    pub fn fill_path_down(&mut self, path: &sk::Path, top: Rgba, bottom: Rgba) {
        let stop = |at, c: Rgba| sk::GradientStop::new(at, sk::Color::from_rgba8(c.r, c.g, c.b, c.a));
        let [from, to] = [path.bounds().top(), path.bounds().bottom()].map(|y| sk::Point::from_xy(0.0, y));
        let stops = vec![stop(0.0, top), stop(1.0, bottom)];
        let shader = sk::LinearGradient::new(from, to, stops, sk::SpreadMode::Pad, sk::Transform::identity());
        if let (Some(shader), Some(mut pixmap)) = (shader, self.pixmap()) {
            let paint = sk::Paint { shader, anti_alias: true, ..sk::Paint::default() };
            pixmap.fill_path(path, &paint, sk::FillRule::Winding, sk::Transform::identity(), None);
        }
    }

    /// Zieht eine Linie der Breite `width` (in Punkten) um die Form, mit spitzen Ecken und glatten Enden
    /// wie Core Graphics.
    pub fn stroke_path(&mut self, path: &sk::Path, color: Rgba, width: f64, scale: f64) {
        let transform = sk::Transform::from_scale(scale as f32, scale as f32);
        let stroke = sk::Stroke {
            width: width as f32,
            miter_limit: 10.0,
            line_cap: sk::LineCap::Butt,
            line_join: sk::LineJoin::Miter,
            ..sk::Stroke::default()
        };
        if let Some(mut pixmap) = self.pixmap() {
            pixmap.stroke_path(path, &Self::paint(color), &stroke, transform, None);
        }
    }

    /// Ein weicher Schatten der Form wie `NSShadow`: um `dy` Punkte nach unten verschoben und
    /// weichgezeichnet (σ = blur / 2), in `color`. Wird vor der Form selbst gemalt.
    pub fn soft_shadow(&mut self, path: &sk::Path, color: Rgba, blur: f64, dy: f64, scale: f64) {
        let radii = box_radii(blur / 2.0 * scale);
        let pad = radii.iter().sum::<usize>() as f64 + 1.0;
        // Nur das Umfeld der Form bekommt eine Maske, höchstens die Leinwand samt Rand.
        let b = path.bounds();
        let (left, right) = (f64::from(b.left()) * scale - pad, f64::from(b.right()) * scale + pad);
        let (top, bottom) = ((f64::from(b.top()) + dy) * scale - pad, (f64::from(b.bottom()) + dy) * scale + pad);
        let x0 = left.floor().max(-pad) as i64;
        let y0 = top.floor().max(-pad) as i64;
        let x1 = right.ceil().min(f64::from(self.width) + pad) as i64;
        let y1 = bottom.ceil().min(f64::from(self.height) + pad) as i64;
        let (w, h) = ((x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize);
        let Some(mut mask) = sk::Mask::new(w as u32, h as u32) else { return };
        let s = scale as f32;
        let transform = sk::Transform::from_row(s, 0.0, 0.0, s, -x0 as f32, (dy * scale) as f32 - y0 as f32);
        mask.fill_path(path, sk::FillRule::Winding, true, transform);

        let mut soft: Vec<f32> = mask.data().iter().map(|&m| f32::from(m)).collect();
        let mut line = Vec::new();
        for r in radii {
            for y in 0..h {
                box_blur(&mut soft, y * w, 1, w, r, &mut line);
            }
            for x in 0..w {
                box_blur(&mut soft, x, w, h, r, &mut line);
            }
        }
        for y in y0.max(0)..y1.min(i64::from(self.height)) {
            for x in x0.max(0)..x1.min(i64::from(self.width)) {
                let m = soft[(y - y0) as usize * w + (x - x0) as usize];
                let a = (f64::from(m) / 255.0 * f64::from(color.a)).round().clamp(0.0, 255.0) as u8;
                if a > 0 {
                    self.blend(x as u32, y as u32, Rgba { a, ..color });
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

    /// Die Pixel mit gerader Deckkraft, wie PNG- und ICO-Dateien sie verlangen.
    pub fn straight(&self) -> Vec<u8> {
        let mut straight = self.pixels.clone();
        for px in straight.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            if a > 0 && a < 255 {
                for c in &mut px[..3] {
                    *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        straight
    }

    /// Das Bild als PNG-Datei im Speicher.
    pub fn png(&self) -> std::io::Result<Vec<u8>> {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer.write_image_data(&self.straight()).map_err(std::io::Error::other)?;
        writer.finish().map_err(std::io::Error::other)?;
        Ok(data)
    }

    /// Speichert das Bild als PNG.
    pub fn write_png(&self, path: &std::path::Path) -> std::io::Result<()> {
        std::fs::write(path, self.png()?)
    }
}

/// Radien von drei Kastenfiltern, die hintereinander fast wie ein Gauß-Filter mit `sigma` Pixeln wirken
/// („Boxes for Gauss“: Breiten wl und wl + 2, so gemischt, dass die Varianz σ² stimmt).
fn box_radii(sigma: f64) -> [usize; 3] {
    let var = 12.0 * sigma * sigma;
    let mut wl = ((var / 3.0 + 1.0).sqrt().floor() as i64).max(1);
    if wl % 2 == 0 {
        wl -= 1;
    }
    let m = ((var - 3.0 * (wl * wl) as f64 - 12.0 * wl as f64 - 9.0) / (-4.0 * wl as f64 - 4.0)).round() as i64;
    std::array::from_fn(|i| (if (i as i64) < m { wl - 1 } else { wl + 1 }) as usize / 2)
}

/// Mittelt jeden Wert mit seinen `r` Nachbarn auf jeder Seite (außerhalb zählt 0), mit laufender Summe.
/// Die Werte liegen ab `start` im Abstand `stride`; `line` ist Zwischenspeicher.
fn box_blur(values: &mut [f32], start: usize, stride: usize, len: usize, r: usize, line: &mut Vec<f32>) {
    if r == 0 || len == 0 {
        return;
    }
    line.clear();
    line.extend((0..len).map(|i| values[start + i * stride]));
    let norm = 1.0 / (2 * r + 1) as f32;
    let mut sum: f32 = line[..=r.min(len - 1)].iter().sum();
    for i in 0..len {
        values[start + i * stride] = sum * norm;
        if let Some(v) = line.get(i + r + 1) {
            sum += v;
        }
        if i >= r {
            sum -= line[i - r];
        }
    }
}

/// Ein Rechteck mit runden Ecken wie `NSBezierPath(roundedRect:xRadius:yRadius:)`, in Punkten.
/// `None`, wenn das Rechteck keine endlichen Zahlen hat.
pub fn rounded_rect(r: Rect, radius: f64) -> Option<sk::Path> {
    let k = 1.0 - 0.5523; // Abstand der Kubik-Stützpunkte von der Ecke, als Anteil am Radius
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (x0, y0, x1, y1) = (r.x, r.y, r.right(), r.bottom());
    let mut pb = sk::PathBuilder::new();
    let p = |x: f64, y: f64| (x as f32, y as f32);
    let start = p(x0 + rad, y0);
    pb.move_to(start.0, start.1);
    let corners = [
        ((x1 - rad, y0), (x1 - rad * k, y0), (x1, y0 + rad * k), (x1, y0 + rad)),
        ((x1, y1 - rad), (x1, y1 - rad * k), (x1 - rad * k, y1), (x1 - rad, y1)),
        ((x0 + rad, y1), (x0 + rad * k, y1), (x0, y1 - rad * k), (x0, y1 - rad)),
        ((x0, y0 + rad), (x0, y0 + rad * k), (x0 + rad * k, y0), (x0 + rad, y0)),
    ];
    for (line, c1, c2, end) in corners {
        let [l, a, b, e] = [line, c1, c2, end].map(|(x, y)| p(x, y));
        pb.line_to(l.0, l.1);
        pb.cubic_to(a.0, a.1, b.0, b.1, e.0, e.1);
    }
    pb.close();
    pb.finish()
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

    fn alpha(c: &Canvas, x: u32, y: u32) -> u8 {
        c.pixel(x, y)[3]
    }

    #[test]
    fn shadow_ellipse_has_soft_edges() {
        let mut c = Canvas::new(240, 156);
        c.draw_pose(&Pose::default(), 12, 0.0, 0.0);
        // Links von den Beinen liegt nur der Schatten (Ellipse um 120/144, 156 × 16,8 Pixel).
        let soft = (40..60).flat_map(|x| (130..156).map(move |y| (x, y))).any(|(x, y)| {
            let a = alpha(&c, x, y);
            a > 0 && a < SHADOW.a
        });
        assert!(soft, "der Schatten hat weiche Ränder wie in der Mac-App");
    }

    #[test]
    fn fill_path_matches_fill_rect_on_whole_pixels() {
        let color = Rgba::new(10, 200, 30, 255);
        let mut by_path = Canvas::new(12, 10);
        let rect = sk::Rect::from_xywh(1.0, 1.0, 3.0, 2.0).unwrap();
        by_path.fill_path(&sk::PathBuilder::from_rect(rect), color, 2.0);
        let mut by_rect = Canvas::new(12, 10);
        by_rect.fill_rect(2.0, 2.0, 6.0, 4.0, color);
        assert_eq!(by_path.pixels, by_rect.pixels);
    }

    #[test]
    fn soft_shadow_spreads_and_keeps_its_strength() {
        let color = Rgba::new(0, 0, 0, 71);
        let square = sk::PathBuilder::from_rect(sk::Rect::from_xywh(20.0, 20.0, 20.0, 20.0).unwrap());
        let mut c = Canvas::new(60, 60);
        c.soft_shadow(&square, color, 6.0, 0.0, 1.0);
        assert!(alpha(&c, 30, 30).abs_diff(71) <= 3, "Mitte fast voll: {}", alpha(&c, 30, 30));
        assert!(alpha(&c, 14, 30) > 0, "6 Punkte daneben noch etwas Schatten");
        assert_eq!(alpha(&c, 1, 30), 0, "weit weg nichts");
        let sum: u32 = c.pixels.chunks(4).map(|p| u32::from(p[3])).sum();
        let expected = 400.0 * 71.0;
        assert!((f64::from(sum) - expected).abs() < expected * 0.03, "Summe {sum} statt etwa {expected}");

        let mut moved = Canvas::new(60, 60);
        moved.soft_shadow(&square, color, 6.0, 4.0, 1.0);
        assert!(alpha(&moved, 30, 18) < alpha(&moved, 30, 42), "nach unten verschoben");
    }

    #[test]
    fn rounded_rect_cuts_corners() {
        let mut c = Canvas::new(40, 20);
        let path = rounded_rect(Rect::new(0.0, 0.0, 40.0, 20.0), 9.0).unwrap();
        c.fill_path(&path, Rgba::new(255, 255, 255, 255), 1.0);
        assert_eq!(alpha(&c, 0, 0), 0, "Ecke frei");
        assert_eq!(alpha(&c, 20, 0), 255, "Kante oben voll");
        assert_eq!(alpha(&c, 0, 10), 255, "Kante links voll");
        assert_eq!(alpha(&c, 20, 10), 255, "Mitte voll");
    }
}
