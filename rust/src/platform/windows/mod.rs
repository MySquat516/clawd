//! Windows: die ganze App. Ein unsichtbares Steuerfenster nimmt Nachrichten des Systems an; pro Clawd
//! zeigt ein Fenster die Figur und eines Blase und Effekte (siehe `layered`). Den Takt gibt ein
//! hochauflösender Zeitgeber, die Maus kommt über die Fenster der Figuren.
//! Koordinaten: Windows zählt wie der Kern y von oben, aber in Pixeln; der Kern rechnet in Punkten.

mod autostart;
mod layered;
mod pipe;
mod scan;
mod screens;
mod system;
mod tray;

use super::RunOptions;
use super::meter::Meter;
use super::pace::next_frame;
use crate::app::message::{self, Message};
use crate::app::selftest::SelfTest;
use crate::app::{App, Outcome, PetFrame, PixelRect, System, log};
use crate::core::claude::ClaudeEvent;
use crate::core::geometry::Point;
use crate::core::settings::Settings;
use crate::render;
use layered::{LayeredWindow, register_class, wide};
use tray::Tray;
use std::cell::{Cell, RefCell};
use std::ptr::{null, null_mut};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    FILETIME, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LRESULT, POINT, WAIT_OBJECT_0, WPARAM,
};
use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{
    POWERBROADCAST_SETTING, RegisterPowerSettingNotification, UnregisterPowerSettingNotification,
};
use windows_sys::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows_sys::Win32::System::WindowsProgramming::GetUserNameW;
use windows_sys::core::GUID;
use windows_sys::Win32::System::Threading::{
    CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CreateWaitableTimerExW, GetCurrentProcess, GetProcessTimes, INFINITE,
    SetWaitableTimer, TIMER_ALL_ACCESS,
};
use windows_sys::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
    KillTimer, MA_NOACTIVATE, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MSG, MWMO_INPUTAVAILABLE, MessageBoxW,
    MsgWaitForMultipleObjectsEx, PBT_POWERSETTINGCHANGE, PM_REMOVE, PeekMessageW, PostMessageW, PostQuitMessage,
    QS_ALLINPUT, RegisterWindowMessageW, SM_CXSMICON, SetTimer, TranslateMessage, WM_APP, WM_CAPTURECHANGED,
    WM_CLOSE, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
    WM_POWERBROADCAST, WM_QUIT, WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// Die Fenster eines Clawds: die Figur fängt Klicks, die Blase nie.
struct PetWindows {
    id: usize,
    body: LayeredWindow,
    bubble: LayeredWindow,
}

struct State {
    app: App,
    sys: Box<dyn System>,
    selftest: Option<SelfTest>,
    /// Die Fensterklasse für Figur und Blase.
    class: Vec<u16>,
    pets: Vec<PetWindows>,
    tray: Option<Tray>,
    /// Zeilen von `--hook` und von einem zweiten Start; fehlt im Selbsttest.
    pipe: Option<pipe::Server>,
    scale: f64,
    dark: bool,
    /// Wann Bildschirme und Design zuletzt nachgesehen wurden (Sekunden seit `clock`).
    screens_checked: f64,
    clock: Instant,
    /// Sekunden seit `clock` beim letzten Bild.
    last: f64,
    mouse: Point,
    idle: f64,
    idle_checked: f64,
    /// Der Bildschirm, auf dem vorne ein Programm im Vollbild läuft: Dort versteckt sich Clawd.
    fullscreen: Option<PixelRect>,
    meter: Meter,
    seconds: Option<f64>,
    /// Für `--debug`: Fensterabfragen, ihre Dauer und wann das Protokoll sie wieder nennt.
    scans: (u32, f64, f64),
}

enum Tick {
    Go(f64),
    End(Result<(), String>),
}

