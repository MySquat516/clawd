//! Clawds Symbole: im Tray und in der Menüleiste die Figur in Orange mit ausgestanzten Augen wie
//! `Icons.statusBarImage` der Swift-App, für das Programm die Figur auf einer dunklen Kachel wie
//! `Icons.appIcon`.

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
    punched(px, px, unit, left, top)
}

/// Das Bild in der Menüleiste des Macs: 18 × 12 Einheiten, mit einer Einheit Rand um die Figur.
pub fn menu_bar(unit: u32) -> Canvas {
    punched(18 * unit, 12 * unit, unit, -f64::from(unit), -f64::from(unit))
}

/// Clawd stehend ohne Schatten, die Augen ausgestanzt; die Leinwand der Pose beginnt bei (left, top).
fn punched(width: u32, height: u32, unit: u32, left: f64, top: f64) -> Canvas {
    let pose = Pose { shadow: false, ..Pose::default() };
    let mut canvas = Canvas::new(width, height);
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

/// So groß wird das Symbol des Macs gemalt; daraus entstehen durch Mitteln die kleinen Größen.
const MAC_FULL: u32 = 1024;
/// Die Bilder einer ICNS-Datei mit ihrer Kennung: 16, 32, 128, 256 und 512 Punkte, je einfach und doppelt.
const ICNS_SIZES: [(&[u8; 4], u32); 10] = [
    (b"icp4", 16),
    (b"ic11", 32),
    (b"icp5", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic13", 256),
    (b"ic08", 256),
    (b"ic14", 512),
    (b"ic09", 512),
    (b"ic10", 1024),
];

/// Das Symbol von Clawd.app mit den Maßen der Swift-App: rundum ein Rand von knapp einem Zehntel, wie bei
/// allen Mac-Symbolen, und die Figur mit ganzen Pixeln pro Rastereinheit. Wo die nicht passen, wird das
/// große Symbol verkleinert.
pub fn mac_app(px: u32) -> Canvas {
    let inset = f64::from(px) * 100.0 / 1024.0;
    let side = f64::from(px) - 2.0 * inset;
    let unit = (side * 0.62 / 18.0).floor() as u32;
    if unit < 4 {
        return shrunk(&mac_app(MAC_FULL), MAC_FULL / px);
    }
    let mut canvas = Canvas::new(px, px);
    if let Some(tile) = rounded_rect(Rect::new(inset, inset, side, side), side * 0.225) {
        canvas.fill_path_down(&tile, TILE_TOP, TILE_BOTTOM);
    }
    let (left, top) = centered(px, unit);
    canvas.draw_pose(&Pose { shadow: false, ..Pose::default() }, unit, left, top);
    canvas
}

/// Verkleinert: Jedes Pixel ist der Mittelwert von `by` × `by` Pixeln.
fn shrunk(large: &Canvas, by: u32) -> Canvas {
    let mut small = Canvas::new(large.width / by, large.height / by);
    let width = small.width;
    for (i, px) in small.pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i as u32 % width * by, i as u32 / width * by);
        let mut sum = [0u32; 4];
        for (dx, dy) in (0..by).flat_map(|dy| (0..by).map(move |dx| (dx, dy))) {
            for (s, c) in sum.iter_mut().zip(large.pixel(x + dx, y + dy)) {
                *s += u32::from(c);
            }
        }
        *px = sum.map(|s| ((s + by * by / 2) / (by * by)) as u8);
    }
    small
}

