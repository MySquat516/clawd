//! Punkte, Rechtecke und Bildschirme in Punkten, y nach unten, Ursprung oben links am Hauptbildschirm.

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    pub fn mid_x(&self) -> f64 {
        self.x + self.w / 2.0
    }

    /// Wie `CGRect.contains`: linke und obere Kante gehören dazu, rechte und untere nicht.
    pub fn contains(&self, p: Point) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Dasselbe Rechteck, wenn y von der anderen Kante einer `height` hohen Fläche aus zählt: AppKit auf dem
    /// Mac misst von unten, der Kern von oben. Zweimal angewendet ergibt wieder das Rechteck selbst.
    pub fn upside_down(&self, height: f64) -> Rect {
        Rect::new(self.x, height - self.bottom(), self.w, self.h)
    }

    /// Was beide Rechtecke gemeinsam haben.
    pub fn overlap(&self, other: &Rect) -> Option<Rect> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (self.right().min(other.right()), self.bottom().min(other.bottom()));
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }

    /// Um `d` nach allen Seiten vergrößert (negativ: verkleinert).
    pub fn grown(&self, d: f64) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
}

/// Ein Bildschirm: ganzer Rahmen und der Teil ohne Menü-, Task- und Dockleiste.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub frame: Rect,
    pub visible: Rect,
}

/// Wenn das System keinen Bildschirm meldet (wie in der Mac-App: 1440 × 900 mit Menüleiste).
pub const FALLBACK_SCREEN: Screen =
    Screen { frame: Rect::new(0.0, 0.0, 1440.0, 900.0), visible: Rect::new(0.0, 25.0, 1440.0, 875.0) };

/// Liegt `p` auf einem der Bildschirme (mit 2 Punkten Spielraum)?
pub fn is_on_screen(screens: &[Screen], p: Point) -> bool {
    screens.iter().any(|s| s.frame.grown(2.0).contains(p))
}

/// Der Bildschirm, auf dem `p` liegt, sonst der nächste (Port von `World.screen(near:)`).
pub fn screen_near(screens: &[Screen], p: Point) -> Screen {
    if let Some(s) = screens.iter().find(|s| s.frame.contains(p)) {
        return *s;
    }
    let distance = |s: &Screen| {
        let dx = (s.frame.x - p.x).max(0.0).max(p.x - s.frame.right());
        let dy = (s.frame.y - p.y).max(0.0).max(p.y - s.frame.bottom());
        dx * dx + dy * dy
    };
    screens.iter().copied().min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap_or(FALLBACK_SCREEN)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_near_picks_the_containing_or_closest_screen() {
        let left = Screen { frame: Rect::new(0.0, 0.0, 1000.0, 800.0), visible: Rect::new(0.0, 25.0, 1000.0, 775.0) };
        let right =
            Screen { frame: Rect::new(1000.0, 0.0, 800.0, 600.0), visible: Rect::new(1000.0, 0.0, 800.0, 600.0) };
        assert_eq!(screen_near(&[left, right], Point::new(1200.0, 100.0)), right);
        assert_eq!(screen_near(&[left, right], Point::new(1200.0, 700.0)), right, "unter dem rechten: der nächste");
        assert_eq!(screen_near(&[left, right], Point::new(-50.0, 300.0)), left);
        assert_eq!(screen_near(&[left, right], Point::new(1000.0, 100.0)), right, "auf der gemeinsamen Kante: der, der ihn enthält");
        assert_eq!(screen_near(&[], Point::new(5.0, 5.0)), FALLBACK_SCREEN);
    }

    #[test]
    fn overlap_is_the_common_part() {
        let screen = Rect::new(0.0, 0.0, 1000.0, 800.0);
        assert_eq!(screen.overlap(&Rect::new(-10.0, 30.0, 2000.0, 700.0)), Some(Rect::new(0.0, 30.0, 1000.0, 700.0)));
        assert_eq!(screen.overlap(&Rect::new(1000.0, 0.0, 10.0, 10.0)), None, "nur die Kante gemeinsam");
        assert_eq!(screen.overlap(&Rect::default()), None);
    }

    #[test]
    fn upside_down_turns_y_around() {
        // Ein Mac-Bildschirm mit 900 Punkten Höhe: AppKit zählt y von unten.
        let visible = Rect::new(0.0, 70.0, 1440.0, 805.0); // unten das Dock, oben 25 Punkte Menüleiste
        assert_eq!(visible.upside_down(900.0), Rect::new(0.0, 25.0, 1440.0, 805.0));
        assert_eq!(visible.upside_down(900.0).upside_down(900.0), visible, "und zurück");
        let above = Rect::new(200.0, 900.0, 1920.0, 1080.0);
        assert_eq!(above.upside_down(900.0), Rect::new(200.0, -1080.0, 1920.0, 1080.0), "der Bildschirm darüber");
    }
}
