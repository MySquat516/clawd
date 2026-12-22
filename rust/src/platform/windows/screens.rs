//! Bildschirme, helles oder dunkles Design und Leerlauf.
//!
//! Windows ordnet die Bildschirme in Gerätepixeln an. Der Kern rechnet in Punkten = Pixel geteilt durch
//! den Maßstab des Hauptbildschirms, für alle Bildschirme gleich: so bleibt der Raum durchgehend.

use crate::app::PixelRect;
use crate::core::geometry::{Rect, Screen};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForSystem, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::Shell::{
    QUERY_USER_NOTIFICATION_STATE, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
    SHQueryUserNotificationState,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetSystemMetrics, MONITORINFOF_PRIMARY, SM_CXSCREEN, SM_CYSCREEN, SPI_GETWORKAREA,
    SystemParametersInfoW,
};
use windows_sys::core::BOOL;

use super::layered::wide;

/// Alle Bildschirme in Punkten, der Hauptbildschirm zuerst, dazu der Maßstab (Pixel pro Punkt).
pub fn screens() -> (Vec<Screen>, f64) {
    let mut monitors: Vec<HMONITOR> = Vec::new();
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(collect), (&raw mut monitors) as LPARAM) };
    let mut infos: Vec<(HMONITOR, MONITORINFO)> = monitors
        .into_iter()
        .filter_map(|m| {
            let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
            info.cbSize = size_of::<MONITORINFO>() as u32;
            (unsafe { GetMonitorInfoW(m, &mut info) } != 0).then_some((m, info))
        })
        .collect();
    infos.sort_by_key(|(_, info)| info.dwFlags & MONITORINFOF_PRIMARY == 0); // der Hauptbildschirm vorne
    let dpi = infos.first().and_then(|&(m, _)| monitor_dpi(m)).unwrap_or_else(|| unsafe { GetDpiForSystem() });
    let scale = f64::from(dpi.max(1)) / 96.0;
    let points = |r: RECT| {
        let px = |v: i32| f64::from(v) / scale;
        Rect::new(px(r.left), px(r.top), px(r.right - r.left), px(r.bottom - r.top))
    };
    let mut screens: Vec<Screen> =
        infos.iter().map(|(_, info)| Screen { frame: points(info.rcMonitor), visible: points(info.rcWork) }).collect();
    if screens.is_empty() {
        screens.push(primary_fallback(&points));
    }
    (screens, scale)
}

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> BOOL {
    let monitors = unsafe { &mut *(data as *mut Vec<HMONITOR>) };
    monitors.push(monitor);
    1
}

fn monitor_dpi(monitor: HMONITOR) -> Option<u32> {
    let (mut x, mut y) = (0, 0);
    let ok = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut x, &mut y) } == 0;
    (ok && x > 0).then_some(x)
}

/// Wenn Windows keinen Bildschirm aufzählt: der Hauptbildschirm aus den Systemmaßen.
fn primary_fallback(points: &dyn Fn(RECT) -> Rect) -> Screen {
    let full = RECT { left: 0, top: 0, right: unsafe { GetSystemMetrics(SM_CXSCREEN) }, bottom: unsafe {
        GetSystemMetrics(SM_CYSCREEN)
    } };
    let mut work = full;
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } == 0 {
        work = full;
    }
    Screen { frame: points(full), visible: points(work) }
}

/// Dunkles Design für Apps (Einstellungen → Personalisierung → Farben)?
pub fn dark_mode() -> bool {
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
    let name = wide("AppsUseLightTheme");
    let mut value: u32 = 1;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut size,
        )
    };
    status == ERROR_SUCCESS && value == 0
}

