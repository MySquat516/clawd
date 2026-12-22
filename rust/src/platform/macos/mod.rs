//! macOS: die ganze App. Pro Clawd zeigt ein Panel die Figur und eines Blase und Effekte (siehe `panel`).
//! Den Takt gibt ein `NSTimer`, der auch weiterläuft, während ein Menü offen ist. Alles läuft im
//! Haupt-Thread.
//! Koordinaten: AppKit zählt y von unten, der Kern von oben (siehe `screens`).

mod panel;
mod scan;
mod screens;

use super::RunOptions;
use super::meter::Meter;
use crate::app::selftest::SelfTest;
use crate::app::{App, DrySystem, PetFrame, System, log};
use crate::core::geometry::Point;
use crate::core::settings::Settings;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDidChangeScreenParametersNotification, NSCursor,
    NSEvent, NSEventModifierFlags, NSEventType, NSView, NSWorkspace, NSWorkspaceActiveSpaceDidChangeNotification,
    NSWorkspaceScreensDidSleepNotification, NSWorkspaceScreensDidWakeNotification,
};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName, NSObject, NSObjectProtocol, NSPoint, NSRunLoop,
    NSRunLoopCommonModes, NSTimer,
};
use panel::{Panel, Place};
use screens::Layout;
use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Die Fenster eines Clawds: die Figur fängt Klicks, die Blase nie.
struct PetPanels {
    id: usize,
    body: Panel,
    bubble: Panel,
}

struct State {
    app: App,
    sys: Box<dyn System>,
    selftest: Option<SelfTest>,
    /// Im Selbsttest: Bilder, in denen ein echtes Fenster nicht so war, wie der Kern es wollte.
    window_faults: usize,
    pets: Vec<PetPanels>,
    layout: Layout,
    dark: bool,
    /// Wann Bildschirme und Design zuletzt nachgesehen wurden (Sekunden seit `clock`).
    screens_checked: f64,
    clock: Instant,
    /// Sekunden seit `clock` beim letzten Bild.
    last: f64,
    mouse: Point,
    idle: f64,
    idle_checked: f64,
    meter: Meter,
    seconds: Option<f64>,
    /// Ruht der Takt, solange alle Bildschirme aus sind?
    rest: bool,
    timer: Option<Retained<NSTimer>>,
    fps: f64,
    /// Zeigt der Mauszeiger gerade die geschlossene Hand?
    holding: bool,
    /// Für `--debug`: Fensterabfragen, ihre Dauer und wann das Protokoll sie wieder nennt.
    scans: (u32, f64, f64),
    mtm: MainThreadMarker,
}

/// So oft werden Bildschirme, Maßstab und Design nachgesehen, auch ohne Nachricht vom System.
const SCREEN_CHECK: f64 = 2.0;

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// macOS meldet geänderte Bildschirme.
    static SCREENS_CHANGED: Cell<bool> = const { Cell::new(false) };
    /// Womit `run` endet.
    static RESULT: RefCell<Result<(), String>> = const { RefCell::new(Ok(())) };
}

define_class!(
    // SAFETY:
    // - NSObject hat keine Anforderungen ans Ableiten; die Methoden haben die Signatur, mit der sie
    //   angemeldet werden.
    // - `Controller` implementiert kein `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct Controller;

    unsafe impl NSObjectProtocol for Controller {}

    impl Controller {
        #[unsafe(method(screensChanged:))]
        fn screens_changed(&self, _note: &NSNotification) {
            SCREENS_CHANGED.set(true);
        }

        #[unsafe(method(spaceChanged:))]
        fn space_changed(&self, _note: &NSNotification) {
            with_state(|s| s.app.windows_moved());
        }

        #[unsafe(method(screensSlept:))]
        fn screens_slept(&self, _note: &NSNotification) {
            with_state(State::pause);
        }

        #[unsafe(method(screensWoke:))]
        fn screens_woke(&self, _note: &NSNotification) {
            with_state(State::resume);
        }
    }
);

impl Controller {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        unsafe { msg_send![super(this), init] }
    }

    /// Meldet sich für alles an, was macOS von sich aus sagt.
    fn listen(&self) {
        let own = NSNotificationCenter::defaultCenter();
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        let watch = |center: &NSNotificationCenter, name: &NSNotificationName, method| {
            let this: &AnyObject = self;
            unsafe { center.addObserver_selector_name_object(this, method, Some(name), None) };
        };
        unsafe {
            watch(&own, NSApplicationDidChangeScreenParametersNotification, sel!(screensChanged:));
            watch(&workspace, NSWorkspaceActiveSpaceDidChangeNotification, sel!(spaceChanged:));
            watch(&workspace, NSWorkspaceScreensDidSleepNotification, sel!(screensSlept:));
            watch(&workspace, NSWorkspaceScreensDidWakeNotification, sel!(screensWoke:));
        }
    }
}

