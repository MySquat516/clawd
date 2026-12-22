//! Was ein Clawd zeigt: sein Körperfenster und das Fenster für Blase und Effekte, und wann sie neu
//! gemalt werden (Port von `Pet.render`, `updateMouseCatching` und `updateOverlay` aus Clawd.swift).

use super::{Look, OverlayFrame, PetFrame, PixelRect, Stats};
use crate::core::art::{CANVAS_H, CANVAS_W, GROUND_ROW, Pose};
use crate::core::bubble::{OVERLAY_H, OVERLAY_W, overlay_frame};
use crate::core::geometry::{Point, Rect, screen_near};
use crate::core::pet::Pet;
use crate::core::words::spinner_frame;
use crate::render::Canvas;
use crate::render::overlay::{draw_bubble, draw_star, overlay};

pub(crate) struct PetView {
    pub id: usize,
    /// Die zuletzt gemalte Pose mit ihren Pixeln pro Zelle.
    body: Option<(Pose, u32)>,
    overlay: Option<Cached>,
}

/// Die Blase ohne Kringel. Sie wird erst neu gemalt, wenn sich Text, Kringel oder Lage ändern; der Kringel
/// dreht sich in einer Kopie davon (die Mac-App hat dafür ein eigenes kleines Feld).
struct Cached {
    key: Key,
    base: Canvas,
    /// Wo die Blase im Overlay liegt, in Punkten.
    bubble: Rect,
    star: Option<&'static str>,
}

#[derive(PartialEq)]
struct Key {
    text: String,
    spinner: bool,
    anchor: Point,
}

impl PetView {
    pub fn new(id: usize) -> Self {
        Self { id, body: None, overlay: None }
    }

    /// Die Blase beim nächsten Bild neu malen, etwa nach dem Wechsel von hell zu dunkel.
    pub fn forget_overlay(&mut self) {
        self.overlay = None;
    }

    pub fn update(&mut self, pet: &Pet, now: f64, mouse: Point, look: &Look, stats: &mut Stats) -> PetFrame {
        let s = look.scale;
        let upx = unit_px(pet.unit(), s);
        let pose = pet.pose(now);
        // Die Leinwand hängt an seinen Füßen: Bei 125 % sind die Zellen ganze Pixel und etwas kleiner als
        // `unit` Punkte, so steht er trotzdem genau auf dem Boden.
        let (feet_x, feet_y) = ((pet.pos().x * s).round() as i32, (pet.pos().y * s).round() as i32);
        let cell = upx as i32;
        let body = PixelRect {
            x: feet_x - CANVAS_W / 2 * cell,
            y: feet_y - GROUND_ROW * cell,
            w: CANVAS_W as u32 * upx,
            h: CANVAS_H as u32 * upx,
        };
        let body_image = (self.body != Some((pose, upx))).then(|| {
            self.body = Some((pose, upx));
            let mut canvas = Canvas::new(body.w, body.h);
            canvas.draw_pose(&pose, upx, 0.0, 0.0);
            canvas
        });
        // Die Oberkante des Kopfes, wie er gemalt ist.
        let head = Point::new(pet.pos().x, f64::from(feet_y - (pose.lift + 8) * cell) / s);
        PetFrame {
            id: self.id,
            body,
            body_image,
            catching: pet.catches(mouse, now),
            overlay: self.overlay(pet, now, head, look, stats),
        }
    }

    fn overlay(&mut self, pet: &Pet, now: f64, head: Point, look: &Look, stats: &mut Stats) -> Option<OverlayFrame> {
        let (bubble, effects) = (pet.bubble(), pet.effects());
        let Some(b) = bubble.filter(|_| effects.is_empty()) else {
            if effects.is_empty() {
                self.overlay = None;
                return None;
            }
            // Solange etwas schwebt, wird jedes Bild neu gemalt.
            self.overlay = None;
            let (rect, anchor) = place(head, pet, look);
            stats.overlay_draws += 1;
            let image = overlay(bubble, effects, anchor, now, pet.unit(), look.dark, look.scale);
            return Some(OverlayFrame { rect, image: Some(image) });
        };
        let (rect, anchor) = place(head, pet, look);
        let key = Key { text: b.text.clone(), spinner: b.spinner, anchor };
        let star = b.spinner.then(|| spinner_frame(now));
        let image = match &mut self.overlay {
            Some(cached) if cached.key == key => (cached.star != star).then(|| {
                cached.star = star;
                stats.star_turns += 1;
                with_star(&cached.base, cached.bubble, star, look.scale)
            }),
            _ => {
                stats.overlay_draws += 1;
                let mut base = Canvas::new(rect.w, rect.h);
                let bounds = Rect::new(0.0, 0.0, OVERLAY_W, OVERLAY_H);
                let at = draw_bubble(&mut base, b, anchor, bounds, None, look.dark, look.scale);
                let image = with_star(&base, at, star, look.scale);
                self.overlay = Some(Cached { key, base, bubble: at, star });
                Some(image)
            }
        };
        Some(OverlayFrame { rect, image })
    }
}

/// Pixel pro Rastereinheit: immer ganze Gerätepixel, damit die Pixel-Art auch bei 125 % scharf bleibt.
fn unit_px(unit: f64, scale: f64) -> u32 {
    ((unit * scale).round() as u32).max(1)
}

/// Wohin das Overlay kommt (Pixel) und wo darin der Kopf ist (Punkte).
fn place(head: Point, pet: &Pet, look: &Look) -> (PixelRect, Point) {
    let s = look.scale;
    let (frame, _) = overlay_frame(head, &screen_near(look.screens, pet.pos()));
    let rect = PixelRect {
        x: (frame.x * s).round() as i32,
        y: (frame.y * s).round() as i32,
        w: (OVERLAY_W * s).round() as u32,
        h: (OVERLAY_H * s).round() as u32,
    };
    let anchor = Point::new((head.x * s - f64::from(rect.x)) / s, (head.y * s - f64::from(rect.y)) / s);
    (rect, anchor)
}

fn with_star(base: &Canvas, bubble: Rect, star: Option<&str>, scale: f64) -> Canvas {
    let mut canvas = base.clone();
    if let Some(frame) = star {
        draw_star(&mut canvas, frame, bubble, scale);
    }
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unit_px_is_whole_pixels() {
        assert_eq!(unit_px(5.0, 1.25), 6);
        assert_eq!(unit_px(5.0, 1.5), 8);
        assert_eq!(unit_px(5.0, 2.0), 10);
        assert_eq!(unit_px(0.1, 1.0), 1);
    }
}
