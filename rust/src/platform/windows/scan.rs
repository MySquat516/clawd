//! Fremde Fenster für das Laufen auf Titelleisten, von vorne nach hinten und in Punkten (wie
//! `WindowScanner` der Mac-App). Was die Kanten sind, rechnet der Kern aus.

use crate::core::geometry::Rect;
use crate::core::ledges::WindowInfo;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetClassNameW, GetLayeredWindowAttributes, GetWindowLongPtrW, GetWindowRect,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, LWA_ALPHA, WS_EX_LAYERED, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};
use windows_sys::core::BOOL;

/// Schreibtisch und Taskleisten: keine Fenster zum Draufstehen und keine, die etwas verdecken.
const SHELL_CLASSES: [&str; 4] = ["Progman", "WorkerW", "Shell_TrayWnd", "Shell_SecondaryTrayWnd"];

/// Die sichtbaren Fenster von vorne nach hinten; `scale` Pixel pro Punkt.
pub fn visible_windows(scale: f64) -> Vec<WindowInfo> {
    let mut handles: Vec<HWND> = Vec::new();
    unsafe { EnumWindows(Some(collect), (&raw mut handles) as LPARAM) };
    let own = unsafe { GetCurrentProcessId() };
    handles.into_iter().filter_map(|hwnd| info(hwnd, own, scale)).collect()
}

unsafe extern "system" fn collect(hwnd: HWND, data: LPARAM) -> BOOL {
    let handles = unsafe { &mut *(data as *mut Vec<HWND>) };
    handles.push(hwnd);
    1
}

fn info(hwnd: HWND, own_process: u32, scale: f64) -> Option<WindowInfo> {
    if unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsIconic(hwnd) } != 0 || cloaked(hwnd) {
        return None;
    }
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) } as u32;
    // Durchklickbare Schichten (etwa Overlays von Spielen oder Aufnahmeprogrammen) verdecken nichts.
    if style & WS_EX_LAYERED != 0 && style & WS_EX_TRANSPARENT != 0 {
        return None;
    }
    if is_shell(hwnd) {
        return None;
    }
    let r = frame(hwnd)?;
    let px = |v: i32| f64::from(v) / scale;
    let rect = Rect::new(px(r.left), px(r.top), px(r.right - r.left), px(r.bottom - r.top));
    let mut process = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    Some(WindowInfo {
        id: hwnd as usize as u64,
        rect,
        layer: if style & WS_EX_TOPMOST != 0 { 3 } else { 0 },
        alpha: alpha(hwnd, style),
        own: process == own_process,
    })
}

/// Auf einem anderen virtuellen Desktop, von einer App versteckt oder noch nicht gezeichnet.
fn cloaked(hwnd: HWND) -> bool {
    let mut cloaked: u32 = 0;
    let size = size_of::<u32>() as u32;
    let ok = unsafe { DwmGetWindowAttribute(hwnd, DWMWA_CLOAKED as u32, (&raw mut cloaked).cast(), size) } == 0;
    ok && cloaked != 0
}

fn is_shell(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
    let class = String::from_utf16_lossy(&buf[..len.max(0) as usize]);
    SHELL_CLASSES.contains(&class.as_str())
}

/// Der sichtbare Rahmen ohne die unsichtbaren Ränder zum Ziehen; ohne DWM das ganze Fenster.
fn frame(hwnd: HWND) -> Option<RECT> {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let size = size_of::<RECT>() as u32;
    let attribute = DWMWA_EXTENDED_FRAME_BOUNDS as u32;
    if unsafe { DwmGetWindowAttribute(hwnd, attribute, (&raw mut r).cast(), size) } == 0 {
        return Some(r);
    }
    (unsafe { GetWindowRect(hwnd, &mut r) } != 0).then_some(r)
}

/// Deckkraft eines geschichteten Fensters mit fester Deckkraft, sonst 1.
fn alpha(hwnd: HWND, style: u32) -> f64 {
    if style & WS_EX_LAYERED == 0 {
        return 1.0;
    }
    let (mut alpha, mut flags) = (255u8, 0);
    let ok = unsafe { GetLayeredWindowAttributes(hwnd, null_mut(), &mut alpha, &mut flags) } != 0;
    if ok && flags & LWA_ALPHA != 0 { f64::from(alpha) / 255.0 } else { 1.0 }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::platform::windows::layered::{register_class, wide};
    use std::ptr::null;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, SW_MINIMIZE, SW_SHOWNOACTIVATE, SetLayeredWindowAttributes,
        ShowWindow, WINDOW_EX_STYLE, WS_OVERLAPPEDWINDOW, WS_POPUP,
    };

    /// Ein Testfenster, das beim Aufräumen verschwindet.
    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            unsafe { DestroyWindow(self.0) };
        }
    }

    fn window(ex: WINDOW_EX_STYLE, overlapped: bool, show: bool) -> TestWindow {
        unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
        let class = register_class("ClawdTestScan", Some(DefWindowProcW)).unwrap();
        let title = wide("Clawd-Test");
        let style = if overlapped { WS_OVERLAPPEDWINDOW } else { WS_POPUP };
        let hwnd = unsafe {
            CreateWindowExW(
                ex,
                class.as_ptr(),
                title.as_ptr(),
                style,
                200,
                220,
                400,
                300,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        assert!(!hwnd.is_null());
        if show {
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        }
        TestWindow(hwnd)
    }

    fn find(w: &TestWindow) -> Option<WindowInfo> {
        visible_windows(1.0).into_iter().find(|i| i.id == w.0 as usize as u64)
    }

    #[test]
    fn scan_sees_a_test_window() {
        let w = window(0, false, true);
        let info = find(&w).expect("das Testfenster wird gesehen");
        assert_eq!(info.rect, Rect::new(200.0, 220.0, 400.0, 300.0));
        assert!(info.own);
        assert_eq!(info.layer, 0);
        assert_eq!(info.alpha, 1.0);
        let half = visible_windows(2.0).into_iter().find(|i| i.id == w.0 as usize as u64).unwrap();
        assert_eq!(half.rect, Rect::new(100.0, 110.0, 200.0, 150.0), "in Punkten beim Maßstab 2");
    }

    #[test]
    fn topmost_is_layer_3() {
        let w = window(WS_EX_TOPMOST, false, true);
        assert_eq!(find(&w).expect("gesehen").layer, 3);
    }

    #[test]
    fn hidden_and_minimized_are_skipped() {
        let hidden = window(0, false, false);
        assert!(find(&hidden).is_none(), "versteckt");
        let minimized = window(0, true, true);
        assert!(find(&minimized).is_some(), "erst sichtbar");
        unsafe { ShowWindow(minimized.0, SW_MINIMIZE) };
        assert!(find(&minimized).is_none(), "minimiert");
    }

    #[test]
    fn layered_alpha_is_read() {
        let w = window(WS_EX_LAYERED, false, true);
        unsafe { SetLayeredWindowAttributes(w.0, 0, 128, LWA_ALPHA) };
        let alpha = find(&w).expect("gesehen").alpha;
        assert!((alpha - 128.0 / 255.0).abs() < 1e-9, "Deckkraft {alpha}");
        let through = window(WS_EX_LAYERED | WS_EX_TRANSPARENT, false, true);
        unsafe { SetLayeredWindowAttributes(through.0, 0, 255, LWA_ALPHA) };
        assert!(find(&through).is_none(), "durchklickbare Schichten verdecken nichts");
    }
}
