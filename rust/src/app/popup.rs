//! Das Rechtsklick-Menü unter Linux: Dort gibt es kein Menü vom System, also zeichnet Clawd ein eigenes.
//! Hier steht, welche Zeilen es hat, wo sie liegen und was Maus und Tasten darin tun (alles in Punkten).
//! Ein Untermenü klappt nicht auf, seine Punkte stehen eingerückt darunter.

use crate::core::geometry::{Point, Rect};
use crate::core::world::{MenuAction, MenuEntry};

pub const TEXT_SIZE: f64 = 12.0;
/// Breite eines Zeichens.
pub const CELL: f64 = 7.2;
pub const ROW: f64 = 23.0;
const SEPARATOR: f64 = 9.0;
/// Rand oben und unten.
const PADDING: f64 = 5.0;
/// Platz links für den Haken.
pub const LEFT: f64 = 28.0;
const RIGHT: f64 = 18.0;
/// So weit sind die Punkte eines Untermenüs eingerückt.
pub const INDENT: f64 = 16.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// Leer: eine Trennlinie.
    pub title: String,
    /// `None`: nur eine Überschrift oder Trennlinie.
    pub action: Option<MenuAction>,
    pub checked: bool,
    pub enabled: bool,
    pub indent: bool,
    /// Lage im Menü.
    pub y: f64,
    pub h: f64,
}

impl Row {
    pub fn is_separator(&self) -> bool {
        self.title.is_empty()
    }

    fn choice(&self) -> Option<MenuAction> {
        self.action.filter(|_| self.enabled)
    }
}

/// Was ein Klick oder eine Taste bewirkt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pick {
    Stay,
    Close,
    Choose(MenuAction),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Up,
    Down,
    Enter,
    Escape,
}

pub struct Popup {
    rows: Vec<Row>,
    rect: Rect,
    active: Option<usize>,
}

impl Popup {
    /// Geht neben dem Mauszeiger `at` auf, ganz auf dem Bildschirm `screen`.
    pub fn new(entries: &[MenuEntry], at: Point, screen: Rect) -> Popup {
        let mut rows = Vec::new();
        let mut y = PADDING;
        add(entries, false, &mut rows, &mut y);
        let width = |r: &Row| r.title.chars().count() as f64 * CELL + if r.indent { INDENT } else { 0.0 };
        let w = LEFT + rows.iter().map(width).fold(0.0, f64::max) + RIGHT;
        let h = y + PADDING;
        // Kein Platz rechts oder unten: nach links oder oben, aber nie über den Rand.
        let x = if at.x + w <= screen.right() { at.x } else { at.x - w };
        let y = if at.y + h <= screen.bottom() { at.y } else { at.y - h };
        let x = x.min(screen.right() - w).max(screen.x);
        let y = y.min(screen.bottom() - h).max(screen.y);
        Popup { rows, rect: Rect::new(x, y, w, h), active: None }
    }

