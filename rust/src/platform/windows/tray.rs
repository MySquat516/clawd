//! Das Tray-Symbol im Infobereich der Taskleiste und die Menüs (wie Menüleiste und Kontextmenü der
//! Mac-App). Die Einträge kommen aus `World::menu`; hier wird nur gezeigt und zurückgemeldet.

use super::layered::wide;
use crate::core::world::{MenuAction, MenuEntry};
use crate::render::Canvas;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateBitmap, CreateDIBSection, DIB_RGB_COLORS, DeleteObject, GetDC,
    RGBQUAD, ReleaseDC,
};
use windows_sys::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, DestroyIcon, DestroyMenu, GetForegroundWindow, HICON, HMENU,
    ICONINFO, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW, SetForegroundWindow,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenuEx, WM_APP, WM_NULL,
};

/// Diese Nachricht schickt das Tray-Symbol an das Steuerfenster; `lparam` ist das Mausereignis.
pub const WM_TRAY: u32 = WM_APP + 1;
const TRAY_ID: u32 = 1;

/// Ein Symbol (32 Bit mit Alphakanal) aus einem Bild.
pub fn icon(canvas: &Canvas) -> Option<HICON> {
    let (w, h) = (canvas.width as i32, canvas.height as i32);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h, // Zeilen von oben nach unten
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [RGBQUAD { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbReserved: 0 }],
    };
    let screen = unsafe { GetDC(null_mut()) };
    let mut bits = null_mut();
    let color = unsafe { CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
    unsafe { ReleaseDC(null_mut(), screen) };
    if color.is_null() || bits.is_null() {
        return None;
    }
    let len = canvas.pixels.len();
    let dst = unsafe { std::slice::from_raw_parts_mut(bits.cast::<u8>(), len) };
    // Nur ganz deckende oder ganz durchsichtige Pixel: vormultipliziert oder nicht ist hier gleich.
    for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(canvas.pixels.as_chunks::<4>().0) {
        *d = [s[2], s[1], s[0], s[3]];
    }
    // Die Maske braucht Windows trotzdem; mit Alphakanal zählt sie nicht.
    let mask_bits = vec![0u8; ((w + 15) / 16 * 2 * h) as usize];
    let mask = unsafe { CreateBitmap(w, h, 1, 1, mask_bits.as_ptr().cast()) };
    let ii = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
    let icon = unsafe { CreateIconIndirect(&ii) };
    unsafe {
        DeleteObject(color);
        DeleteObject(mask);
    }
    (!icon.is_null()).then_some(icon)
}

/// Das Tray-Symbol; verschwindet mit `Drop`.
pub struct Tray {
    hwnd: HWND,
    icon: HICON,
}

impl Tray {
    /// Meldet das Symbol an; die Mausereignisse kommen als `WM_TRAY` an `hwnd`.
    pub fn add(hwnd: HWND, icon: HICON) -> Tray {
        let tray = Tray { hwnd, icon };
        tray.show();
        tray
    }

    /// Meldet das Symbol (wieder) an, etwa nachdem der Explorer neu gestartet ist („TaskbarCreated“).
    pub fn show(&self) -> bool {
        unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) != 0 }
    }

    /// Ein neues Bild, etwa nach einem Wechsel der Skalierung.
    pub fn set_icon(&mut self, icon: HICON) {
        let old = std::mem::replace(&mut self.icon, icon);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &self.data());
            DestroyIcon(old);
        }
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_TRAY,
            hIcon: self.icon,
            ..Default::default()
        };
        let tip = wide("Clawd");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        data
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &self.data());
            DestroyIcon(self.icon);
        }
    }
}

/// Baut ein Windows-Menü; Befehl `n` gehört zur Aktion `actions[n - 1]`.
pub fn build_menu(entries: &[MenuEntry]) -> (HMENU, Vec<MenuAction>) {
    let mut actions = Vec::new();
    let menu = fill(entries, &mut actions);
    (menu, actions)
}

fn fill(entries: &[MenuEntry], actions: &mut Vec<MenuAction>) -> HMENU {
    let menu = unsafe { CreatePopupMenu() };
    for entry in entries {
        match entry {
            MenuEntry::Item { title, action, checked, enabled, .. } => {
                actions.push(*action);
                let mut flags = MF_STRING;
                if *checked == Some(true) {
                    flags |= MF_CHECKED;
                }
                if !enabled {
                    flags |= MF_GRAYED;
                }
                let text = wide(title);
                unsafe { AppendMenuW(menu, flags, actions.len(), text.as_ptr()) };
            }
            MenuEntry::Submenu { title, children } => {
                let sub = fill(children, actions);
                let text = wide(title);
                unsafe { AppendMenuW(menu, MF_POPUP, sub as usize, text.as_ptr()) };
            }
            MenuEntry::Separator => {
                unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null()) };
            }
        }
    }
    menu
}

