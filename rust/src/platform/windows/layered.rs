//! Ein geschichtetes Fenster („layered window“) mit eigenem Bildspeicher. Es zeigt ein Bild mit
//! Alphakanal, nimmt nie den Fokus (`WS_EX_NOACTIVATE`), steht weder in der Taskleiste noch in Alt-Tab
//! (`WS_EX_TOOLWINDOW`) und bleibt über anderen Fenstern (`WS_EX_TOPMOST`). Mit `WS_EX_TRANSPARENT`
//! gehen alle Klicks durch; durchsichtige Pixel lassen Klicks ohnehin durch.

use crate::app::PixelRect;
use crate::render::Canvas;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, HBITMAP, HDC, HGDIOBJ, RGBQUAD, ReleaseDC,
    SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GWL_EXSTYLE, GetWindowLongPtrW, IDC_ARROW, LoadCursorW, RegisterClassExW,
    SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WNDCLASSEXW, WNDPROC, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Text für Windows: UTF-16 mit abschließender Null.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// Meldet eine Fensterklasse an (ein zweites Mal ist kein Fehler) und gibt ihren Namen zurück.
pub fn register_class(name: &str, proc: WNDPROC) -> Result<Vec<u16>, String> {
    let class = wide(name);
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: proc,
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: unsafe { GetModuleHandleW(null()) },
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
        hIconSm: null_mut(),
    };
    if unsafe { RegisterClassExW(&wc) } == 0 && unsafe { GetLastError() } != ERROR_CLASS_ALREADY_EXISTS {
        return Err(format!("Die Fensterklasse {name} ließ sich nicht anlegen."));
    }
    Ok(class)
}

pub struct LayeredWindow {
    hwnd: HWND,
    dib: Option<Dib>,
    rect: PixelRect,
    shown: bool,
    click_through: bool,
}

impl LayeredWindow {
    /// Ein noch verstecktes Fenster der Klasse `class` (aus `register_class`).
    pub fn new(class: &[u16], click_through: bool) -> Result<Self, String> {
        let mut style = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST;
        if click_through {
            style |= WS_EX_TRANSPARENT;
        }
        let instance = unsafe { GetModuleHandleW(null()) };
        let hwnd = unsafe {
            CreateWindowExW(
                style,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err("Ein Fenster für Clawd ließ sich nicht anlegen.".to_string());
        }
        Ok(Self { hwnd, dib: None, rect: PixelRect::default(), shown: false, click_through })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Zeigt das Fenster bei `rect`, gemalt wie bei `paint`.
    pub fn show(&mut self, rect: PixelRect, image: Option<&Canvas>) {
        self.paint(rect, image);
        if !self.shown && self.dib.is_some() {
            unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
        }
    }

    /// Bringt Bild und Lage auf den Stand, ohne das Fenster zu zeigen oder zu verstecken. Mit `image` (so
    /// groß wie `rect`) wird neu gemalt, sonst nur verschoben; wechselt die Größe, gibt es einen neuen
    /// Bildspeicher und der alte wird freigegeben.
    pub fn paint(&mut self, rect: PixelRect, image: Option<&Canvas>) {
        if let Some(image) = image {
            let (w, h) = (image.width as i32, image.height as i32);
            if self.dib.as_ref().is_none_or(|d| d.width != w || d.height != h) {
                self.dib = None; // zuerst freigeben, dann neu anlegen
                self.dib = Dib::new(w, h);
            }
            if let Some(dib) = &mut self.dib {
                dib.fill(image);
                dib.present(self.hwnd, rect.x, rect.y);
            }
        } else if (rect.x, rect.y) != (self.rect.x, self.rect.y) {
            let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
            unsafe { SetWindowPos(self.hwnd, null_mut(), rect.x, rect.y, 0, 0, flags) };
        }
        self.rect = rect;
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.hwnd, SW_HIDE) };
            self.shown = false;
        }
    }

    /// Mit `on` gehen alle Klicks durch das Fenster hindurch.
    pub fn set_click_through(&mut self, on: bool) {
        if on == self.click_through {
            return;
        }
        let flag = WS_EX_TRANSPARENT as isize;
        let style = unsafe { GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) };
        unsafe { SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, if on { style | flag } else { style & !flag }) };
        self.click_through = on;
    }
}

