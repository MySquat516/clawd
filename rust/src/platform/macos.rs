//! macOS: ein durchsichtiges `NSPanel` wie in der Swift-App, das Clawd zeigt und mit ihm wandert.
//!
//! Das Fenster ist randlos und „nicht aktivierend“ (es nimmt nie den Fokus), schwebt über anderen
//! Fenstern, ist auf allen Spaces und fängt Klicks nur, solange der Mauszeiger auf Clawd selbst
//! steht. Koordinaten: AppKit zählt y von unten, der Kern von oben; umgerechnet wird über die
//! Höhe des Hauptbildschirms (der mit der Menüleiste).

use crate::core::art::{CANVAS_H, CANVAS_W, Pose};
use crate::core::probe::{Area, ProbeApp, snap, unit_px};
use crate::render::Canvas;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::{AllocAnyThread, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBitmapImageRep, NSColor, NSColorSpace,
    NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSEventType, NSFloatingWindowLevel, NSImage, NSImageScaling,
    NSImageView, NSPanel, NSScreen, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSRunLoop, NSRunLoopCommonModes, NSSize, NSTimer};
use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::Instant;

/// Größe „Mittel“ der Mac-App: 5 Punkte pro Rastereinheit.
const UNIT: f64 = 5.0;

struct Mac {
    app: ProbeApp,
    panel: Retained<NSPanel>,
    view: Retained<NSImageView>,
    scale: f64,
    unit_px: u32,
    /// Höhe des Hauptbildschirms, zum Umrechnen von y.
    primary_h: f64,
    started: Instant,
    /// Messpunkt nach den ersten 2 s (Zeit, Rechenzeit, Bilder), damit der Start nicht mitzählt.
    warm: Option<(f64, f64, u64)>,
    last: Instant,
    frames: u64,
    seconds: Option<f64>,
    /// Arbeitsbereich, höchstens alle 0,5 s neu abgefragt.
    area: Area,
    area_checked: Instant,
    /// Die zuletzt gemalte Pose: neu gemalt wird nur, wenn sie sich ändert.
    drawn: Option<Pose>,
    timer: Option<Retained<NSTimer>>,
    fps: f64,
}

pub fn run_probe(seconds: Option<f64>) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("Der Probebau muss im Haupt-Thread laufen.")?;
    let ns_app = NSApplication::sharedApplication(mtm);
    ns_app.setActivationPolicy(NSApplicationActivationPolicy::Accessory); // kein Dock-Symbol

    let primary = primary_screen(mtm).ok_or("Kein Bildschirm gefunden.")?;
    let primary_h = primary.frame().size.height;
    let scale = primary.backingScaleFactor();
    let upx = unit_px(UNIT, scale);
    let unit = f64::from(upx) / scale;
    let area = work_area(&primary, primary_h);
    let app = ProbeApp::new(unit, area);

    let size = NSSize::new(f64::from(CANVAS_W) * unit, f64::from(CANVAS_H) * unit);
    let panel = make_panel(mtm, size);
    let view = NSImageView::initWithFrame(NSImageView::alloc(mtm), NSRect::new(NSPoint::new(0.0, 0.0), size));
    view.setImageScaling(NSImageScaling::ScaleNone);
    panel.setContentView(Some(&view));
    panel.orderFrontRegardless();

    let now = Instant::now();
    let state = Rc::new(RefCell::new(Mac {
        app,
        panel,
        view,
        scale,
        unit_px: upx,
        primary_h,
        started: now,
        warm: None,
        last: now,
        frames: 0,
        seconds,
        area,
        area_checked: now,
        drawn: None,
        timer: None,
        fps: 0.0,
    }));
    install_mouse_monitor(&state);
    tick(&state);
    ns_app.run();
    Ok(())
}

/// Der Bildschirm mit der Menüleiste: auf ihn beziehen sich alle globalen Koordinaten.
fn primary_screen(mtm: MainThreadMarker) -> Option<Retained<NSScreen>> {
    NSScreen::screens(mtm).firstObject()
}

/// Der Bereich ohne Menüleiste und Dock, in Punkten mit y nach unten.
fn work_area(screen: &NSScreen, primary_h: f64) -> Area {
    let vf = screen.visibleFrame();
    Area { x: vf.origin.x, y: primary_h - (vf.origin.y + vf.size.height), w: vf.size.width, h: vf.size.height }
}

fn make_panel(mtm: MainThreadMarker, size: NSSize) -> Retained<NSPanel> {
    let rect = NSRect::new(NSPoint::new(0.0, 0.0), size);
    let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
    let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(mtm),
        rect,
        style,
        NSBackingStoreType::Buffered,
        false,
    );
    unsafe { panel.setReleasedWhenClosed(false) };
    panel.setOpaque(false);
    panel.setBackgroundColor(Some(&NSColor::clearColor()));
    panel.setHasShadow(false);
    panel.setLevel(NSFloatingWindowLevel);
    panel.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    panel.setHidesOnDeactivate(false);
    panel.setIgnoresMouseEvents(true);
    panel
}