/// Zeigt das Menü bei `at` (Pixel) und wartet, bis es zu ist. `owner` ist das Steuerfenster: Es muss
/// kurz vorne sein, sonst schließt das Menü nicht, wenn man daneben klickt. Danach bekommt das Fenster,
/// das vorher vorne war, den Fokus zurück, wenn niemand anderes ihn genommen hat.
pub fn show_menu(owner: HWND, entries: &[MenuEntry], at: POINT) -> Option<MenuAction> {
    let (menu, actions) = build_menu(entries);
    let before = unsafe { GetForegroundWindow() };
    unsafe { SetForegroundWindow(owner) };
    let command = unsafe { TrackPopupMenuEx(menu, TPM_RETURNCMD | TPM_RIGHTBUTTON, at.x, at.y, owner, null_mut()) };
    unsafe {
        PostMessageW(owner, WM_NULL, 0, 0);
        DestroyMenu(menu);
        if !before.is_null() && before != owner && GetForegroundWindow() == owner {
            SetForegroundWindow(before);
        }
    }
    usize::try_from(command).ok().and_then(|n| n.checked_sub(1)).and_then(|i| actions.get(i).copied())
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::render::icon::tray;
    use windows_sys::Win32::Graphics::Gdi::{BITMAP, GetObjectW};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetIconInfo, GetMenuItemCount, GetMenuItemInfoW, MENUITEMINFOW, MFS_CHECKED, MFS_GRAYED, MFT_SEPARATOR,
        MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU,
    };

    /// Was im Menü an Position `i` steht: Titel, Kennung, Haken, ausgegraut, Trenner, Untermenü.
    fn item(menu: HMENU, i: u32) -> (String, u32, bool, bool, bool, HMENU) {
        let mut text = [0u16; 64];
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING | MIIM_SUBMENU,
            dwTypeData: text.as_mut_ptr(),
            cch: text.len() as u32,
            ..Default::default()
        };
        assert_ne!(unsafe { GetMenuItemInfoW(menu, i, 1, &mut info) }, 0);
        let title = String::from_utf16_lossy(&text[..info.cch as usize]);
        let checked = info.fState & MFS_CHECKED != 0;
        let grayed = info.fState & MFS_GRAYED != 0;
        (title, info.wID, checked, grayed, info.fType & MFT_SEPARATOR != 0, info.hSubMenu)
    }

    fn entry(title: &str, action: MenuAction, checked: Option<bool>, enabled: bool) -> MenuEntry {
        MenuEntry::Item { title: title.into(), action, checked, enabled, key: None }
    }

    #[test]
    fn menu_items_map_to_actions() {
        let sizes = vec![
            entry("Klein", MenuAction::SetSize(3.0), Some(false), true),
            entry("Mittel", MenuAction::SetSize(5.0), Some(true), true),
            entry("Groß", MenuAction::SetSize(7.0), Some(false), true),
        ];
        let entries = vec![
            entry("Neuer Clawd", MenuAction::AddPet, None, false),
            MenuEntry::Separator,
            entry("Gedankenblasen", MenuAction::ToggleBubbles, Some(true), true),
            MenuEntry::Submenu { title: "Größe".into(), children: sizes },
            entry("Clawd beenden", MenuAction::Quit, None, true),
        ];
        let (menu, actions) = build_menu(&entries);
        assert_eq!(unsafe { GetMenuItemCount(menu) }, 5);
        let (title, id, checked, grayed, _, _) = item(menu, 0);
        assert_eq!((title.as_str(), checked, grayed), ("Neuer Clawd", false, true));
        assert_eq!(actions[id as usize - 1], MenuAction::AddPet);
        assert!(item(menu, 1).4, "Trenner");
        let (title, id, checked, grayed, _, _) = item(menu, 2);
        assert_eq!((title.as_str(), checked, grayed), ("Gedankenblasen", true, false));
        assert_eq!(actions[id as usize - 1], MenuAction::ToggleBubbles);
        let (title, _, _, _, _, sub) = item(menu, 3);
        assert_eq!(title, "Größe");
        assert_eq!(unsafe { GetMenuItemCount(sub) }, 3);
        let (title, id, checked, _, _, _) = item(sub, 1);
        assert_eq!((title.as_str(), checked), ("Mittel", true));
        assert_eq!(actions[id as usize - 1], MenuAction::SetSize(5.0));
        let (title, id, ..) = item(menu, 4);
        assert_eq!(title, "Clawd beenden");
        assert_eq!(actions[id as usize - 1], MenuAction::Quit);
        assert_eq!(actions.len(), 6);
        unsafe { DestroyMenu(menu) };
    }

    #[test]
    fn tray_icon_from_canvas() {
        for px in [16, 24, 32] {
            let icon = icon(&tray(px)).expect("Symbol");
            let mut info: ICONINFO = unsafe { std::mem::zeroed() };
            assert_ne!(unsafe { GetIconInfo(icon, &mut info) }, 0);
            let mut bitmap: BITMAP = unsafe { std::mem::zeroed() };
            let size = size_of::<BITMAP>() as i32;
            assert_ne!(unsafe { GetObjectW(info.hbmColor, size, (&raw mut bitmap).cast()) }, 0);
            assert_eq!((bitmap.bmWidth, bitmap.bmHeight, bitmap.bmBitsPixel), (px as i32, px as i32, 32));
            unsafe {
                DeleteObject(info.hbmColor);
                DeleteObject(info.hbmMask);
                DestroyIcon(icon);
            }
        }
    }
}