/// So oft werden Bildschirme, Maßstab und Design nachgesehen, auch ohne Nachricht vom System.
const SCREEN_CHECK: f64 = 2.0;
/// Rechtsklick auf einen Clawd: `wparam` ist seine Kennung. Geht ans Steuerfenster, damit das Menü
/// außerhalb jeder Ausleihe des Zustands aufgeht.
const WM_PET_MENU: u32 = WM_APP + 2;
/// Hält den Takt am Laufen, solange ein Menü oder eine Meldung offen ist (die haben eigene Schleifen).
const MENU_TIMER: usize = 1;

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// Windows meldet geänderte Bildschirme, Skalierung, Arbeitsbereich oder Design.
    static SCREENS_CHANGED: Cell<bool> = const { Cell::new(false) };
    /// Alle Bildschirme sind aus: Der Takt ruht.
    static DISPLAY_OFF: Cell<bool> = const { Cell::new(false) };
    static CONTROL: Cell<HWND> = const { Cell::new(null_mut()) };
    /// Der Explorer ist (neu) gestartet: Das Tray-Symbol muss neu angemeldet werden.
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
}

pub fn run(opts: RunOptions) -> Result<(), String> {
    if opts.debug {
        log::enable();
    }
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let control = create_control()?;
    CONTROL.set(control);
    let pipe = if opts.selftest {
        None
    } else {
        match pipe::Server::start(&pipe_name(), control) {
            Ok(server) => Some(server),
            Err(pipe::StartError::Busy) => {
                // Clawd läuft schon: Es soll alle Clawds zum Mauszeiger rufen, dieser Start endet hier.
                log::line("Clawd läuft schon, ich rufe alle zum Mauszeiger.");
                pipe::send(&pipe_name(), &Message::Call.line());
                unsafe { DestroyWindow(control) };
                return Ok(());
            }
            Err(pipe::StartError::Failed(e)) => {
                log::line(&e);
                None
            }
        }
    };
    let (screens, scale) = screens::screens();
    log::line(&format!("clawd: {} Bildschirm(e), Maßstab {scale}, {:?}", screens.len(), screens));
    let (settings, mut sys): (Settings, Box<dyn System>) = if opts.selftest {
        (Settings::default(), Box::new(SelfTest::system()))
    } else {
        let mut sys = system::WinSystem::new();
        sys.refresh_autostart();
        (sys.load_settings(), Box::new(sys))
    };
    let dark = screens::dark_mode();
    let app = App::new(settings, screens, scale, dark, seed(), sys.as_mut());
    let class = register_class("ClawdPet", Some(pet_proc))?;
    TASKBAR_CREATED.set(unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) });
    let tray = tray::icon(&render::icon::tray(tray_px(scale))).map(|icon| Tray::add(control, icon));
    let display = unsafe {
        RegisterPowerSettingNotification(control, &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE)
    };

    let timer = [CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, 0]
        .into_iter()
        .map(|flags| unsafe { CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS) })
        .find(|t| !t.is_null())
        .ok_or("Der Zeitgeber ließ sich nicht anlegen.")?;
    let clock = Instant::now();
    STATE.with(|cell| {
        *cell.borrow_mut() = Some(State {
            app,
            sys,
            selftest: opts.selftest.then(SelfTest::new),
            class,
            pets: Vec::new(),
            tray,
            pipe,
            scale,
            dark,
            screens_checked: 0.0,
            clock,
            last: 0.0,
            mouse: cursor(scale).unwrap_or_default(),
            idle: 0.0,
            idle_checked: f64::NEG_INFINITY,
            fullscreen: None,
            meter: Meter::new(clock),
            seconds: opts.seconds,
            scans: (0, 0.0, 0.0),
        })
    });
    let result = pump(timer, clock, opts.rests_while_screens_off());
    // Erst den Zustand herausnehmen, dann die Fenster schließen: Das Schließen schickt selbst Nachrichten.
    let state = STATE.with(|cell| cell.borrow_mut().take());
    drop(state);
    if display != 0 {
        unsafe { UnregisterPowerSettingNotification(display) };
    }
    unsafe { DestroyWindow(control) };
    result
}