/// Macht aus dem Pixelbild (vormultipliziertes RGBA in sRGB) ein `NSImage` der Größe `size` in Punkten.
fn image_from(canvas: &Canvas, size: NSSize) -> Option<Retained<NSImage>> {
    let (w, h) = (canvas.width as isize, canvas.height as isize);
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            w,
            h,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            w * 4,
            32,
        )
    }?;
    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    unsafe { std::ptr::copy_nonoverlapping(canvas.pixels.as_ptr(), data, canvas.pixels.len()) };
    let rep = rep.bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace()).unwrap_or(rep);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&rep);
    Some(image)
}

fn tick(state: &Rc<RefCell<Mac>>) {
    let next_fps = {
        let mut s = state.borrow_mut();
        let now = Instant::now();
        let dt = now.duration_since(s.last).as_secs_f64();
        s.last = now;
        s.frames += 1;

        if now.duration_since(s.area_checked).as_secs_f64() >= 0.5 {
            let Some(mtm) = MainThreadMarker::new() else { return };
            if let Some(primary) = primary_screen(mtm) {
                s.area = work_area(&primary, s.primary_h);
            }
            s.area_checked = now;
        }
        let area = s.area;
        let placement = s.app.tick(dt, area);
        if s.drawn != Some(placement.pose) {
            let mut canvas = Canvas::new(CANVAS_W as u32 * s.unit_px, CANVAS_H as u32 * s.unit_px);
            canvas.draw_pose(&placement.pose, s.unit_px, 0.0, 0.0);
            if let Some(image) = image_from(&canvas, s.view.frame().size) {
                s.view.setImage(Some(&image));
            }
            s.drawn = Some(placement.pose);
        }
        let height = f64::from(CANVAS_H) * f64::from(s.unit_px) / s.scale;
        let origin = NSPoint::new(snap(placement.left, s.scale), snap(s.primary_h - placement.top - height, s.scale));
        s.panel.setFrameOrigin(origin);

        // Klicks nur fangen, solange der Mauszeiger auf Clawd steht (oder er gerade gehalten wird).
        let m = NSEvent::mouseLocation();
        let catching = s.app.hits(m.x, s.primary_h - m.y) || s.app.is_pressed();
        if s.panel.ignoresMouseEvents() == catching {
            s.panel.setIgnoresMouseEvents(!catching);
        }

        let elapsed = s.started.elapsed().as_secs_f64();
        if s.warm.is_none() && elapsed >= 2.0 {
            s.warm = Some((elapsed, cpu_seconds(), s.frames));
        }
        if s.seconds.is_some_and(|limit| elapsed >= limit) {
            report_and_exit(&s);
        }
        s.app.desired_fps()
    };
    let current = state.borrow().fps;
    if (next_fps - current).abs() > 0.5 {
        schedule(state, next_fps);
    }
}

/// Stellt den Takt auf `fps` Bilder pro Sekunde, auch während die Maus etwas zieht.
fn schedule(state: &Rc<RefCell<Mac>>, fps: f64) {
    let mut s = state.borrow_mut();
    if let Some(old) = s.timer.take() {
        old.invalidate();
    }
    let st = Rc::clone(state);
    let block = RcBlock::new(move |_timer: NonNull<NSTimer>| tick(&st));
    let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(1.0 / fps, true, &block) };
    timer.setTolerance(0.2 / fps);
    unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    s.timer = Some(timer);
    s.fps = fps;
}

/// Gibt Mausereignisse in Clawds Fenster an den Kern weiter (in globalen Koordinaten).
fn install_mouse_monitor(state: &Rc<RefCell<Mac>>) {
    let st = Rc::clone(state);
    let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
        let kind = unsafe { event.as_ref() }.r#type();
        let mut s = st.borrow_mut();
        let now = s.started.elapsed().as_secs_f64();
        let m = NSEvent::mouseLocation();
        let (x, y) = (m.x, s.primary_h - m.y);
        match kind {
            NSEventType::LeftMouseDown => {
                s.app.mouse_down(now, x, y);
            }
            NSEventType::LeftMouseDragged => s.app.mouse_drag(now, x, y),
            NSEventType::LeftMouseUp => s.app.mouse_up(now, x, y),
            _ => {}
        }
        event.as_ptr()
    });
    let mask = NSEventMask::LeftMouseDown | NSEventMask::LeftMouseDragged | NSEventMask::LeftMouseUp;
    let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) };
    std::mem::forget(monitor); // bleibt für die ganze Laufzeit
}

fn report_and_exit(s: &Mac) -> ! {
    let elapsed = s.started.elapsed().as_secs_f64();
    // Ab dem Messpunkt nach 2 s, bei sehr kurzen Läufen ab dem Start.
    let (t0, cpu0, frames0) = s.warm.filter(|w| elapsed - w.0 >= 1.0).unwrap_or((0.0, 0.0, 0));
    let span = elapsed - t0;
    println!(
        "Probelauf: {elapsed:.1} s, {:.1} Bilder/s, Rechenlast {:.1} %",
        (s.frames - frames0) as f64 / span,
        (cpu_seconds() - cpu0) / span * 100.0
    );
    std::process::exit(0);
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
