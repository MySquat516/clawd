//! Clawds Symbole: im Tray die Figur in Orange mit ausgestanzten Augen wie `Icons.statusBarImage` der
//! Mac-App, für Clawd.exe die Figur auf einer dunklen Kachel wie `Icons.appIcon`.

use crate::core::art::{self, INK, Pose, Rgba, Shape};
use crate::core::geometry::Rect;
use crate::render::{Canvas, rounded_rect};

/// Wo die Figur in der Stehpose auf der Leinwand der Pose liegt: Spalten 2–18, Zeilen 2–12.
const FIGURE_LEFT: u32 = 2;
const FIGURE_TOP: u32 = 2;
const FIGURE_W: u32 = 16;
const FIGURE_H: u32 = 10;

/// Die Größen in Clawd.exe: kleine für Listen und Taskleiste bei 100 bis 200 %, 256 für große Symbole.
const ICO_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
/// Ab dieser Größe passt die Figur mit zwei Pixeln pro Rastereinheit auf die Kachel.
const TILE_FROM: u32 = 48;
/// Der Verlauf der Kachel von oben nach unten, aus Clawd.swift auf 0–255 gerundet.
const TILE_TOP: Rgba = Rgba::new(54, 48, 43, 255);
const TILE_BOTTOM: Rgba = Rgba::new(23, 20, 19, 255);

