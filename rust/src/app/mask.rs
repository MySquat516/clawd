//! Wo ein Bild fest ist: die Rechtecke, in denen unter Linux die Figur Klicks fängt (und die Umrisse der
//! Fenster, wenn der Desktop keine durchsichtigen Fenster kann).

use super::PixelRect;
use crate::render::Canvas;

/// Ab dieser Deckkraft zählt ein Pixel; der Schatten unter Clawd liegt darunter.
const SOLID: u8 = 128;

/// Alle festen Pixel als Rechtecke ohne Überschneidung. Gleiche Stücke in Zeilen untereinander werden eins.
pub fn solid_rects(canvas: &Canvas) -> Vec<PixelRect> {
    let mut done: Vec<PixelRect> = Vec::new();
    let mut open: Vec<PixelRect> = Vec::new(); // reichen bis zur vorigen Zeile
    for y in 0..canvas.height {
        let mut next = Vec::new();
        for (x, w) in runs(canvas, y) {
            match open.iter().position(|r| r.x == x && r.w == w) {
                Some(i) => {
                    let above = open.swap_remove(i);
                    next.push(PixelRect { h: above.h + 1, ..above });
                }
                None => next.push(PixelRect { x, y: y as i32, w, h: 1 }),
            }
        }
        done.append(&mut open);
        open = next;
    }
    done.append(&mut open);
    done.sort_by_key(|r| (r.y, r.x));
    done
}

/// Anfang und Länge der festen Stücke in Zeile `y`.
fn runs(canvas: &Canvas, y: u32) -> Vec<(i32, u32)> {
    let mut runs: Vec<(i32, u32)> = Vec::new();
    for x in (0..canvas.width).filter(|&x| canvas.pixel(x, y)[3] >= SOLID) {
        match runs.last_mut() {
            Some((start, len)) if *start + *len as i32 == x as i32 => *len += 1,
            _ => runs.push((x as i32, 1)),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::art::{CANVAS_H, CANVAS_W, Pose, Rgba};

    const BLACK: Rgba = Rgba::new(0, 0, 0, 255);

    fn rect(x: i32, y: i32, w: u32, h: u32) -> PixelRect {
        PixelRect { x, y, w, h }
    }

    #[test]
    fn equal_rows_become_one_rect() {
        let mut c = Canvas::new(10, 10);
        assert!(solid_rects(&c).is_empty(), "ganz durchsichtig");
        c.fill_rect(2.0, 1.0, 6.0, 4.0, BLACK);
        c.fill_rect(2.0, 5.0, 2.0, 3.0, BLACK); // linkes Bein
        c.fill_rect(6.0, 5.0, 2.0, 3.0, BLACK); // rechtes Bein
        assert_eq!(solid_rects(&c), [rect(2, 1, 6, 4), rect(2, 5, 2, 3), rect(6, 5, 2, 3)]);
    }

    #[test]
    fn a_shadow_is_not_solid() {
        let mut c = Canvas::new(4, 4);
        c.fill_rect(0.0, 0.0, 4.0, 4.0, Rgba::new(0, 0, 0, 90));
        assert!(solid_rects(&c).is_empty());
    }

    #[test]
    fn the_figure_is_covered_exactly() {
        let unit = 5;
        let mut c = Canvas::new(CANVAS_W as u32 * unit, CANVAS_H as u32 * unit);
        c.draw_pose(&Pose::default(), unit, 0.0, 0.0);
        let rects = solid_rects(&c);
        assert!((3..=40).contains(&rects.len()), "{} Rechtecke", rects.len());
        for y in 0..c.height {
            for x in 0..c.width {
                let (px, py) = (x as i32, y as i32);
                let inside = |r: &&PixelRect| {
                    (r.x..r.x + r.w as i32).contains(&px) && (r.y..r.y + r.h as i32).contains(&py)
                };
                let times = rects.iter().filter(inside).count();
                assert_eq!(times, usize::from(c.pixel(x, y)[3] >= SOLID), "Pixel {x},{y}");
            }
        }
    }
}