pub fn run(opts: RunOptions) -> Result<(), String> {
    if opts.debug {
        log::enable();
    }
    let mtm = MainThreadMarker::new().ok_or("Clawd muss im Haupt-Thread laufen.")?;
    let ns_app = NSApplication::sharedApplication(mtm);
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Accessory); // kein Dock-Symbol

    let layout = screens::layout(mtm).unwrap_or_else(screens::fallback);
    log::line(&format!("clawd: {layout:?}"));
    let (settings, mut sys): (Settings, Box<dyn System>) = if opts.selftest {
        (Settings::default(), Box::new(SelfTest::system()))
    } else {
        (Settings::default(), Box::new(DrySystem::default()))
    };
    let dark = screens::dark_mode(mtm);
    let app = App::new(settings, layout.screens.clone(), layout.scale, dark, seed(), sys.as_mut());
    let clock = Instant::now();
    let mouse = screens::mouse(layout.height);
    let state = State {
        app,
        sys,
        selftest: opts.selftest.then(SelfTest::new),
        window_faults: 0,
        pets: Vec::new(),
        layout,
        dark,
        screens_checked: 0.0,
        clock,
        last: 0.0,
        mouse,
        idle: 0.0,
        idle_checked: f64::NEG_INFINITY,
        meter: Meter::new(clock),
        seconds: opts.seconds,
        rest: opts.rests_while_screens_off(),
        timer: None,
        fps: 0.0,
        holding: false,
        scans: (0, 0.0, 0.0),
        mtm,
    };
    STATE.with(|cell| *cell.borrow_mut() = Some(state));
    let controller = Controller::new(mtm);
    controller.listen();
    with_state(|s| s.schedule(60.0));
    ns_app.run();

    // Erst den Zustand herausnehmen, dann die Fenster schließen: Das Schließen kann selbst etwas melden.
    let state = STATE.with(|cell| cell.borrow_mut().take());
    if let Some(timer) = state.as_ref().and_then(|s| s.timer.as_ref()) {
        timer.invalidate();
    }
    drop(state);
    RESULT.replace(Ok(()))
}

/// Beendet `NSApplication::run`; `run` gibt dann `result` zurück.
fn stop(mtm: MainThreadMarker, result: Result<(), String>) {
    RESULT.set(result);
    let ns_app = NSApplication::sharedApplication(mtm);
    ns_app.stop(None);
    // `stop` wirkt erst nach dem nächsten Ereignis, und ein Zeitgeber ist keins.
    let wake = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
        NSEventType::ApplicationDefined,
        NSPoint::new(0.0, 0.0),
        NSEventModifierFlags::empty(),
        0.0,
        0,
        None,
        0,
        0,
        0,
    );
    if let Some(event) = wake {
        ns_app.postEvent_atStart(&event, true);
    }
}

/// An den Zustand, wenn er gerade frei ist.
fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}

/// Was mit der Maus auf einer Figur geschah.
#[derive(Clone, Copy, PartialEq)]
enum Button {
    Down,
    Drag,
    Up,
    /// Rechtsklick oder Klick mit gedrückter ctrl-Taste.
    Menu,
}

/// Die Ansicht einer Figur gibt ihre Maus hierher.
fn mouse(pet: usize, button: Button, _event: &NSEvent, _view: &NSView) {
    if button != Button::Menu {
        with_state(|s| s.mouse(pet, button));
    }
}