/// Ein quadratisches Symbol mit `px` Pixeln Kantenlänge: Clawd stehend ohne Schatten, mit ganzen Pixeln
/// pro Rastereinheit (16 → 1, 32 → 2), mittig; die Augen sind durchsichtig.
pub fn tray(px: u32) -> Canvas {
    let unit = (px / FIGURE_W).max(1);
    let (left, top) = centered(px, unit);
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

/// Wo die Leinwand der Pose beginnt, damit die Figur mit `unit` Pixeln pro Rastereinheit mittig steht.
fn centered(px: u32, unit: u32) -> (f64, f64) {
    let start = |size: u32, before: u32| f64::from(px.saturating_sub(size * unit) / 2) - f64::from(before * unit);
    (start(FIGURE_W, FIGURE_LEFT), start(FIGURE_H, FIGURE_TOP))
}

/// Das Symbol von Clawd.exe: die Figur auf einer dunklen Kachel mit runden Ecken. Der Rand ist schmaler
/// als beim Mac, wie unter Windows üblich, und kleine Größen zeigen nur die Figur, damit man sie erkennt.
pub fn app(px: u32) -> Canvas {
    if px < TILE_FROM {
        return tray(px);
    }
    let mut canvas = Canvas::new(px, px);
    let inset = (f64::from(px) * 0.04).round();
    let side = f64::from(px) - 2.0 * inset;
    if let Some(tile) = rounded_rect(Rect::new(inset, inset, side, side), side * 0.225) {
        canvas.fill_path_down(&tile, TILE_TOP, TILE_BOTTOM);
    }
    let unit = (side * 0.66 / f64::from(FIGURE_W)).round().max(1.0) as u32;
    let (left, top) = centered(px, unit);
    canvas.draw_pose(&Pose { shadow: false, ..Pose::default() }, unit, left, top);
    canvas
}

/// Das Symbol von Clawd.exe in allen Größen als ICO-Datei: 256 als PNG, die anderen als 32-Bit-Bilder,
/// weil manche Stellen in Windows kleine PNG-Bilder nicht lesen.
pub fn ico() -> Vec<u8> {
    let images = ICO_SIZES.map(|px| {
        let canvas = app(px);
        if px == 256 { canvas.png().expect("PNG im Speicher") } else { dib(&canvas) }
    });
    let mut file = Vec::new();
    for word in [0, 1, ICO_SIZES.len() as u16] {
        file.extend(word.to_le_bytes());
    }
    let mut offset = 6 + 16 * ICO_SIZES.len();
    for (px, image) in ICO_SIZES.into_iter().zip(&images) {
        let side = (px % 256) as u8; // 0 steht für 256
        file.extend([side, side, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    file.extend(images.concat());
    file
}

/// Ein Bild für eine ICO-Datei: Kopf, BGRA mit gerader Deckkraft von unten nach oben, dann die alte
/// Ein-Bit-Maske (hier leer, denn die Deckkraft steht schon im Bild).
fn dib(canvas: &Canvas) -> Vec<u8> {
    let (w, h) = (canvas.width, canvas.height);
    let mut data = Vec::new();
    for field in [40, w, 2 * h, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
        data.extend(field.to_le_bytes());
    }
    for row in canvas.straight().chunks((w * 4) as usize).rev() {
        data.extend(row.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [b, g, r, a]));
    }
    data.resize(data.len() + (w.div_ceil(32) * 4 * h) as usize, 0);
    data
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

    #[test]
    fn app_icon_has_the_figure_on_a_dark_tile() {
        let big = app(256);
        assert_eq!((big.width, big.height), (256, 256));
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255)] {
            assert_eq!(big.pixel(x, y)[3], 0, "Ecke {x},{y} frei");
        }
        let [top, bottom] = [big.pixel(128, 30), big.pixel(128, 225)];
        assert!(top[3] == 255 && bottom[3] == 255 && top[0] < 60 && bottom[0] < top[0], "dunkel: {top:?} {bottom:?}");
        assert_eq!(big.pixel(128, 128), [ORANGE.r, ORANGE.g, ORANGE.b, 255], "die Figur in der Mitte");
        let orange: Vec<u32> = (0..256).filter(|&x| (0..256).any(|y| big.pixel(x, y)[0] > 200)).collect();
        assert_eq!(orange[0] + orange[orange.len() - 1], 255, "waagerecht mittig");
        assert_eq!(app(16), tray(16), "ganz klein bleibt nur die Figur");
    }

    /// Die Bilder einer ICO-Datei als RGBA von oben, vormultipliziert.
    fn images(ico: &[u8]) -> Vec<Canvas> {
        let u16_at = |i: usize| u32::from(u16::from_le_bytes([ico[i], ico[i + 1]]));
        let u32_at = |i: usize| u32::from_le_bytes(ico[i..i + 4].try_into().unwrap());
        assert_eq!((u16_at(0), u16_at(2)), (0, 1), "Kopf einer ICO-Datei");
        let count = u16_at(4) as usize;
        let mut next = 6 + 16 * count;
        let images = (0..count).map(|n| {
            let e = 6 + 16 * n;
            let size = if ico[e] == 0 { 256 } else { u32::from(ico[e]) };
            assert_eq!(ico[e], ico[e + 1], "quadratisch");
            assert_eq!((u16_at(e + 4), u16_at(e + 6)), (1, 32), "eine Ebene, 32 Bit");
            let (len, at) = (u32_at(e + 8) as usize, u32_at(e + 12) as usize);
            assert_eq!(at, next, "die Bilder folgen lückenlos aufeinander");
            next += len;
            let data = &ico[at..at + len];
            let mut canvas = Canvas::new(size, size);
            if data.starts_with(b"\x89PNG") {
                let mut reader = png::Decoder::new(std::io::Cursor::new(data)).read_info().unwrap();
                assert_eq!((reader.info().width, reader.info().height), (size, size));
                reader.next_frame(&mut canvas.pixels).unwrap();
            } else {
                assert_eq!((u32_at(at), u32_at(at + 4), u32_at(at + 8)), (40, size, 2 * size), "Bild und Maske");
                let (row, mask_row) = ((size * 4) as usize, (size.div_ceil(32) * 4) as usize);
                assert_eq!(len, 40 + (row + mask_row) * size as usize);
                for y in 0..size as usize {
                    let from = 40 + (size as usize - 1 - y) * row;
                    for (to, bgra) in canvas.pixels[y * row..].chunks_mut(4).zip(data[from..from + row].chunks(4)) {
                        to.copy_from_slice(&[bgra[2], bgra[1], bgra[0], bgra[3]]);
                    }
                }
            }
            for px in canvas.pixels.chunks_mut(4) {
                for i in 0..3 {
                    px[i] = ((u32::from(px[i]) * u32::from(px[3]) + 127) / 255) as u8;
                }
            }
            canvas
        });
        let images = images.collect();
        assert_eq!(next, ico.len(), "nichts dahinter");
        images
    }

    /// Größter Unterschied je Kanal; die Kantenglättung darf je nach Prozessor leicht abweichen.
    fn assert_alike(a: &Canvas, b: &Canvas) {
        assert_eq!((a.width, a.height), (b.width, b.height));
        let off = a.pixels.iter().zip(&b.pixels).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        assert!(off <= 2, "{} Pixel: Abweichung {off}", a.width);
    }

    #[test]
    fn ico_lists_every_size() {
        let images = images(&ico());
        assert_eq!(images.iter().map(|c| c.width).collect::<Vec<_>>(), [16, 20, 24, 32, 40, 48, 64, 256]);
        for image in &images {
            assert_alike(image, &app(image.width));
        }
    }

    #[test]
    fn committed_ico_is_current() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/clawd.ico");
        let file = std::fs::read(&path).expect("neu erzeugen mit: cargo run -- --render-ico assets/clawd.ico");
        let (file, now) = (images(&file), images(&ico()));
        assert_eq!(file.len(), now.len());
        for (file, now) in file.iter().zip(&now) {
            assert_alike(file, now);
        }
    }
}