/// Läuft vorne ein Programm im Vollbild (Video, Spiel, Präsentation), dann der Bildschirm, auf dem es
/// läuft, in Pixeln. Dort zeigt sich Clawd nicht, wie auf dem Mac, wo Vollbild-Apps einen eigenen Space
/// haben. Ob es Vollbild ist, entscheidet Windows selbst (wie beim Stummschalten von Mitteilungen).
pub fn fullscreen_monitor() -> Option<PixelRect> {
    let mut state = 0;
    if unsafe { SHQueryUserNotificationState(&mut state) } != 0 {
        return None;
    }
    fullscreen_area(state, unsafe { GetForegroundWindow() })
}

/// Der Bildschirm von `front`, wenn `state` ein Vollbild meldet; eine Store-App im Fenster zählt nicht.
fn fullscreen_area(state: QUERY_USER_NOTIFICATION_STATE, front: HWND) -> Option<PixelRect> {
    if front.is_null() || !matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE) {
        return None;
    }
    let monitor = unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONULL) };
    if monitor.is_null() {
        return None;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = size_of::<MONITORINFO>() as u32;
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then(|| {
        let r = info.rcMonitor;
        PixelRect { x: r.left, y: r.top, w: (r.right - r.left) as u32, h: (r.bottom - r.top) as u32 }
    })
}

/// Sekunden seit der letzten Eingabe mit Maus oder Tastatur.
pub fn idle_seconds() -> f64 {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return 0.0;
    }
    f64::from(unsafe { GetTickCount() }.wrapping_sub(info.dwTime)) / 1000.0
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn screens_have_the_primary_first() {
        let (screens, scale) = screens();
        assert!(!screens.is_empty());
        assert!((1.0..=5.0).contains(&scale), "Maßstab {scale}");
        let primary = screens[0];
        assert_eq!((primary.frame.x, primary.frame.y), (0.0, 0.0), "der Hauptbildschirm beginnt bei 0, 0");
        assert!(primary.frame.w > 0.0 && primary.frame.h > 0.0);
        let (f, v) = (primary.frame, primary.visible);
        assert!(v.x >= f.x && v.y >= f.y && v.right() <= f.right() && v.bottom() <= f.bottom(), "{v:?} in {f:?}");
    }

    #[test]
    fn fullscreen_area_is_the_monitor_in_front() {
        use crate::platform::windows::layered::{LayeredWindow, register_class};
        use windows_sys::Win32::UI::Shell::{QUNS_ACCEPTS_NOTIFICATIONS, QUNS_APP};
        use windows_sys::Win32::UI::WindowsAndMessaging::DefWindowProcW;
        let class = register_class("ClawdTestFullscreen", Some(DefWindowProcW)).unwrap();
        let mut window = LayeredWindow::new(&class, true).unwrap();
        window.paint(PixelRect { x: 100, y: 100, w: 40, h: 30 }, Some(&crate::render::Canvas::new(40, 30)));
        let front = window.hwnd();
        let primary = PixelRect {
            x: 0,
            y: 0,
            w: unsafe { GetSystemMetrics(SM_CXSCREEN) } as u32,
            h: unsafe { GetSystemMetrics(SM_CYSCREEN) } as u32,
        };
        for state in [QUNS_BUSY, QUNS_RUNNING_D3D_FULL_SCREEN, QUNS_PRESENTATION_MODE] {
            assert_eq!(fullscreen_area(state, front), Some(primary), "Zustand {state}");
        }
        assert_eq!(fullscreen_area(QUNS_ACCEPTS_NOTIFICATIONS, front), None);
        assert_eq!(fullscreen_area(QUNS_APP, front), None, "eine Store-App im Fenster ist kein Vollbild");
        assert_eq!(fullscreen_area(QUNS_BUSY, null_mut()), None);
        let _ = fullscreen_monitor(); // in der CI läuft nichts im Vollbild – nur kein Absturz
    }

    #[test]
    fn idle_is_known() {
        let idle = idle_seconds();
        assert!(idle.is_finite() && idle >= 0.0, "Leerlauf {idle}");
        let _ = dark_mode(); // fehlt der Wert, ist es hell – nur kein Absturz
    }
}