    pub fn rect(&self) -> Rect {
        self.rect
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Die hervorgehobene Zeile.
    pub fn active(&self) -> Option<usize> {
        self.active
    }

    /// Die Maus steht jetzt bei `p`; `true`, wenn sich das Bild ändert.
    pub fn hover(&mut self, p: Point) -> bool {
        let at = self.row_at(p).filter(|&i| self.rows[i].choice().is_some());
        std::mem::replace(&mut self.active, at) != at
    }

    pub fn click(&self, p: Point) -> Pick {
        if !self.rect.contains(p) {
            return Pick::Close;
        }
        self.row_at(p).and_then(|i| self.rows[i].choice()).map_or(Pick::Stay, Pick::Choose)
    }

    pub fn key(&mut self, key: Key) -> Pick {
        match key {
            Key::Escape => Pick::Close,
            Key::Enter => self.active.and_then(|i| self.rows[i].choice()).map_or(Pick::Stay, Pick::Choose),
            Key::Up | Key::Down => {
                let usable: Vec<usize> = (0..self.rows.len()).filter(|&i| self.rows[i].choice().is_some()).collect();
                let now = self.active.and_then(|a| usable.iter().position(|&i| i == a));
                let n = usable.len();
                let next = match (now, key) {
                    _ if n == 0 => None,
                    (None, Key::Up) => Some(n - 1),
                    (None, _) => Some(0),
                    (Some(i), Key::Up) => Some((i + n - 1) % n),
                    (Some(i), _) => Some((i + 1) % n),
                };
                self.active = next.map(|i| usable[i]);
                Pick::Stay
            }
        }
    }

    fn row_at(&self, p: Point) -> Option<usize> {
        let y = p.y - self.rect.y;
        self.rect.contains(p).then(|| self.rows.iter().position(|r| y >= r.y && y < r.y + r.h)).flatten()
    }
}

fn add(entries: &[MenuEntry], indent: bool, rows: &mut Vec<Row>, y: &mut f64) {
    for entry in entries {
        let (title, action, checked, enabled) = match entry {
            MenuEntry::Item { title, action, checked, enabled, .. } => {
                (title.as_str(), Some(*action), *checked == Some(true), *enabled)
            }
            MenuEntry::Submenu { title, .. } => (title.as_str(), None, false, true),
            MenuEntry::Separator => ("", None, false, false),
        };
        let h = if title.is_empty() { SEPARATOR } else { ROW };
        rows.push(Row { title: title.to_string(), action, checked, enabled, indent, y: *y, h });
        *y += h;
        if let MenuEntry::Submenu { children, .. } = entry {
            add(children, true, rows, y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::Settings;
    use crate::core::world::World;

    const SCREEN: Rect = Rect::new(0.0, 0.0, 1000.0, 800.0);

    fn popup(at: Point) -> Popup {
        Popup::new(&World::new(Settings::default(), vec![], 1).menu(Some(0), false), at, SCREEN)
    }

    /// Die Mitte der Zeile mit diesem Titel.
    fn middle(p: &Popup, title: &str) -> Point {
        let row = p.rows().iter().find(|r| r.title == title).unwrap_or_else(|| panic!("{title} fehlt"));
        Point::new(p.rect().mid_x(), p.rect().y + row.y + row.h / 2.0)
    }

    #[test]
    fn rows_like_the_menu() {
        let p = popup(Point::new(100.0, 100.0));
        let titles: Vec<&str> = p.rows().iter().filter(|r| !r.is_separator()).map(|r| r.title.as_str()).collect();
        assert_eq!(titles, [
            "Neuer Clawd",
            "Schlafen legen",
            "Zu mir rufen",
            "Auf Fenstern laufen",
            "Gedankenblasen",
            "Bei Claude Code mitdenken",
            "Größe",
            "Klein",
            "Mittel",
            "Groß",
            "Beim Anmelden starten",
            "Clawd beenden",
        ]);
        let row = |t: &str| p.rows().iter().find(|r| r.title == t).unwrap();
        assert!(row("Mittel").checked && row("Mittel").indent && !row("Klein").checked);
        assert!(!row("Größe").indent && row("Größe").action.is_none());
        for pair in p.rows().windows(2) {
            assert_eq!(pair[0].y + pair[0].h, pair[1].y, "ohne Lücke");
        }
        let widest = "Bei Claude Code mitdenken".chars().count() as f64 * CELL;
        assert!(p.rect().w >= LEFT + widest, "alles passt hinein");
    }

    #[test]
    fn stays_on_the_screen() {
        let size = popup(Point::new(100.0, 100.0)).rect();
        assert_eq!((size.x, size.y), (100.0, 100.0), "beim Mauszeiger");
        for (x, y) in [(990.0, 100.0), (100.0, 790.0), (999.0, 799.0), (-5.0, -5.0)] {
            let r = popup(Point::new(x, y)).rect();
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= 1000.0 && r.bottom() <= 800.0, "{x}, {y}: {r:?}");
        }
        assert_eq!(popup(Point::new(500.0, 790.0)).rect().bottom(), 790.0, "nach oben, neben dem Zeiger");
    }

    #[test]
    fn clicks_choose_or_close() {
        let p = popup(Point::new(100.0, 100.0));
        assert_eq!(p.click(middle(&p, "Zu mir rufen")), Pick::Choose(MenuAction::CallAll));
        assert_eq!(p.click(middle(&p, "Groß")), Pick::Choose(MenuAction::SetSize(7.0)));
        assert_eq!(p.click(middle(&p, "Größe")), Pick::Stay, "nur eine Überschrift");
        assert_eq!(p.click(Point::new(50.0, 50.0)), Pick::Close, "daneben");
    }

    #[test]
    fn disabled_rows_do_nothing() {
        let mut entries = World::new(Settings::default(), vec![], 1).menu(None, false);
        if let MenuEntry::Item { enabled, .. } = &mut entries[0] {
            *enabled = false;
        }
        let mut p = Popup::new(&entries, Point::new(0.0, 0.0), SCREEN);
        let at = middle(&p, "Neuer Clawd");
        assert_eq!(p.click(at), Pick::Stay);
        assert!(!p.hover(at), "wird nicht hervorgehoben");
        p.key(Key::Down);
        assert_eq!(p.rows()[p.active().unwrap()].title, "Schlafen legen", "die Tasten überspringen sie");
    }

    #[test]
    fn hover_marks_one_row() {
        let mut p = popup(Point::new(100.0, 100.0));
        let at = middle(&p, "Gedankenblasen");
        assert!(p.hover(at));
        assert!(!p.hover(at), "nichts Neues zu malen");
        assert_eq!(p.rows()[p.active().unwrap()].title, "Gedankenblasen");
        assert!(p.hover(Point::new(0.0, 0.0)));
        assert_eq!(p.active(), None);
    }

    #[test]
    fn keys_walk_around() {
        let mut p = popup(Point::new(100.0, 100.0));
        assert_eq!(p.key(Key::Enter), Pick::Stay, "noch nichts gewählt");
        p.key(Key::Up);
        assert_eq!(p.key(Key::Enter), Pick::Choose(MenuAction::Quit), "von unten herein");
        p.key(Key::Down);
        assert_eq!(p.key(Key::Enter), Pick::Choose(MenuAction::AddPet), "rundherum");
        assert_eq!(p.key(Key::Escape), Pick::Close);
        assert_eq!(Popup::new(&[], Point::default(), SCREEN).key(Key::Down), Pick::Stay, "leer: kein Absturz");
    }
}
