//! Das Tray-Symbol: Clawd in Orange, die Augen ausgestanzt, wie `Icons.statusBarImage` der Mac-App.

use crate::core::art::{self, INK, Pose, Shape};
use crate::render::Canvas;

/// Wo die Figur in der Stehpose auf der Leinwand der Pose liegt: Spalten 2–18, Zeilen 2–12.
const FIGURE_LEFT: u32 = 2;
const FIGURE_TOP: u32 = 2;
const FIGURE_W: u32 = 16;
const FIGURE_H: u32 = 10;

/// Ein quadratisches Symbol mit `px` Pixeln Kantenlänge: Clawd stehend ohne Schatten, mit ganzen Pixeln
/// pro Rastereinheit (16 → 1, 32 → 2), mittig; die Augen sind durchsichtig.
pub fn tray(px: u32) -> Canvas {
    let unit = (px / FIGURE_W).max(1);
    let left = (px.saturating_sub(FIGURE_W * unit) / 2) as f64 - f64::from(FIGURE_LEFT * unit);
    let top = (px.saturating_sub(FIGURE_H * unit) / 2) as f64 - f64::from(FIGURE_TOP * unit);
    let pose = Pose { shadow: false, ..Pose::default() };
    let mut canvas = Canvas::new(px, px);
    canvas.draw_pose(&pose, unit, left, top);
    let u = f64::from(unit);
    for shape in art::shapes(&pose) {
        if let Shape::Cell { x, y, w, h, color: INK } = shape {
            let (x, y, w, h) = (f64::from(x), f64::from(y), f64::from(w), f64::from(h));
            canvas.clear_rect(left + x * u, top + y * u, w * u, h * u);
        }
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art::ORANGE;
    use crate::render::Canvas;

    fn opaque_column(c: &Canvas, x: u32) -> bool {
        (0..c.height).any(|y| c.pixel(x, y)[3] == 255)
    }

    fn row_used(c: &Canvas, y: u32) -> bool {
        (0..c.width).any(|x| c.pixel(x, y)[3] > 0)
    }

    #[test]
    fn tray_icon_sizes() {
        let small = tray(16);
        assert_eq!((small.width, small.height), (16, 16));
        assert!(opaque_column(&small, 0) && opaque_column(&small, 15), "die Figur füllt alle 16 Spalten");
        assert!(!row_used(&small, 2) && row_used(&small, 3) && row_used(&small, 12) && !row_used(&small, 13));
        for (x, y) in [(0, 0), (15, 0), (0, 15), (15, 15)] {
            assert_eq!(small.pixel(x, y)[3], 0, "Ecke {x},{y}");
        }
        for (x, y) in [(4, 5), (4, 6), (11, 5), (11, 6)] {
            assert_eq!(small.pixel(x, y), [0, 0, 0, 0], "Auge {x},{y} ausgestanzt");
        }
        assert_eq!(small.pixel(5, 5), [ORANGE.r, ORANGE.g, ORANGE.b, 255]);

        let large = tray(32);
        assert_eq!((large.width, large.height), (32, 32));
        assert!(opaque_column(&large, 0) && opaque_column(&large, 31));
        assert!(!row_used(&large, 5) && row_used(&large, 6) && row_used(&large, 25) && !row_used(&large, 26));
        for (x, y) in [(8, 10), (9, 13), (22, 10), (23, 13)] {
            assert_eq!(large.pixel(x, y)[3], 0, "Auge {x},{y} mit Einheit 2");
        }
        assert_eq!(large.pixel(10, 10)[3], 255);
    }
}
