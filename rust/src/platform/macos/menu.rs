//! Das Symbol in der Menüleiste und die Menüs. Was darin steht, sagt der Kern.

use super::panel::image_from;
use crate::core::world::{MenuAction, MenuEntry};
use crate::render::icon;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSControlStateValueOff, NSControlStateValueOn, NSMenu, NSMenuDelegate, NSMenuItem, NSStatusBar, NSStatusItem,
    NSVariableStatusItemLength,
};
use objc2_foundation::{NSSize, NSString, ns_string};

/// Wer gerufen wird, wenn jemand etwas wählt.
pub struct Target<'a> {
    pub object: &'a AnyObject,
    pub method: Sel,
}

/// Füllt `menu` neu und gibt die Aktionen zurück; die Stelle darin steht als `tag` am Menüpunkt.
pub fn fill(menu: &NSMenu, entries: &[MenuEntry], target: &Target, mtm: MainThreadMarker) -> Vec<MenuAction> {
    let mut actions = Vec::new();
    menu.removeAllItems();
    add(menu, entries, target, &mut actions, mtm);
    actions
}

fn add(
    menu: &NSMenu,
    entries: &[MenuEntry],
    target: &Target,
    actions: &mut Vec<MenuAction>,
    mtm: MainThreadMarker,
) {
    menu.setAutoenablesItems(false); // was wählbar ist, weiß der Kern
    let item = |title: &str, method: Option<Sel>, key: Option<char>| {
        let (title, key) = (NSString::from_str(title), NSString::from_str(&key.map(String::from).unwrap_or_default()));
        unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &title, method, &key) }
    };
    for entry in entries {
        match entry {
            MenuEntry::Item { title, action, checked, enabled, key } => {
                let item = item(title, Some(target.method), *key);
                unsafe { item.setTarget(Some(target.object)) };
                item.setTag(actions.len() as isize);
                item.setEnabled(*enabled);
                item.setState(if *checked == Some(true) { NSControlStateValueOn } else { NSControlStateValueOff });
                actions.push(*action);
                menu.addItem(&item);
            }
            MenuEntry::Submenu { title, children } => {
                let (item, sub) = (item(title, None, None), NSMenu::new(mtm));
                add(&sub, children, target, actions, mtm);
                item.setSubmenu(Some(&sub));
                menu.addItem(&item);
            }
            MenuEntry::Separator => menu.addItem(&NSMenuItem::separatorItem(mtm)),
        }
    }
}

/// Clawd in der Menüleiste. Sein Menü füllt `delegate` jedes Mal frisch, wenn es aufgeht.
pub fn status_item(delegate: &ProtocolObject<dyn NSMenuDelegate>, mtm: MainThreadMarker) -> Retained<NSStatusItem> {
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
    if let Some(button) = item.button(mtm) {
        let image = image_from(&icon::menu_bar(2), NSSize::new(18.0, 12.0));
        button.setImage(image.as_deref());
        button.setToolTip(Some(ns_string!("Clawd")));
    }
    let menu = NSMenu::new(mtm);
    menu.setDelegate(Some(delegate));
    item.setMenu(Some(&menu));
    item
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::settings::Settings;
    use crate::core::world::World;
    use objc2::sel;
    use objc2_foundation::NSObject;

    #[test]
    fn a_menu_shows_what_the_core_says() {
        // SAFETY: Menüs, die nirgends zu sehen sind, sind gewöhnliche Objekte; benutzt nur dieser Faden sie.
        let mtm = unsafe { MainThreadMarker::new_unchecked() };
        let mut entries = World::new(Settings::default(), vec![], 1).menu(None, true);
        if let MenuEntry::Item { enabled, .. } = &mut entries[0] {
            *enabled = false;
        }
        let object = NSObject::new();
        let menu = NSMenu::new(mtm);
        let target = Target { object: &object, method: sel!(choose:) };
        fill(&menu, &entries, &target, mtm);
        let actions = fill(&menu, &entries, &target, mtm);
        assert_eq!(menu.numberOfItems() as usize, entries.len(), "neu gefüllt, nicht angehängt");

        let titled = |menu: &NSMenu, title: &str| {
            menu.itemWithTitle(&NSString::from_str(title)).unwrap_or_else(|| panic!("{title} fehlt"))
        };
        let new = titled(&menu, "Neuer Clawd");
        assert_eq!((new.isEnabled(), new.keyEquivalent().to_string()), (false, "n".to_string()));
        let login = titled(&menu, "Beim Anmelden starten");
        assert_eq!(login.state(), NSControlStateValueOn);
        assert_eq!(actions[login.tag() as usize], MenuAction::StartAtLogin);
        assert_eq!(actions[titled(&menu, "Clawd beenden").tag() as usize], MenuAction::Quit);
        assert_eq!(titled(&menu, "Clawd beenden").keyEquivalent().to_string(), "q");
        let sizes = titled(&menu, "Größe").submenu().expect("Untermenü");
        assert_eq!(actions[titled(&sizes, "Groß").tag() as usize], MenuAction::SetSize(7.0));
        assert_eq!(titled(&sizes, "Mittel").state(), NSControlStateValueOn);
        assert_eq!(titled(&sizes, "Klein").state(), NSControlStateValueOff);
    }
}