impl Drop for LayeredWindow {
    fn drop(&mut self) {
        unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Ein 32-Bit-Bild (BGRA, vormultipliziert, von oben nach unten) samt Gerätekontext für
/// `UpdateLayeredWindow`.
struct Dib {
    dc: HDC,
    bitmap: HBITMAP,
    /// Was vor dem Bild im Gerätekontext stand; kommt vor dem Freigeben zurück.
    old: HGDIOBJ,
    bits: *mut u8,
    width: i32,
    height: i32,
}

impl Dib {
    fn new(width: i32, height: i32) -> Option<Self> {
        let screen = unsafe { GetDC(null_mut()) };
        let dc = unsafe { CreateCompatibleDC(screen) };
        unsafe { ReleaseDC(null_mut(), screen) };
        if dc.is_null() {
            return None;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // negativ: Zeilen von oben nach unten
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
        let mut bits = null_mut();
        let bitmap = unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        if bitmap.is_null() || bits.is_null() {
            unsafe { DeleteDC(dc) };
            return None;
        }
        let old = unsafe { SelectObject(dc, bitmap) };
        Some(Self { dc, bitmap, old, bits: bits.cast(), width, height })
    }

    /// Übernimmt das Bild: RGBA wird zu BGRA, beide vormultipliziert.
    fn fill(&mut self, canvas: &Canvas) {
        let len = (self.width * self.height * 4) as usize;
        debug_assert_eq!(canvas.pixels.len(), len);
        let dst = unsafe { std::slice::from_raw_parts_mut(self.bits, len) };
        for (d, s) in dst.as_chunks_mut::<4>().0.iter_mut().zip(canvas.pixels.as_chunks::<4>().0) {
            *d = [s[2], s[1], s[0], s[3]];
        }
    }

    /// Zeigt das Bild im Fenster an der Stelle (x, y) in Pixeln; Lage und Größe ändern sich mit.
    fn present(&self, hwnd: HWND, x: i32, y: i32) {
        let dst = POINT { x, y };
        let size = SIZE { cx: self.width, cy: self.height };
        let src = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe { UpdateLayeredWindow(hwnd, null_mut(), &dst, &size, self.dc, &src, 0, &blend, ULW_ALPHA) };
    }
}

impl Drop for Dib {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{DefWindowProcW, GetWindowRect, IsWindowVisible};

    fn window(click_through: bool) -> LayeredWindow {
        let class = register_class("ClawdTestLayered", Some(DefWindowProcW)).unwrap();
        LayeredWindow::new(&class, click_through).unwrap()
    }

    fn rect_of(w: &LayeredWindow) -> PixelRect {
        let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        assert_ne!(unsafe { GetWindowRect(w.hwnd(), &mut r) }, 0);
        PixelRect { x: r.left, y: r.top, w: (r.right - r.left) as u32, h: (r.bottom - r.top) as u32 }
    }

    fn transparent(w: &LayeredWindow) -> bool {
        let style = unsafe { GetWindowLongPtrW(w.hwnd(), GWL_EXSTYLE) };
        style & WS_EX_TRANSPARENT as isize != 0
    }

    #[test]
    fn layered_window_shows_and_moves() {
        let mut w = window(false);
        assert_eq!(unsafe { IsWindowVisible(w.hwnd()) }, 0, "erst versteckt");
        let first = PixelRect { x: 100, y: 120, w: 40, h: 30 };
        w.show(first, Some(&Canvas::new(40, 30)));
        assert_ne!(unsafe { IsWindowVisible(w.hwnd()) }, 0);
        assert_eq!(rect_of(&w), first);
        let moved = PixelRect { x: 230, y: 250, w: 40, h: 30 };
        w.show(moved, None);
        assert_eq!(rect_of(&w), moved);
        w.hide();
        assert_eq!(unsafe { IsWindowVisible(w.hwnd()) }, 0);
    }

    #[test]
    fn layered_window_resizes() {
        let mut w = window(true);
        w.show(PixelRect { x: 10, y: 10, w: 40, h: 30 }, Some(&Canvas::new(40, 30)));
        let larger = PixelRect { x: 12, y: 14, w: 66, h: 52 };
        w.show(larger, Some(&Canvas::new(66, 52)));
        assert_eq!(rect_of(&w), larger);
        let smaller = PixelRect { x: 12, y: 14, w: 20, h: 13 };
        w.show(smaller, Some(&Canvas::new(20, 13)));
        assert_eq!(rect_of(&w), smaller);
    }

    #[test]
    fn painting_a_hidden_window_keeps_it_hidden() {
        let mut w = window(true);
        let rect = PixelRect { x: 140, y: 160, w: 40, h: 30 };
        w.paint(rect, Some(&Canvas::new(40, 30)));
        assert_eq!(unsafe { IsWindowVisible(w.hwnd()) }, 0, "gemalt, aber versteckt");
        assert_eq!(rect_of(&w), rect);
        w.show(rect, None);
        assert_ne!(unsafe { IsWindowVisible(w.hwnd()) }, 0, "zeigt das zuletzt gemalte Bild");
        w.hide();
        let moved = PixelRect { x: 300, y: 320, w: 40, h: 30 };
        w.paint(moved, None);
        assert_eq!(unsafe { IsWindowVisible(w.hwnd()) }, 0, "verschoben, aber weiter versteckt");
        assert_eq!(rect_of(&w), moved);
    }

    #[test]
    fn click_through_flag_toggles() {
        let mut w = window(true);
        assert!(transparent(&w));
        w.set_click_through(false);
        assert!(!transparent(&w));
        w.set_click_through(true);
        assert!(transparent(&w));
    }
}
