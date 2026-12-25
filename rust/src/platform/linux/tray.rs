//! Das Symbol in der Leiste (StatusNotifierItem): KDE und viele andere zeigen es von selbst, GNOME nur mit der
//! Erweiterung „AppIndicator“. Das Menü zeichnet hier der Desktop. Ohne Leiste bleibt der Rechtsklick auf Clawd.

use super::inbox::{Bell, Note};
use crate::app::log;
use crate::core::world::{MenuAction, MenuEntry};
use crate::render::{Canvas, icon};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, StandardItem, SubMenu};
use ksni::{Icon, MenuItem, OfflineReason, ToolTip};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// So groß zeigen Leisten ihre Symbole, je nach Maßstab.
const SIZES: [u32; 4] = [22, 24, 32, 48];

pub struct Tray {
    entries: Arc<Mutex<Vec<MenuEntry>>>,
    /// Leer, bis D-Bus geantwortet hat.
    handle: Arc<OnceLock<Handle<Item>>>,
}

struct Item {
    entries: Arc<Mutex<Vec<MenuEntry>>>,
    bell: Bell,
}

impl Tray {
    /// Meldet das Symbol an, in einem eigenen Faden: Der Start wartet nicht auf D-Bus.
    pub fn start(entries: Vec<MenuEntry>, bell: Bell) -> Tray {
        let tray = Tray { entries: Arc::new(Mutex::new(entries)), handle: Arc::default() };
        let (item, slot) = (Item { entries: tray.entries.clone(), bell }, tray.handle.clone());
        std::thread::spawn(move || {
            // Beim Anmelden kann Clawd vor der Leiste da sein; dann erscheint das Symbol mit ihr.
            match item.assume_sni_available(true).spawn() {
                Ok(handle) => {
                    handle.update(|_| ()); // falls sich das Menü inzwischen geändert hat
                    let _ = slot.set(handle);
                }
                Err(e) => log::line(&format!("Kein Symbol in der Leiste ({e}).")),
            }
        });
        tray
    }

    /// Bringt das Menü auf den Stand; nur Änderungen kosten etwas.
    pub fn set_entries(&self, entries: Vec<MenuEntry>) {
        let mut now = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if *now != entries {
            *now = entries;
            drop(now);
            if let Some(handle) = self.handle.get() {
                handle.update(|_| ());
            }
        }
    }
}

impl ksni::Tray for Item {
    const MENU_ON_ACTIVATE: bool = true;

    fn id(&self) -> String {
        "clawd".to_string()
    }

    fn title(&self) -> String {
        "Clawd".to_string()
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip { title: "Clawd".to_string(), ..ToolTip::default() }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        SIZES.iter().map(|&px| pixmap(&icon::tray(px))).collect()
    }

    fn menu(&self) -> Vec<MenuItem<Item>> {
        items(&self.entries.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn watcher_offline(&self, _reason: OfflineReason) -> bool {
        true // warten, bis wieder eine Leiste da ist
    }
}

/// Deckkraft, Rot, Grün, Blau, nicht vormultipliziert.
fn pixmap(canvas: &Canvas) -> Icon {
    let mut data = canvas.straight();
    data.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.rotate_right(1));
    Icon { width: canvas.width as i32, height: canvas.height as i32, data }
}

fn items(entries: &[MenuEntry]) -> Vec<MenuItem<Item>> {
    entries.iter().map(item).collect()
}

fn item(entry: &MenuEntry) -> MenuItem<Item> {
    match entry {
        MenuEntry::Separator => MenuItem::Separator,
        MenuEntry::Submenu { title, children } => {
            SubMenu { label: label(title), submenu: items(children), ..SubMenu::default() }.into()
        }
        MenuEntry::Item { title, action, checked: Some(checked), enabled, .. } => CheckmarkItem {
            label: label(title),
            enabled: *enabled,
            checked: *checked,
            activate: choose(*action),
            ..CheckmarkItem::default()
        }
        .into(),
        MenuEntry::Item { title, action, checked: None, enabled, .. } => StandardItem {
            label: label(title),
            enabled: *enabled,
            activate: choose(*action),
            ..StandardItem::default()
        }
        .into(),
    }
}

/// Ein `_` würde den nächsten Buchstaben unterstreichen.
fn label(title: &str) -> String {
    title.replace('_', "__")
}

fn choose(action: MenuAction) -> Box<dyn Fn(&mut Item) + Send> {
    Box::new(move |item| {
        item.bell.ring(Note::Choose(action));
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_put_the_alpha_first() {
        let canvas = Canvas { width: 1, height: 2, pixels: vec![100, 50, 25, 128, 1, 2, 3, 255] };
        let icon = pixmap(&canvas);
        assert_eq!((icon.width, icon.height), (1, 2));
        assert_eq!(icon.data[0], 128);
        assert!(icon.data[1].abs_diff(199) <= 1, "nicht mehr vormultipliziert: {:?}", icon.data);
        assert_eq!(icon.data[4..], [255, 1, 2, 3]);
    }
}
