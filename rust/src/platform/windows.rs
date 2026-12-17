//! Windows: ein geschichtetes Fenster („layered window“), das Clawd mit Alphakanal zeigt und mit
//! ihm wandert.
//!
//! Es nimmt nie den Fokus (`WS_EX_NOACTIVATE`), steht weder in der Taskleiste noch in Alt-Tab
//! (`WS_EX_TOOLWINDOW`), bleibt über anderen Fenstern (`WS_EX_TOPMOST`) und lässt Klicks durch,
//! solange der Mauszeiger nicht auf Clawd steht (`WS_EX_TRANSPARENT` wird umgeschaltet).
//! Koordinaten: Windows zählt wie der Kern y von oben, aber in Pixeln; der Kern rechnet in Punkten.

use super::meter::Meter;
use super::pace::next_frame;
use crate::core::art::{CANVAS_H, CANVAS_W, Pose};
use crate::core::probe::{Area, ProbeApp, unit_px};
use crate::render::Canvas;
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::time::Instant;
use windows_sys::Win32::Foundation::{
    FILETIME, HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION, CreateCompatibleDC,
    CreateDIBSection, DIB_RGB_COLORS, GetDC, HDC, RGBQUAD, ReleaseDC, SelectObject,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentProcess, GetProcessTimes, INFINITE,
    SetWaitableTimer, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GWL_EXSTYLE, GetCursorPos, GetSystemMetrics,
    GetWindowLongPtrW, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx,
    PM_REMOVE, PeekMessageW, PostQuitMessage, QS_ALLINPUT, RegisterClassExW, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, SystemParametersInfoW, TranslateMessage, ULW_ALPHA, UpdateLayeredWindow, WM_DESTROY,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE, WM_QUIT, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

/// Größe „Mittel“ der Mac-App: 5 Punkte pro Rastereinheit.
const UNIT: f64 = 5.0;

struct Win {
    hwnd: HWND,
    app: ProbeApp,
    scale: f64,
    unit_px: u32,
    meter: Meter,
    last: Instant,
    seconds: Option<f64>,
    /// Arbeitsbereich, höchstens alle 0,5 s neu abgefragt.
    area: Area,
    area_checked: Instant,
    /// Die zuletzt gemalte Pose: neu gemalt wird nur, wenn sie sich ändert.
    drawn: Option<Pose>,
    click_through: bool,
    dib: Dib,
}

/// Ein 32-Bit-Bild (BGRA, vormultipliziert, von oben nach unten) samt Gerätekontext für
/// `UpdateLayeredWindow`.
struct Dib {
    dc: HDC,
    bits: *mut u8,
    width: i32,
    height: i32,
}

thread_local! {
    static STATE: RefCell<Option<Win>> = const { RefCell::new(None) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn run_probe(seconds: Option<f64>) -> Result<(), String> {
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let scale = f64::from(unsafe { GetDpiForSystem() }) / 96.0;
    let upx = unit_px(UNIT, scale);
    let unit = f64::from(upx) / scale;
    let area = work_area(scale);
    let app = ProbeApp::new(unit, area);

    let instance = unsafe { GetModuleHandleW(null()) };
    let class = wide("ClawdProbe");
    let wc = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(wndproc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: instance,
        hIcon: null_mut(),
        hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
        hbrBackground: null_mut(),
        lpszMenuName: null(),
        lpszClassName: class.as_ptr(),
        hIconSm: null_mut(),
    };
    if unsafe { RegisterClassExW(&wc) } == 0 {
        return Err("Die Fensterklasse ließ sich nicht anlegen.".to_string());
    }
    let (w, h) = ((CANVAS_W as u32 * upx) as i32, (CANVAS_H as u32 * upx) as i32);
    let title = wide("Clawd");
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TRANSPARENT,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            w,
            h,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err("Das Fenster ließ sich nicht anlegen.".to_string());
    }
    let dib = Dib::new(w, h).ok_or("Der Bildspeicher ließ sich nicht anlegen.")?;

    let now = Instant::now();
    STATE.with(|cell| {
        *cell.borrow_mut() = Some(Win {
            hwnd,
            app,
            scale,
            unit_px: upx,
            meter: Meter::new(now),
            last: now,
            seconds,
            area,
            area_checked: now,
            drawn: None,
            click_through: true,
            dib,
        })
    });
    let mut fps = tick(hwnd);
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };

    // Der einfache SetTimer läuft im 15,625-ms-Raster (21 statt 30 Bilder/s). Deshalb wartet die
    // Schleife auf einen hochauflösenden Zeitgeber und auf Nachrichten zugleich; ältere Windows-
    // Versionen ohne hochauflösenden Zeitgeber bekommen einen gewöhnlichen.
    let timer = [CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, 0]
        .into_iter()
        .map(|flags| unsafe { CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS) })
        .find(|t| !t.is_null())
        .ok_or("Der Zeitgeber ließ sich nicht anlegen.")?;
    let clock = Instant::now();
    let mut target = 0.0;
    arm(timer, &clock, &mut target, fps);
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let woke = unsafe { MsgWaitForMultipleObjectsEx(1, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if woke == WAIT_OBJECT_0 {
            fps = tick(hwnd);
            arm(timer, &clock, &mut target, fps);
        } else if woke == WAIT_OBJECT_0 + 1 {
            while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        } else {
            return Err("Das Warten auf den nächsten Takt ist fehlgeschlagen.".to_string());
        }
    }
}

/// Stellt den Zeitgeber auf das nächste Bild, gerechnet vom letzten Soll (`target`, Sekunden seit `clock`).
fn arm(timer: HANDLE, clock: &Instant, target: &mut f64, fps: f64) {
    let (next, due) = next_frame(*target, clock.elapsed().as_secs_f64(), fps);
    *target = next;
    unsafe { SetWaitableTimer(timer, &due, 0, None, null(), 0) };
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Ein Klick auf Clawd darf die App im Vordergrund nicht ablösen.
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN | WM_MOUSEMOVE | WM_LBUTTONUP => {
            mouse(hwnd, msg);
            0
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

fn to_px(v: f64, scale: f64) -> i32 {
    (v * scale).round() as i32
}

/// Ein Bild: bewegt Clawd, malt bei Bedarf neu und gibt zurück, wie viele Bilder pro Sekunde er braucht.
fn tick(hwnd: HWND) -> f64 {
    STATE.with(|cell| {
        // Ist der Zustand gerade anderweitig in Arbeit, wird dieses Bild ausgelassen.
        let Ok(mut guard) = cell.try_borrow_mut() else { return 30.0 };
        let Some(s) = guard.as_mut() else { return 30.0 };
        debug_assert_eq!(s.hwnd, hwnd);
        let now = Instant::now();
        let dt = now.duration_since(s.last).as_secs_f64();
        s.last = now;
        s.meter.frame(now, cpu_seconds);

        if now.duration_since(s.area_checked).as_secs_f64() >= 0.5 {
            s.area = work_area(s.scale);
            s.area_checked = now;
        }
        let placement = s.app.tick(dt, s.area);
        let (x, y) = (to_px(placement.left, s.scale), to_px(placement.top, s.scale));
        if s.drawn != Some(placement.pose) {
            let mut canvas = Canvas::new(s.dib.width as u32, s.dib.height as u32);
            canvas.draw_pose(&placement.pose, s.unit_px, 0.0, 0.0);
            s.dib.fill(&canvas);
            s.dib.present(hwnd, x, y);
            s.drawn = Some(placement.pose);
        } else {
            unsafe { SetWindowPos(hwnd, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }

        // Klicks nur fangen, solange der Mauszeiger auf Clawd steht (oder er gerade gehalten wird).
        let mut p = POINT { x: 0, y: 0 };
        let over = unsafe { GetCursorPos(&mut p) } != 0
            && s.app.hits(f64::from(p.x) / s.scale, f64::from(p.y) / s.scale);
        let through = !(over || s.app.is_pressed());
        if through != s.click_through {
            set_click_through(hwnd, through);
            s.click_through = through;
        }

        if s.seconds.is_some_and(|limit| s.meter.elapsed(now) >= limit) {
            println!("{}", s.meter.report(Instant::now(), cpu_seconds()));
            std::process::exit(0);
        }
        s.app.desired_fps()
    })
}

/// Gibt Mausereignisse in Clawds Fenster an den Kern weiter (in Bildschirm-Punkten).
fn mouse(hwnd: HWND, msg: u32) {
    let mut p = POINT { x: 0, y: 0 };
    if unsafe { GetCursorPos(&mut p) } == 0 {
        return;
    }
    let grabbed = STATE.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else { return None };
        let s = guard.as_mut()?;
        let (x, y) = (f64::from(p.x) / s.scale, f64::from(p.y) / s.scale);
        let now = s.meter.elapsed(Instant::now());
        match msg {
            WM_LBUTTONDOWN => Some(s.app.mouse_down(now, x, y)),
            WM_MOUSEMOVE => {
                s.app.mouse_drag(now, x, y);
                None
            }
            _ => {
                s.app.mouse_up(now, x, y);
                Some(false)
            }
        }
    });
    // Außerhalb des Zustands: diese Aufrufe schicken selbst Nachrichten an das Fenster.
    match grabbed {
        Some(true) => unsafe {
            SetCapture(hwnd);
        },
        Some(false) if msg == WM_LBUTTONUP => unsafe {
            ReleaseCapture();
        },
        _ => {}
    }
}

fn set_click_through(hwnd: HWND, on: bool) {
    let flag = WS_EX_TRANSPARENT as isize;
    let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
    let wanted = if on { style | flag } else { style & !flag };
    if wanted != style {
        unsafe { SetWindowLongPtrW(hwnd, GWL_EXSTYLE, wanted) };
    }
}

/// Der Arbeitsbereich des Hauptbildschirms ohne Taskleiste, in Punkten.
fn work_area(scale: f64) -> Area {
    let mut r = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let ok = unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut r).cast(), 0) } != 0;
    if !ok {
        r = RECT { left: 0, top: 0, right: unsafe { GetSystemMetrics(SM_CXSCREEN) }, bottom: unsafe {
            GetSystemMetrics(SM_CYSCREEN)
        } };
    }
    Area {
        x: f64::from(r.left) / scale,
        y: f64::from(r.top) / scale,
        w: f64::from(r.right - r.left) / scale,
        h: f64::from(r.bottom - r.top) / scale,
    }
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
            return None;
        }
        unsafe { SelectObject(dc, bitmap) };
        Some(Self { dc, bits: bits.cast(), width, height })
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

    /// Zeigt das Bild im Fenster an der Stelle (x, y) in Pixeln.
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

/// Bisher verbrauchte Rechenzeit dieses Programms in Sekunden.
fn cpu_seconds() -> f64 {
    let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    let ok =
        unsafe { GetProcessTimes(GetCurrentProcess(), &mut created, &mut exited, &mut kernel, &mut user) } != 0;
    if !ok {
        return 0.0;
    }
    let secs = |t: FILETIME| ((u64::from(t.dwHighDateTime) << 32) | u64::from(t.dwLowDateTime)) as f64 / 1e7;
    secs(kernel) + secs(user)
}