/// Die Nachrichtenschleife: wartet auf den Zeitgeber und auf Nachrichten zugleich. Der einfache SetTimer
/// läuft im 15,625-ms-Raster (21 statt 30 Bilder/s); ältere Windows ohne hochauflösenden Zeitgeber
/// bekommen einen gewöhnlichen. Mit `rest` ruht der Takt, solange alle Bildschirme aus sind.
fn pump(timer: HANDLE, clock: Instant, rest: bool) -> Result<(), String> {
    let mut target = 0.0;
    arm(timer, &clock, &mut target, 30.0);
    let mut armed = true;
    let mut msg: MSG = unsafe { std::mem::zeroed() };
    loop {
        let woke = unsafe { MsgWaitForMultipleObjectsEx(1, &timer, INFINITE, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
        if woke == WAIT_OBJECT_0 {
            match tick() {
                Tick::Go(_) if rest && DISPLAY_OFF.get() => {
                    armed = false;
                    log::line("Pause (Bildschirme aus)");
                }
                Tick::Go(fps) => arm(timer, &clock, &mut target, fps),
                Tick::End(result) => return result,
            }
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
            if !armed && !DISPLAY_OFF.get() {
                with_state(State::resume);
                target = clock.elapsed().as_secs_f64();
                arm(timer, &clock, &mut target, 30.0);
                armed = true;
                log::line("weiter (Bildschirme an)");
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

fn tick() -> Tick {
    STATE.with(|cell| {
        // Ist der Zustand gerade anderweitig in Arbeit, wird dieses Bild ausgelassen.
        let Ok(mut guard) = cell.try_borrow_mut() else { return Tick::Go(30.0) };
        match guard.as_mut() {
            Some(state) => state.tick(),
            None => Tick::End(Ok(())),
        }
    })
}

/// Für Fensternachrichten: an den Zustand, wenn er gerade frei ist.
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

impl State {
    /// Sekunden seit dem Start, für die App (mit dem Uhrversatz des Selbsttests).
    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset)
    }

    fn tick(&mut self) -> Tick {
        let instant = Instant::now();
        let real = instant.duration_since(self.clock).as_secs_f64();
        let dt = real - self.last;
        self.last = real;
        self.meter.frame(instant, cpu_seconds);
        let now = real + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset);
        if real - self.idle_checked >= 1.0 {
            self.idle = screens::idle_seconds();
            self.idle_checked = real;
            let fullscreen = screens::fullscreen_monitor();
            if fullscreen != self.fullscreen {
                log::line(&format!("Vollbild vorne: {fullscreen:?}"));
                self.fullscreen = fullscreen;
            }
        }
        // Der Selbsttest darf nicht von der Kaffeepause abhängen.
        let idle = self.selftest.as_ref().map_or(self.idle, SelfTest::idle);
        if SCREENS_CHANGED.take() || real - self.screens_checked >= SCREEN_CHECK {
            self.screens_checked = real;
            self.check_screens(now);
        }
        if let Some(mouse) = cursor(self.scale) {
            self.mouse = mouse;
        }
        self.drain_pipe(now);
        if self.app.scan_due(now) {
            let started = Instant::now();
            self.app.set_windows(&scan::visible_windows(self.scale), now);
            self.trace_scan(started.elapsed().as_secs_f64(), now);
        }
        let frame = self.app.frame(now, dt, self.mouse, idle);
        self.show(frame.pets);

        if let Some(test) = &mut self.selftest
            && let Some(failures) = test.poll(&mut self.app, self.sys.as_mut(), real)
        {
            return Tick::End(match failures {
                0 => Ok(()),
                n => Err(format!("Der Selbsttest fand {n} Fehler.")),
            });
        }
        if self.seconds.is_some_and(|limit| self.meter.elapsed(instant) >= limit) {
            println!("{}", self.meter.report(Instant::now(), cpu_seconds()));
            return Tick::End(Ok(()));
        }
        Tick::Go(frame.fps)
    }

    /// Wie die Mac-App: alle 10 s Zahl und mittlere Dauer der Fensterabfragen ins Protokoll.
    fn trace_scan(&mut self, took: f64, now: f64) {
        let (count, total, next) = &mut self.scans;
        *count += 1;
        *total += took;
        if log::enabled() && now >= *next {
            log::line(&format!("window scans: {count}, avg {:.2} ms", *total / f64::from(*count) * 1000.0));
            *next = now + 10.0;
        }
    }

    /// Neue Bildschirme, neuer Maßstab oder neues Design: an die App weitergeben.
    fn check_screens(&mut self, now: f64) {
        let (screens, scale) = screens::screens();
        if scale != self.scale || screens.as_slice() != self.app.world().screens() {
            log::line(&format!("Bildschirme: Maßstab {scale}, {screens:?}"));
            if scale != self.scale
                && let Some(tray) = &mut self.tray
                && let Some(icon) = tray::icon(&render::icon::tray(tray_px(scale)))
            {
                tray.set_icon(icon);
            }
            self.scale = scale;
            self.app.set_screens(screens, scale, now);
        }
        let dark = screens::dark_mode();
        if dark != self.dark {
            self.dark = dark;
            self.app.set_dark(dark);
        }
    }

    /// Was über die Pipe kam: Claudes Schritte und „call“ von einem zweiten Start.
    fn drain_pipe(&mut self, now: f64) {
        let Some(pipe) = &self.pipe else { return };
        for line in pipe.drain() {
            match Message::parse(&line) {
                Some(msg) => {
                    log::line(&format!("Nachricht: {line}"));
                    self.app.message(msg, now);
                }
                None => log::line("Nachricht ohne Sinn, übergangen"),
            }
        }
    }

    /// Nach der Pause: Die Zeit dazwischen zählt nicht als ein langes Bild.
    fn resume(&mut self) {
        self.last = self.clock.elapsed().as_secs_f64();
    }

    /// Bringt die Fenster auf den Stand des Bildes: neue Clawds bekommen Fenster, fortgeschickte verlieren sie.
    fn show(&mut self, frames: Vec<PetFrame>) {
        self.pets.retain(|p| frames.iter().any(|f| f.id == p.id));
        for f in frames {
            let index = match self.pets.iter().position(|p| p.id == f.id) {
                Some(i) => i,
                None => match self.open(f.id) {
                    Ok(windows) => {
                        self.pets.push(windows);
                        self.pets.len() - 1
                    }
                    Err(e) => {
                        log::line(&e);
                        continue;
                    }
                },
            };
            let pet = &mut self.pets[index];
            if self.fullscreen.is_some_and(|screen| screen.holds_center_of(&f.body)) {
                // Versteckt, aber auf dem Stand: Nach dem Vollbild zeigt er gleich das richtige Bild.
                pet.body.paint(f.body, f.body_image.as_ref());
                pet.body.hide();
                if let Some(overlay) = &f.overlay {
                    pet.bubble.paint(overlay.rect, overlay.image.as_ref());
                }
                pet.bubble.hide();
                continue;
            }
            pet.body.show(f.body, f.body_image.as_ref());
            pet.body.set_click_through(!f.catching);
            match &f.overlay {
                Some(overlay) => pet.bubble.show(overlay.rect, overlay.image.as_ref()),
                None => pet.bubble.hide(),
            }
        }
    }

    fn open(&self, id: usize) -> Result<PetWindows, String> {
        let body = LayeredWindow::new(&self.class, true)?;
        let bubble = LayeredWindow::new(&self.class, true)?;
        Ok(PetWindows { id, body, bubble })
    }

    /// Der Clawd, dessen Figur in `hwnd` steht.
    fn pet_at(&self, hwnd: HWND) -> Option<usize> {
        self.pets.iter().find(|p| p.body.hwnd() == hwnd).map(|p| p.id)
    }

    /// Links gedrückt auf einer Figur; `true`, wenn die Maus jetzt gefangen werden soll.
    fn press(&mut self, hwnd: HWND) -> bool {
        let Some(id) = self.pet_at(hwnd) else { return false };
        if let Some(mouse) = cursor(self.scale) {
            self.mouse = mouse;
        }
        let now = self.now();
        self.app.press(id, now, self.mouse);
        true
    }

    fn drag(&mut self, hwnd: HWND) {
        if let (Some(id), Some(mouse)) = (self.pet_at(hwnd), cursor(self.scale)) {
            self.mouse = mouse;
            let now = self.now();
            self.app.drag(id, now, mouse);
        }
    }

    fn release(&mut self, hwnd: HWND) {
        if let Some(id) = self.pet_at(hwnd) {
            let now = self.now();
            self.app.release(id, now);
        }
    }
}

unsafe extern "system" fn pet_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Ein Klick auf Clawd darf die App im Vordergrund nicht ablösen.
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN => {
            // Außerhalb des Zustands: SetCapture schickt selbst Nachrichten an das Fenster.
            if with_state(|s| s.press(hwnd)) == Some(true) {
                unsafe { SetCapture(hwnd) };
            }
            0
        }
        WM_MOUSEMOVE => {
            if unsafe { GetCapture() } == hwnd {
                with_state(|s| s.drag(hwnd));
            }
            0
        }
        WM_LBUTTONUP => {
            with_state(|s| s.release(hwnd));
            if unsafe { GetCapture() } == hwnd {
                unsafe { ReleaseCapture() };
            }
            0
        }
        // Die Maus ging verloren (etwa durch Alt+Tab): loslassen.
        WM_CAPTURECHANGED => {
            with_state(|s| s.release(hwnd));
            0
        }
        WM_RBUTTONUP => {
            if let Some(Some(id)) = with_state(|s| s.pet_at(hwnd)) {
                unsafe { PostMessageW(CONTROL.get(), WM_PET_MENU, id, 0) };
            }
            0
        }
        WM_CLOSE => {
            unsafe { PostQuitMessage(0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Das unsichtbare Steuerfenster: ein gewöhnliches Fenster ganz oben, damit es auch Rundrufe des Systems
/// bekommt (anders als ein reines Nachrichtenfenster).
fn create_control() -> Result<HWND, String> {
    let class = register_class("ClawdControl", Some(control_proc))?;
    let title = layered::wide("Clawd");
    let instance = unsafe { GetModuleHandleW(null()) };
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        )
    };
    if hwnd.is_null() {
        return Err("Das Steuerfenster ließ sich nicht anlegen.".to_string());
    }
    Ok(hwnd)
}

unsafe extern "system" fn control_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        // Etwa `taskkill` ohne /F: sauber enden.
        WM_CLOSE => {
            unsafe { PostQuitMessage(0) };
            0
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            SCREENS_CHANGED.set(true);
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        tray::WM_TRAY => {
            let event = lparam as u32 & 0xffff;
            if event == WM_LBUTTONUP || event == WM_RBUTTONUP {
                open_menu(hwnd, None);
            }
            0
        }
        WM_PET_MENU => {
            open_menu(hwnd, Some(wparam));
            0
        }
        pipe::WM_PIPE => {
            with_state(|s| {
                let now = s.now();
                s.drain_pipe(now);
            });
            0
        }
        WM_TIMER if wparam == MENU_TIMER => {
            tick();
            0
        }
        _ if msg != 0 && msg == TASKBAR_CREATED.get() => {
            with_state(|s| s.tray.as_ref().map(Tray::show));
            0
        }
        WM_POWERBROADCAST if wparam == PBT_POWERSETTINGCHANGE as WPARAM && lparam != 0 => {
            let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
            if same_guid(&setting.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) && setting.DataLength >= 1 {
                // 0 aus, 1 an, 2 gedimmt
                DISPLAY_OFF.set(setting.Data[0] == 0);
            }
            1
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Zeigt das Menü der Leiste (`None`) oder eines Clawds beim Mauszeiger und führt die Wahl aus.
/// Läuft außerhalb jeder Ausleihe des Zustands: Menü und Meldung haben eigene Nachrichtenschleifen, in
/// denen der Takt über `MENU_TIMER` weiterläuft.
fn open_menu(control: HWND, for_pet: Option<usize>) {
    let Some(entries) = with_state(|s| s.app.menu(for_pet, s.sys.as_mut())) else { return };
    let mut at = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut at);
        SetTimer(control, MENU_TIMER, 15, None);
    }
    if let Some(action) = tray::show_menu(control, &entries, at) {
        let outcome = with_state(|s| {
            let now = s.now();
            s.app.choose(action, now, s.sys.as_mut())
        });
        match outcome {
            Some(Outcome::Quit) => unsafe { PostQuitMessage(0) },
            Some(Outcome::Failed(text)) => {
                let (text, title) = (wide(&text), wide("Clawd"));
                let flags = MB_OK | MB_ICONWARNING | MB_SETFOREGROUND;
                unsafe { MessageBoxW(control, text.as_ptr(), title.as_ptr(), flags) };
            }
            _ => {}
        }
    }
    unsafe { KillTimer(control, MENU_TIMER) };
}

/// `--claude-hooks`: ein- oder austragen (`Some`) oder nur nachsehen; gibt die Zeile wie die Mac-App zurück.
pub fn claude_hooks(change: Option<bool>) -> Result<String, String> {
    let mut sys = system::WinSystem::new();
    if let Some(on) = change {
        sys.set_hooks(on)?;
    }
    let events = sys.hook_events();
    Ok(if events.is_empty() {
        "Claude-Code-Hooks: aus".to_string()
    } else {
        format!("Claude-Code-Hooks: an ({} Ereignisse: {})", events.len(), events.join(", "))
    })
}

/// `--hook`: Claude Codes Eingabe als eine Zeile an das laufende Clawd. Still, auch wenn keins läuft.
pub fn forward_hook(input: &str) {
    let Ok(json) = serde_json::from_str(input) else { return };
    if let Some(event) = ClaudeEvent::from_hook_json(&json) {
        pipe::send(&pipe_name(), &Message::Claude(event).line());
    }
}

/// Aus einer Konsole gestartet: Ausgaben dorthin (ein Fensterprogramm hat sonst keine). Umgeleitete
/// Ausgaben bleiben, wie sie sind.
pub fn attach_console() {
    let out = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) };
    if out.is_null() || out == INVALID_HANDLE_VALUE {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
}

/// Eine Meldung für Menschen, wenn keine Konsole zuhört (etwa beim Start aus dem Explorer).
pub fn alert(text: &str) {
    let (text, title) = (wide(text), wide("Clawd"));
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
}

/// Die Pipe dieses Benutzers.
fn pipe_name() -> String {
    let mut buf = [0u16; 257];
    let mut len = buf.len() as u32;
    let user = if unsafe { GetUserNameW(buf.as_mut_ptr(), &mut len) } != 0 {
        String::from_utf16_lossy(&buf[..(len as usize).saturating_sub(1)]) // ohne die abschließende Null
    } else {
        std::env::var("USERNAME").unwrap_or_default()
    };
    message::pipe_name(&user)
}

/// Kantenlänge des Tray-Symbols in Pixeln beim Maßstab des Hauptbildschirms.
fn tray_px(scale: f64) -> u32 {
    let px = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, (scale * 96.0).round() as u32) };
    u32::try_from(px).ok().filter(|&p| p > 0).unwrap_or(16)
}

fn same_guid(a: &GUID, b: &GUID) -> bool {
    (a.data1, a.data2, a.data3, a.data4) == (b.data1, b.data2, b.data3, b.data4)
}

/// Der Mauszeiger in Punkten.
fn cursor(scale: f64) -> Option<Point> {
    let mut p = POINT { x: 0, y: 0 };
    (unsafe { GetCursorPos(&mut p) } != 0).then(|| Point::new(f64::from(p.x) / scale, f64::from(p.y) / scale))
}

/// Ein Startwert für den Zufall: jedes Mal anders.
fn seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    nanos ^ u64::from(std::process::id()).rotate_left(32)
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
