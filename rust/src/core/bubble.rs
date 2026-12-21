//! Sprechblasen und kleine Effekte als Daten (Port von `Bubble` und `Effect` aus Clawd.swift).
//! Gezeichnet werden sie in Etappe 3.

/// Eine Sprechblase. `until == f64::INFINITY`: Sie bleibt, bis sich Claudes Zustand ändert.
#[derive(Clone, Debug, PartialEq)]
pub struct Bubble {
    pub text: String,
    /// Mit drehendem Claude-Kringel davor (Denkblase).
    pub spinner: bool,
    pub until: f64,
}

impl Bubble {
    pub fn lasting(&self) -> bool {
        self.until == f64::INFINITY
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectKind {
    Heart,
    Zee,
    Bang,
}

/// Ein Herz, ein „z“ oder ein „!“ über Clawds Kopf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effect {
    pub kind: EffectKind,
    pub born: f64,
    pub life: f64,
    /// Start relativ zum Kopf; `dy` und `rise` zählen wie in der Mac-App nach oben.
    pub dx: f64,
    pub dy: f64,
    /// Bewegung in Punkten pro Sekunde.
    pub drift: f64,
    pub rise: f64,
}

// ---- Maße der Blasen (Port von `OverlayArt` und `Pet.updateOverlay`), in Punkten, y nach unten ----

use super::geometry::{Point, Rect, Screen};

/// Das Overlay über einem Clawd: so groß wie in der Mac-App.
pub const OVERLAY_W: f64 = 220.0;
pub const OVERLAY_H: f64 = 100.0;
/// Wo der Kopf im Overlay sitzt: 84 Punkte unter der Oberkante (Mac: 16 über der Unterkante).
pub const OVERLAY_HEAD: f64 = 84.0;
/// Schriftgröße der Worte in der Blase.
pub const TEXT_SIZE: f64 = 12.0;
/// Breite eines Zeichens wie bei SF Mono Medium 12 pt in der Mac-App (gemessen in ihrem Bild).
pub const ADVANCE: f64 = 7.41;
/// Zeilenhöhe der Mac-App, schon aufgerundet.
pub const LINE_HEIGHT: f64 = 15.0;
/// Die Grundlinie der Worte liegt so weit über der Unterkante der Blase.
pub const BASELINE: f64 = 7.0;
/// Spalte für den Kringel vor den Worten: sein breitestes Bild plus ein Leerzeichen (gemessen).
pub const STAR_COLUMN: f64 = 14.95;
/// Radius der runden Ecken.
pub const CORNER: f64 = 9.0;

/// Wie breit die Worte sind: jedes Zeichen gleich breit.
pub fn text_width(text: &str) -> f64 {
    text.chars().count() as f64 * ADVANCE
}

/// Wo die Blase hinkommt: mittig über `anchor` (dem Kopf), 4 Punkte im Rand von `bounds`, auf ganzen Punkten.
pub fn bubble_rect(b: &Bubble, anchor: Point, bounds: Rect) -> Rect {
    let star = if b.spinner { STAR_COLUMN } else { 0.0 };
    let (w, h) = ((text_width(&b.text) + star).ceil() + 18.0, LINE_HEIGHT + 8.0);
    let x = (anchor.x - w / 2.0).round().max(bounds.x + 4.0).min(bounds.right() - w - 4.0);
    let bottom = (anchor.y - 7.0).round();
    Rect::new(x, bottom - h, w, h)
}

/// Die Spalte für den drehenden Kringel einer Denkblase, auf ganzen Punkten.
pub fn star_rect(bubble: Rect) -> Rect {
    Rect::new(bubble.x + 9.0, bubble.y + 4.0, STAR_COLUMN.ceil(), bubble.h - 8.0)
}

/// Linker Punkt der Grundlinie, auf der die Worte stehen.
pub fn text_origin(b: &Bubble, bubble: Rect) -> Point {
    let star = if b.spinner { STAR_COLUMN } else { 0.0 };
    Point::new(bubble.x + 9.0 + star, bubble.bottom() - BASELINE)
}

/// Wo die Spitze der Blase nach unten zeigt: über dem Kopf, aber nie in den runden Ecken.
pub fn tail_x(anchor: Point, bubble: Rect) -> f64 {
    anchor.x.round().max(bubble.x + 11.0).min(bubble.right() - 11.0)
}

/// Herzen und „!“ steigen über der Blase auf, damit sie ihre Worte nie verdecken.
pub fn effect_anchor(anchor: Point, above: Option<Rect>) -> Point {
    match above {
        Some(r) => Point::new(anchor.x, anchor.y.min(r.y - 2.0)),
        None => anchor,
    }
}

/// Was von einem Effekt gerade zu sehen ist.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EffectShape {
    /// Ein Pixel-Herz um `center` aus Zellen der Breite `cell`.
    Heart { center: Point, cell: f64 },
    /// Ein „z“, mittig um `center` in der Schriftgröße `size`.
    Zee { center: Point, size: f64 },
    /// Ein „!“, mittig um `center` in der Schriftgröße `size`.
    Bang { center: Point, size: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EffectLook {
    pub shape: EffectShape,
    /// Deckkraft 0 bis 1.
    pub alpha: f64,
}

/// Wo und wie ein Effekt zur Zeit `now` zu sehen ist; `None` vor seiner Geburt und nach seinem Ende.
pub fn effect_look(e: &Effect, anchor: Point, now: f64, unit: f64) -> Option<EffectLook> {
    let age = now - e.born;
    let t = age / e.life;
    if !(0.0..=1.0).contains(&t) {
        return None;
    }
    let alpha = if t < 0.6 { 1.0 } else { (1.0 - (t - 0.6) / 0.4).max(0.0) };
    // `dy` und `rise` zählen wie in der Mac-App nach oben.
    let center = Point::new(anchor.x + e.dx + e.drift * age, anchor.y - e.dy - e.rise * age);
    let shape = match e.kind {
        EffectKind::Heart => EffectShape::Heart {
            center: Point::new(center.x.round(), center.y.round()),
            cell: (unit * 0.55).round().max(2.0),
        },
        EffectKind::Zee => EffectShape::Zee { center, size: 12.0 + 8.0 * t },
        EffectKind::Bang => {
            let pop = if t < 0.15 { 0.6 + t / 0.15 * 0.4 } else { 1.0 };
            EffectShape::Bang { center, size: 24.0 * pop }
        }
    };
    Some(EffectLook { shape, alpha })
}

/// Das Overlay-Fenster über dem Kopf und wo der Kopf darin liegt (Port aus `Pet.updateOverlay`):
/// waagerecht im sichtbaren Bereich des Bildschirms, oben nie über dessen Rand.
pub fn overlay_frame(head: Point, screen: &Screen) -> (Rect, Point) {
    let x = (head.x - OVERLAY_W / 2.0).round().max(screen.visible.x).min(screen.visible.right() - OVERLAY_W);
    let y = (head.y - OVERLAY_HEAD).round().max(screen.frame.y);
    (Rect::new(x, y, OVERLAY_W, OVERLAY_H), Point::new(head.x - x, head.y - y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::claude::verb_for_tool;
    use crate::core::words;

    const OVERLAY: Rect = Rect::new(0.0, 0.0, OVERLAY_W, OVERLAY_H);
    const HEAD: Point = Point::new(110.0, OVERLAY_HEAD);

    fn bubble(text: &str, spinner: bool) -> Bubble {
        Bubble { text: text.to_string(), spinner, until: 0.0 }
    }

    fn inside(outer: Rect, inner: Rect) -> bool {
        inner.x >= outer.x && inner.y >= outer.y && inner.right() <= outer.right() && inner.bottom() <= outer.bottom()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    /// Port von `UnitTests.overlayLayout`: Herzen und „!“ dürfen die Worte nicht verdecken („Fer♥g!“).
    #[test]
    fn overlay_layout() {
        let calling = bubble_rect(&bubble("Claude braucht dich!", false), HEAD, OVERLAY);
        assert!(
            calling.w > 100.0 && calling.bottom() < HEAD.y && inside(OVERLAY, calling),
            "Blase sitzt über dem Kopf im Overlay: {calling:?}"
        );
        let some_box = Rect::new(30.0, 54.0, 160.0, 23.0);
        let lifted = effect_anchor(HEAD, Some(some_box));
        assert!(lifted.y <= some_box.y && lifted.x == HEAD.x, "Herz und ! starten über der Blase: {lifted:?}");
        assert_eq!(effect_anchor(HEAD, None), HEAD, "ohne Blase starten sie am Kopf");
        let think = bubble_rect(&bubble("Liest…", true), Point::new(110.3, 83.6), OVERLAY);
        let star = star_rect(think);
        let whole = |v: f64| v == v.round();
        assert!(
            star.w > 8.0 && inside(think, star) && [star.x, star.y, star.w, star.h].into_iter().all(whole),
            "der Kringel sitzt in der Blase, auf ganzen Punkten (nicht verschwommen): {star:?} in {think:?}"
        );
    }

    /// Port von `UnitTests.texts`: alles, was Clawd sagt, passt in seine Blase.
    #[test]
    fn every_phrase_fits() {
        let fits = |text: &str, spinner: bool| {
            let r = bubble_rect(&bubble(text, spinner), HEAD, OVERLAY);
            r.x >= 4.0 && r.right() <= OVERLAY_W - 4.0
        };
        let tools: Vec<&str> =
            ["Read", "Edit", "Bash", "Grep", "WebFetch", "TodoWrite"].into_iter().filter_map(verb_for_tool).collect();
        assert_eq!(tools.len(), 6);
        let thinking = words::VERBS.iter().map(|v| format!("{v}…")).chain(tools.iter().map(|t| t.to_string()));
        let mut too_wide: Vec<String> = thinking.filter(|t| !fits(t, true)).collect();
        for list in [
            words::GREETINGS,
            words::DONE,
            words::CALLS,
            words::CLICKED,
            words::WOKEN,
            words::LIFTED,
            words::THROWN,
            words::LANDED,
        ] {
            too_wide.extend(list.iter().filter(|t| !fits(t, false)).map(|t| t.to_string()));
        }
        assert!(too_wide.is_empty(), "jede Sprechblase passt ins Bild, zu breit: {too_wide:?}");
    }

    /// Gemessen im Bogen der Mac-App (Zelle 240 × 175, Kopf bei y 98, sitzend bei 108).
    #[test]
    fn bubbles_sit_where_the_mac_app_puts_them() {
        let cell = |col: f64| Rect::new(col * 240.0, 0.0, 240.0, 175.0);
        let at = |col: f64, y: f64| Point::new(col * 240.0 + 120.0, y);
        let rect = |t: &str, s: bool, col: f64, y: f64| bubble_rect(&bubble(t, s), at(col, y), cell(col));
        assert_eq!(rect("Pondering…", true, 0.0, 98.0), Rect::new(66.0, 68.0, 108.0, 23.0));
        assert_eq!(rect("Moin!", false, 1.0, 98.0), Rect::new(332.0, 68.0, 56.0, 23.0));
        assert_eq!(rect("Führt Befehl aus…", true, 0.0, 108.0), Rect::new(41.0, 78.0, 159.0, 23.0));
        assert_eq!(rect("Claude braucht dich!", false, 1.0, 98.0), Rect::new(277.0, 68.0, 167.0, 23.0));
        assert_eq!(rect("Fertig!", false, 2.0, 98.0), Rect::new(565.0, 68.0, 70.0, 23.0));
    }

    #[test]
    fn words_start_after_the_star_column() {
        let r = Rect::new(66.0, 68.0, 108.0, 23.0);
        assert_eq!(text_origin(&bubble("Moin!", false), r), Point::new(75.0, 84.0));
        assert_eq!(text_origin(&bubble("Pondering…", true), r), Point::new(75.0 + STAR_COLUMN, 84.0));
        assert_eq!(star_rect(r), Rect::new(75.0, 72.0, 15.0, 15.0));
    }

    #[test]
    fn bubble_stays_inside_at_the_edges() {
        let b = bubble("Claude wartet auf dich!", false);
        let left_head = Point::new(3.0, HEAD.y);
        let left = bubble_rect(&b, left_head, OVERLAY);
        assert_eq!(left.x, 4.0);
        assert_eq!(tail_x(left_head, left), left.x + 11.0, "die Spitze bleibt aus der runden Ecke");
        let right_head = Point::new(217.0, HEAD.y);
        let right = bubble_rect(&b, right_head, OVERLAY);
        assert_eq!(right.right(), 216.0);
        assert_eq!(tail_x(right_head, right), right.right() - 11.0);
        let mid_head = Point::new(110.4, HEAD.y);
        assert_eq!(tail_x(mid_head, bubble_rect(&b, mid_head, OVERLAY)), 110.0, "sonst genau über dem Kopf");
    }

    #[test]
    fn effects_move_like_in_the_mac_app() {
        let heart = Effect { kind: EffectKind::Heart, born: 10.0, life: 1.1, dx: 2.0, dy: 4.0, drift: 6.0, rise: 44.0 };
        let look = effect_look(&heart, HEAD, 10.35, 5.0).unwrap();
        assert_eq!(look.shape, EffectShape::Heart { center: Point::new(114.0, 65.0), cell: 3.0 });
        assert_eq!(look.alpha, 1.0);
        assert!(close(effect_look(&heart, HEAD, 10.88, 5.0).unwrap().alpha, 0.5), "ab 60 % blasst es aus");

        let zee = Effect { kind: EffectKind::Zee, born: 0.0, life: 2.4, dx: 25.0, dy: 4.0, drift: 9.0, rise: 16.0 };
        let EffectShape::Zee { center, size } = effect_look(&zee, HEAD, 0.5, 5.0).unwrap().shape else {
            panic!("ein z")
        };
        assert!(close(center.x, 139.5) && close(center.y, 72.0), "{center:?}");
        assert!(close(size, 12.0 + 8.0 * 0.5 / 2.4), "das z wächst beim Aufsteigen: {size}");

        let bang = Effect { kind: EffectKind::Bang, born: 0.0, life: 0.8, dx: 0.0, dy: 12.0, drift: 0.0, rise: 8.0 };
        let shape_at = |t: f64| effect_look(&bang, HEAD, t, 5.0).unwrap().shape;
        let size_at = |t: f64| match shape_at(t) {
            EffectShape::Bang { size, .. } => size,
            other => panic!("ein !, nicht {other:?}"),
        };
        assert!(close(size_at(0.0), 14.4) && close(size_at(0.06), 19.2) && close(size_at(0.3), 24.0), "es ploppt auf");
        assert_eq!(shape_at(0.3), EffectShape::Bang { center: Point::new(110.0, 84.0 - 12.0 - 8.0 * 0.3), size: 24.0 });
    }

    #[test]
    fn effects_only_live_their_life() {
        let e = Effect { kind: EffectKind::Heart, born: 0.0, life: 1.1, dx: 0.0, dy: 4.0, drift: 0.0, rise: 44.0 };
        assert!(effect_look(&e, HEAD, -0.01, 5.0).is_none(), "noch nicht geboren");
        assert!(effect_look(&e, HEAD, 1.11, 5.0).is_none(), "schon vorbei");
        assert!(effect_look(&e, HEAD, 1.1, 5.0).unwrap().alpha < 1e-9, "am Ende unsichtbar");
    }

    #[test]
    fn heart_cell_by_size() {
        let e = Effect { kind: EffectKind::Heart, born: 0.0, life: 1.1, dx: 0.0, dy: 4.0, drift: 0.0, rise: 44.0 };
        let cell = |unit: f64| match effect_look(&e, HEAD, 0.1, unit).unwrap().shape {
            EffectShape::Heart { cell, .. } => cell,
            other => panic!("ein Herz, nicht {other:?}"),
        };
        assert_eq!([cell(3.0), cell(5.0), cell(7.0)], [2.0, 3.0, 4.0]);
    }

    #[test]
    fn overlay_frame_stays_on_screen() {
        let screen =
            Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 25.0, 1440.0, 875.0) };
        assert_eq!(
            overlay_frame(Point::new(500.0, 400.0), &screen),
            (Rect::new(390.0, 316.0, OVERLAY_W, OVERLAY_H), Point::new(110.0, OVERLAY_HEAD))
        );
        let (r, a) = overlay_frame(Point::new(50.0, 400.0), &screen);
        assert_eq!((r.x, a.x), (0.0, 50.0), "links am Rand");
        let (r, a) = overlay_frame(Point::new(1430.0, 400.0), &screen);
        assert_eq!((r.x, a.x), (1220.0, 210.0), "rechts am Rand");
        let (r, a) = overlay_frame(Point::new(500.0, 40.0), &screen);
        assert_eq!((r.y, a.y), (0.0, 40.0), "oben am Bildschirm");
    }
}
