//! Titelleisten als Boden (Port von `WindowScanner` aus Clawd.swift, mit y nach unten).
//!
//! Die System-Schicht liefert die sichtbaren Fenster von vorne nach hinten; hier entsteht daraus,
//! wo Clawd stehen kann: die Oberkanten der Fenster, soweit kein Fenster davor sie verdeckt und
//! darüber Platz für ihn ist.

use super::geometry::{Rect, Screen};
use std::collections::HashMap;

/// Ein Fenster aus der Liste des Systems.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowInfo {
    pub id: u64,
    pub rect: Rect,
    /// 0 = normales Fenster; Leisten, Menüs und schwebende Fenster haben höhere Ebenen.
    pub layer: i32,
    pub alpha: f64,
    /// Clawds eigene Fenster.
    pub own: bool,
}

/// Ein begehbares Stück Oberkante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub window: u64,
    pub y: f64,
    pub min_x: f64,
    pub max_x: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Ledges {
    ledges: Vec<Ledge>,
    rects: HashMap<u64, Rect>,
}

impl Ledges {
    /// `windows` von vorne nach hinten; `clearance` ist der Platz, den Clawd über einer Kante braucht.
    pub fn scan(windows: &[WindowInfo], screens: &[Screen], clearance: f64) -> Ledges {
        let mut covering: Vec<Rect> = Vec::new(); // Fenster vor dem gerade betrachteten
        let mut rects = HashMap::new();
        let mut ledges = Vec::new();

        for w in windows {
            if w.own || !(0..20).contains(&w.layer) || w.alpha <= 0.05 {
                continue;
            }
            let rect = w.rect;
            if w.layer == 0 && rect.w >= 160.0 && rect.h >= 60.0 {
                rects.insert(w.id, rect);
                let top = rect.y;
                // Die Kante liegt im sichtbaren Bereich eines Bildschirms, und darüber ist Platz für Clawd.
                let screen = screens.iter().find(|s| {
                    let v = s.visible;
                    top <= v.bottom() - 1.0 && top - clearance >= v.y && rect.right() > v.x && rect.x < v.right()
                });
                if let Some(screen) = screen {
                    let mut parts = vec![(rect.x.max(screen.visible.x), rect.right().min(screen.visible.right()))];
                    for c in covering.iter().filter(|c| c.bottom() > top - clearance * 0.5 && c.y < top + 1.0) {
                        parts = parts
                            .into_iter()
                            .flat_map(|(a, b)| {
                                if c.right() <= a || c.x >= b {
                                    return vec![(a, b)];
                                }
                                let mut rest = Vec::new();
                                if c.x > a {
                                    rest.push((a, c.x));
                                }
                                if c.right() < b {
                                    rest.push((c.right(), b));
                                }
                                rest
                            })
                            .collect();
                    }
                    ledges.extend(
                        parts
                            .into_iter()
                            .filter(|(a, b)| b - a >= 48.0)
                            .map(|(min_x, max_x)| Ledge { window: w.id, y: top, min_x, max_x }),
                    );
                }
            }
            covering.push(rect);
        }
        Ledges { ledges, rects }
    }

    pub fn all(&self) -> &[Ledge] {
        &self.ledges
    }

    /// Wo ein Fenster gerade steht (nur Fenster, die als Boden in Frage kommen).
    pub fn rect(&self, id: u64) -> Option<Rect> {
        self.rects.get(&id).copied()
    }

    /// Die höchste Kante, die Clawd beim Fallen von `from_y` nach `to_y` an der Stelle `x` überquert.
    pub fn landing(&self, x: f64, from_y: f64, to_y: f64, margin: f64) -> Option<Ledge> {
        self.ledges
            .iter()
            .filter(|l| l.y >= from_y - 0.5 && l.y <= to_y + 0.5 && x >= l.min_x + margin && x <= l.max_x - margin)
            .min_by(|a, b| a.y.total_cmp(&b.y))
            .copied()
    }