/// Das Symbol von Clawd.app in allen Größen als ICNS-Datei; jedes Bild ist ein PNG.
pub fn icns() -> Vec<u8> {
    let mut file = b"icns\0\0\0\0".to_vec();
    for (kind, px) in ICNS_SIZES {
        let png = mac_app(px).png().expect("PNG im Speicher");
        file.extend(kind);
        file.extend((png.len() as u32 + 8).to_be_bytes());
        file.extend(png);
    }
    let len = file.len() as u32;
    file[4..8].copy_from_slice(&len.to_be_bytes());
    file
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

    fn is_orange([r, g, b, a]: [u8; 4]) -> bool {
        a == 255 && r > 180 && (80..160).contains(&g) && b < 130
    }

    #[test]
    fn menu_bar_icon_like_the_mac_app() {
        let icon = menu_bar(2);
        assert_eq!((icon.width, icon.height), (36, 24), "18 × 12 Punkte in doppelter Auflösung");
        let used: Vec<u32> = (0..36).filter(|&x| opaque_column(&icon, x)).collect();
        assert_eq!((used[0], used[used.len() - 1]), (2, 33), "ein Punkt Rand links und rechts");
        assert!(!row_used(&icon, 1) && row_used(&icon, 2) && row_used(&icon, 21) && !row_used(&icon, 22));
        assert_eq!(icon.pixel(10, 6)[3], 0, "Auge ausgestanzt");
        assert!(is_orange(icon.pixel(18, 8)));
    }

    #[test]
    fn mac_icon_matches_the_swift_geometry() {
        let big = mac_app(1024);
        assert_eq!((big.width, big.height), (1024, 1024));
        for (x, y) in [(99, 512), (924, 512), (512, 99), (512, 924), (101, 101)] {
            assert_eq!(big.pixel(x, y)[3], 0, "außerhalb der Kachel bei {x},{y}");
        }
        for (x, y) in [(101, 512), (922, 512), (512, 101), (512, 922)] {
            assert_eq!(big.pixel(x, y)[3], 255, "Kachel bei {x},{y}");
        }
        let [top, bottom] = [big.pixel(512, 101), big.pixel(512, 922)];
        assert!(top[0].abs_diff(54) <= 1 && bottom[0].abs_diff(23) <= 1, "Verlauf: {top:?} {bottom:?}");
        // Die Figur: 16 × 10 Einheiten zu 28 Pixeln, genau in der Mitte.
        let orange = |x, y| is_orange(big.pixel(x, y));
        let columns: Vec<u32> = (0..1024).filter(|&x| (0..1024).step_by(4).any(|y| orange(x, y))).collect();
        assert_eq!((columns[0], columns[columns.len() - 1]), (288, 735));
        let rows: Vec<u32> = (0..1024).filter(|&y| (0..1024).step_by(4).any(|x| orange(x, y))).collect();
        assert_eq!((rows[0], rows[rows.len() - 1]), (372, 651));
    }

    #[test]
    fn small_mac_icons_keep_the_tile() {
        let small = mac_app(32);
        assert_eq!((small.width, small.height), (32, 32));
        assert_eq!(small.pixel(1, 16)[3], 0, "Rand");
        assert_eq!(small.pixel(5, 16)[3], 255, "Kachel");
        assert!(is_orange(small.pixel(16, 14)), "{:?}", small.pixel(16, 14));
        assert_eq!(mac_app(16).pixel(0, 0)[3], 0);
    }

    #[test]
    fn icns_lists_every_size() {
        let file = icns();
        let be32 = |i: usize| u32::from_be_bytes(file[i..i + 4].try_into().unwrap()) as usize;
        assert_eq!((&file[..4], be32(4)), (&b"icns"[..], file.len()));
        let (mut at, mut found) = (8, Vec::new());
        while at < file.len() {
            let len = be32(at + 4);
            let png = png::Decoder::new(std::io::Cursor::new(&file[at + 8..at + len])).read_info().unwrap();
            assert_eq!(png.info().width, png.info().height);
            found.push((String::from_utf8(file[at..at + 4].to_vec()).unwrap(), png.info().width));
            at += len;
        }
        // Wie `iconutil` sie nennt: 16, 32, 128, 256 und 512 Punkte, je einfach und doppelt.
        let expected = [
            ("icp4", 16), ("ic11", 32), ("icp5", 32), ("ic12", 64), ("ic07", 128), ("ic13", 256), ("ic08", 256),
            ("ic14", 512), ("ic09", 512), ("ic10", 1024),
        ];
        assert_eq!(found, expected.map(|(kind, px)| (kind.to_string(), px)));
    }
}