impl State {
    /// Sekunden seit dem Start, für die App (mit dem Uhrversatz des Selbsttests).
    fn now(&self) -> f64 {
        self.clock.elapsed().as_secs_f64() + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset)
    }

    fn place(&self) -> Place {
        Place { scale: self.layout.scale, height: self.layout.height }
    }

    fn tick(&mut self) {
        let instant = Instant::now();
        let real = instant.duration_since(self.clock).as_secs_f64();
        let dt = real - self.last;
        self.last = real;
        self.meter.frame(instant, cpu_seconds);
        let now = real + self.selftest.as_ref().map_or(0.0, SelfTest::clock_offset);
        if real - self.idle_checked >= 1.0 {
            self.idle = screens::idle_seconds();
            self.idle_checked = real;
        }
        // Der Selbsttest darf nicht von der Kaffeepause abhängen.
        let idle = self.selftest.as_ref().map_or(self.idle, SelfTest::idle);
        if SCREENS_CHANGED.take() || real - self.screens_checked >= SCREEN_CHECK {
            self.screens_checked = real;
            self.check_screens(now);
        }
        self.mouse = screens::mouse(self.layout.height);
        if self.app.scan_due(now) {
            let started = Instant::now();
            self.app.set_windows(&scan::visible_windows(), now);
            self.trace_scan(started.elapsed().as_secs_f64(), now);
        }
        let frame = self.app.frame(now, dt, self.mouse, idle);
        self.show(&frame.pets);
        self.update_cursor();

        if let Some(test) = &mut self.selftest
            && let Some(failures) = test.poll(&mut self.app, self.sys.as_mut(), real)
        {
            let faults = self.window_faults;
            return self.end(match (failures, faults) {
                (0, 0) => Ok(()),
                _ => Err(format!("Der Selbsttest fand {failures} Fehler und {faults} falsche Fenster.")),
            });
        }
        if self.seconds.is_some_and(|limit| self.meter.elapsed(instant) >= limit) {
            println!("{}", self.meter.report(Instant::now(), cpu_seconds()));
            return self.end(Ok(()));
        }
        self.schedule(frame.fps);
    }

    fn end(&mut self, result: Result<(), String>) {
        self.unschedule();
        stop(self.mtm, result);
    }

    /// Stellt den Takt auf `fps` Bilder pro Sekunde, auch während ein Menü offen ist oder die Maus zieht.
    fn schedule(&mut self, fps: f64) {
        if self.timer.is_some() && (fps - self.fps).abs() < 0.5 {
            return;
        }
        self.unschedule();
        let block = RcBlock::new(|_timer: NonNull<NSTimer>| {
            with_state(State::tick);
        });
        let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(1.0 / fps, true, &block) };
        timer.setTolerance(0.2 / fps);
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
        self.timer = Some(timer);
        self.fps = fps;
        log::line(&format!("clock → {fps:.0} fps"));
    }

    fn unschedule(&mut self) {
        if let Some(timer) = self.timer.take() {
            timer.invalidate();
        }
    }

    /// Alle Bildschirme sind aus.
    fn pause(&mut self) {
        if self.rest {
            self.unschedule();
            log::line("Pause (Bildschirme aus)");
        }
    }

    /// Sie sind wieder an. Die Zeit dazwischen zählt nicht als ein langes Bild.
    fn resume(&mut self) {
        if self.timer.is_none() {
            self.last = self.clock.elapsed().as_secs_f64();
            self.schedule(60.0);
            log::line("weiter (Bildschirme an)");
        }
    }

    /// Wie die Swift-App: alle 10 s Zahl und mittlere Dauer der Fensterabfragen ins Protokoll.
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
        if let Some(layout) = screens::layout(self.mtm)
            && layout != self.layout
        {
            log::line(&format!("Bildschirme: {layout:?}"));
            self.app.set_screens(layout.screens.clone(), layout.scale, now);
            self.layout = layout;
        }
        let dark = screens::dark_mode(self.mtm);
        if dark != self.dark {
            self.dark = dark;
            self.app.set_dark(dark);
        }
    }

    /// Bringt die Fenster auf den Stand des Bildes: neue Clawds bekommen Fenster, fortgeschickte verlieren sie.
    fn show(&mut self, frames: &[PetFrame]) {
        let place = self.place();
        self.pets.retain(|p| frames.iter().any(|f| f.id == p.id));
        for f in frames {
            let index = self.pets.iter().position(|p| p.id == f.id).unwrap_or_else(|| {
                let (body, bubble) = (Panel::new(self.mtm, Some(f.id)), Panel::new(self.mtm, None));
                self.pets.push(PetPanels { id: f.id, body, bubble });
                self.pets.len() - 1
            });
            let pet = &self.pets[index];
            pet.body.show(&f.body, f.body_image.as_ref(), place);
            pet.body.set_click_through(!f.catching);
            match &f.overlay {
                Some(overlay) => pet.bubble.show(&overlay.rect, overlay.image.as_ref(), place),
                None => pet.bubble.hide(),
            }
            if self.selftest.is_some() {
                let mut faults = pet.body.faults(Some(&f.body), f.catching, place);
                faults.extend(pet.bubble.faults(f.overlay.as_ref().map(|o| &o.rect), false, place));
                for fault in &faults {
                    log::line(&format!("selftest ✗ Fenster von Clawd {}: {fault}", f.id));
                }
                self.window_faults += usize::from(!faults.is_empty());
            }
        }
    }

    fn mouse(&mut self, pet: usize, button: Button) {
        self.mouse = screens::mouse(self.layout.height);
        let now = self.now();
        match button {
            Button::Down => self.app.press(pet, now, self.mouse),
            Button::Drag => self.app.drag(pet, now, self.mouse),
            Button::Up => self.app.release(pet, now),
            Button::Menu => {}
        }
        self.update_cursor();
    }

    /// Solange jemand einen Clawd hochhält, zeigt der Mauszeiger die geschlossene Hand.
    fn update_cursor(&mut self) {
        let holding = self.app.is_dragging();
        if holding != self.holding {
            self.holding = holding;
            if holding { NSCursor::closedHandCursor().push() } else { NSCursor::pop_class() }
        }
    }
}

/// Ein Startwert für den Zufall: jedes Mal anders.
fn seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    nanos ^ u64::from(std::process::id()).rotate_left(32)
}

/// Bisher verbrauchte Rechenzeit dieses Programms in Sekunden.
fn cpu_seconds() -> f64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    let ok = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } == 0;
    if !ok {
        return 0.0;
    }
    let usage = unsafe { usage.assume_init() };
    let secs = |t: libc::timeval| t.tv_sec as f64 + f64::from(t.tv_usec) / 1e6;
    secs(usage.ru_utime) + secs(usage.ru_stime)
}