    /// Das Stück Kante des Fensters `id` bei `x`, mit etwas Spielraum.
    pub fn ledge_of(&self, id: u64, x: f64, slack: f64) -> Option<Ledge> {
        self.ledges.iter().find(|l| l.window == id && x >= l.min_x - slack && x <= l.max_x + slack).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLEARANCE: f64 = 60.0;

    fn screens() -> Vec<Screen> {
        vec![Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 25.0, 1440.0, 875.0) }]
    }

    fn window(id: u64, x: f64, y: f64, w: f64, h: f64) -> WindowInfo {
        WindowInfo { id, rect: Rect::new(x, y, w, h), layer: 0, alpha: 1.0, own: false }
    }

    fn scan(windows: &[WindowInfo]) -> Ledges {
        Ledges::scan(windows, &screens(), CLEARANCE)
    }

    #[test]
    fn title_bar_becomes_a_ledge() {
        let l = scan(&[window(1, 100.0, 300.0, 600.0, 400.0)]);
        assert_eq!(l.all(), &[Ledge { window: 1, y: 300.0, min_x: 100.0, max_x: 700.0 }]);
        assert_eq!(l.rect(1), Some(Rect::new(100.0, 300.0, 600.0, 400.0)));
    }

    #[test]
    fn ledge_is_clipped_to_the_screen() {
        let l = scan(&[window(1, -100.0, 300.0, 600.0, 400.0)]);
        assert_eq!(l.all()[0].min_x, 0.0);
    }

    #[test]
    fn window_in_front_cuts_the_ledge() {
        let l = scan(&[window(2, 300.0, 250.0, 200.0, 300.0), window(1, 100.0, 300.0, 600.0, 400.0)]);
        let of_1: Vec<(f64, f64)> = l.all().iter().filter(|e| e.window == 1).map(|e| (e.min_x, e.max_x)).collect();
        assert_eq!(of_1, [(100.0, 300.0), (500.0, 700.0)]);
        assert!(l.all().iter().any(|e| e.window == 2 && e.y == 250.0), "das vordere Fenster hat selbst eine Kante");
    }

    #[test]
    fn window_far_above_does_not_cut() {
        // Das vordere Fenster endet weit über der Kante (mehr als die halbe Kopffreiheit darüber).
        let l = scan(&[window(2, 300.0, 100.0, 200.0, 100.0), window(1, 100.0, 300.0, 600.0, 400.0)]);
        assert!(l.all().iter().any(|e| e.window == 1 && e.min_x == 100.0 && e.max_x == 700.0));
    }

    #[test]
    fn small_or_hidden_windows_are_skipped() {
        let small = window(2, 300.0, 280.0, 100.0, 50.0); // zu klein für eine Kante, verdeckt aber
        let floating = WindowInfo { layer: 3, ..window(3, 550.0, 280.0, 200.0, 200.0) }; // verdeckt auch
        let invisible = WindowInfo { alpha: 0.01, ..window(4, 120.0, 280.0, 50.0, 50.0) }; // zählt gar nicht
        let own = WindowInfo { own: true, ..window(5, 200.0, 280.0, 60.0, 60.0) }; // Clawd selbst: zählt nicht
        let l = scan(&[small, floating, invisible, own, window(1, 100.0, 300.0, 600.0, 400.0)]);
        assert_eq!(l.rect(2), None);
        assert_eq!(l.rect(3), None);
        let of_1: Vec<(f64, f64)> = l.all().iter().filter(|e| e.window == 1).map(|e| (e.min_x, e.max_x)).collect();
        assert_eq!(of_1, [(100.0, 300.0), (400.0, 550.0)]);
    }

    #[test]
    fn no_room_above_no_ledge() {
        // Oberkante 40: darüber nur 15 statt 60 Punkte bis zur Menüleiste (wie ein Vollbild-Fenster)
        let l = scan(&[window(1, 0.0, 40.0, 1440.0, 860.0)]);
        assert!(l.all().is_empty());
        assert!(l.rect(1).is_some(), "das Fenster ist trotzdem bekannt");
    }

    #[test]
    fn short_pieces_are_dropped() {
        let l = scan(&[window(2, 140.0, 280.0, 560.0, 100.0), window(1, 100.0, 300.0, 600.0, 400.0)]);
        assert!(l.all().iter().all(|e| e.window != 1), "nur 40 Punkte frei: zu kurz");
    }

    #[test]
    fn landing_takes_the_highest_crossed_ledge() {
        let l = scan(&[window(1, 100.0, 300.0, 600.0, 100.0), window(2, 100.0, 500.0, 600.0, 200.0)]);
        assert_eq!(l.landing(400.0, 200.0, 600.0, 10.0).map(|e| e.y), Some(300.0));
        assert_eq!(l.landing(400.0, 350.0, 600.0, 10.0).map(|e| e.y), Some(500.0));
        assert_eq!(l.landing(400.0, 200.0, 280.0, 10.0), None, "noch nicht angekommen");
    }

    #[test]
    fn landing_respects_the_margin() {
        let l = scan(&[window(1, 100.0, 300.0, 600.0, 100.0)]);
        assert!(l.landing(105.0, 200.0, 400.0, 10.0).is_none());
        assert!(l.landing(115.0, 200.0, 400.0, 10.0).is_some());
    }

    #[test]
    fn ledge_of_with_slack() {
        let l = scan(&[window(1, 100.0, 300.0, 600.0, 100.0)]);
        assert!(l.ledge_of(1, 705.0, 15.0).is_some());
        assert!(l.ledge_of(1, 720.0, 15.0).is_none());
        assert!(l.ledge_of(2, 400.0, 15.0).is_none());
    }
}
