//! Clawds Fenster auf dem Mac: ein durchsichtiges Panel für die Figur und eines für Blase und Effekte.
//!
//! Es ist randlos und „nicht aktivierend“ (nimmt nie den Fokus), schwebt über normalen Fenstern, ist auf
//! allen Spaces und fängt Klicks nur, solange der Mauszeiger auf der Figur steht. Gezeichnet wird in einer
//! eigenen Ansicht, die auch die Maus direkt bekommt, wie `PetView` in der Swift-App. Ein `NSImageView` wäre
//! ein Steuerelement mit eigener Verfolgungsschleife; das Loslassen käme dann nie an.

use super::screens::to_ns;
use super::{Button, mouse};
use crate::app::PixelRect;
use crate::core::geometry::Rect;
use crate::render::Canvas;
use objc2::rc::Retained;
use objc2::{AllocAnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSBackingStoreType, NSBitmapImageRep, NSColor, NSColorSpace, NSDeviceRGBColorSpace, NSEvent,
    NSEventModifierFlags, NSFloatingWindowLevel, NSImage, NSPanel, NSResponder, NSScreen, NSView, NSWindow,
    NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize};
use std::cell::RefCell;

define_class!(
    // SAFETY:
    // - NSPanel darf abgeleitet werden; überschrieben werden nur drei Auskünfte mit der Signatur aus AppKit.
    // - `ClawdPanel` implementiert kein `Drop`.
    #[unsafe(super(NSPanel, NSWindow, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    struct ClawdPanel;

    unsafe impl NSObjectProtocol for ClawdPanel {}

    impl ClawdPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }

        /// Er darf halb aus dem Bild ragen; macOS soll ihn nicht zurechtrücken.
        #[unsafe(method(constrainFrameRect:toScreen:))]
        fn constrain(&self, frame: NSRect, _screen: Option<&NSScreen>) -> NSRect {
            frame
        }
    }
);

#[derive(Default)]
struct ViewIvars {
    /// Der Clawd, dessen Figur hier steht; `None` in den Fenstern für die Blasen.
    pet: Option<usize>,
    image: RefCell<Option<Retained<NSImage>>>,
}

define_class!(
    // SAFETY:
    // - NSView hat keine besonderen Anforderungen ans Ableiten; überschrieben werden nur Zeichnen
    //   und Maus, jeweils mit der Signatur aus AppKit.
    // - `ClawdView` implementiert kein `Drop`.
    #[unsafe(super(NSView, NSResponder, NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = ViewIvars]
    struct ClawdView;

    unsafe impl NSObjectProtocol for ClawdView {}

    impl ClawdView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            if let Some(image) = self.ivars().image.borrow().as_ref() {
                image.drawInRect(self.bounds());
            }
        }

        /// Der erste Klick zählt, auch wenn Clawds Fenster nicht vorne ist.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            let menu = event.modifierFlags().contains(NSEventModifierFlags::Control);
            self.pass_on(if menu { Button::Menu } else { Button::Down }, event);
        }

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            self.pass_on(Button::Drag, event);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.pass_on(Button::Up, event);
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            self.pass_on(Button::Menu, event);
        }
    }
);

impl ClawdView {
    fn new(mtm: MainThreadMarker, pet: Option<usize>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ViewIvars { pet, ..ViewIvars::default() });
        let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(10.0, 10.0));
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn pass_on(&self, button: Button, event: &NSEvent) {
        if let Some(pet) = self.ivars().pet {
            mouse(pet, button, event, self);
        }
    }

    /// Zeigt ab jetzt dieses Bild.
    fn show(&self, image: Retained<NSImage>) {
        *self.ivars().image.borrow_mut() = Some(image);
        self.setNeedsDisplay(true);
    }
}

/// Wie Pixel des Kerns auf den Bildschirm kommen: Pixel pro Punkt und die Höhe des Hauptbildschirms.
#[derive(Clone, Copy)]
pub struct Place {
    pub scale: f64,
    pub height: f64,
}

impl Place {
    fn frame(&self, r: &PixelRect) -> NSRect {
        let points = |px: f64| px / self.scale;
        let (x, y) = (points(f64::from(r.x)), points(f64::from(r.y)));
        to_ns(Rect::new(x, y, points(f64::from(r.w)), points(f64::from(r.h))), self.height)
    }
}

/// Ein Fenster von Clawd. Beim Wegwerfen verschwindet es vom Bildschirm.
pub struct Panel {
    panel: Retained<ClawdPanel>,
    view: Retained<ClawdView>,
}

impl Panel {
    /// `pet`: Das Fenster zeigt die Figur dieses Clawds und gibt ihr die Maus; sonst fängt es nie Klicks.
    pub fn new(mtm: MainThreadMarker, pet: Option<usize>) -> Panel {
        let view = ClawdView::new(mtm, pet);
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        let this = ClawdPanel::alloc(mtm).set_ivars(());
        let panel: Retained<ClawdPanel> = unsafe {
            msg_send![
                super(this),
                initWithContentRect: view.frame(),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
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
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setIgnoresMouseEvents(true);
        panel.setContentView(Some(&view));
        Panel { panel, view }
    }

    /// Bringt das Fenster an seinen Ort, mit neuem Bild, wenn es eins gibt.
    pub fn show(&self, rect: &PixelRect, image: Option<&Canvas>, place: Place) {
        let (old, new) = (self.panel.frame(), place.frame(rect));
        if old.size != new.size {
            self.panel.setFrame_display(new, false);
        } else if old.origin != new.origin {
            self.panel.setFrameOrigin(new.origin);
        }
        if let Some(image) = image.and_then(|canvas| image_from(canvas, new.size)) {
            self.view.show(image);
        }
        if !self.panel.isVisible() {
            self.panel.orderFrontRegardless();
        }
    }

    pub fn hide(&self) {
        if self.panel.isVisible() {
            self.panel.orderOut(None);
        }
    }

    pub fn set_click_through(&self, through: bool) {
        if self.panel.ignoresMouseEvents() != through {
            self.panel.setIgnoresMouseEvents(through);
        }
    }

    /// Für den Selbsttest: Was am echten Fenster anders ist, als der Kern es will.
    pub fn faults(&self, want: Option<&PixelRect>, catching: bool, place: Place) -> Vec<String> {
        let mut faults = Vec::new();
        let mut check = |ok: bool, fault: String| {
            if !ok {
                faults.push(fault);
            }
        };
        let (panel, frame) = (&self.panel, self.panel.frame());
        check(panel.isVisible() == want.is_some(), format!("sichtbar: {}", panel.isVisible()));
        if let Some(want) = want.map(|r| place.frame(r)) {
            check(frame == want, format!("Rahmen {frame:?} statt {want:?}"));
            check(self.view.ivars().image.borrow().is_some(), "ohne Bild".to_string());
        }
        check(panel.ignoresMouseEvents() != catching, format!("lässt Klicks durch: {}", panel.ignoresMouseEvents()));
        check(panel.level() == NSFloatingWindowLevel, format!("Ebene {}", panel.level()));
        check(!panel.isKeyWindow() && !panel.isMainWindow(), "hat den Fokus".to_string());
        faults
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.panel.orderOut(None);
        self.panel.close();
    }
}

/// Macht aus dem Pixelbild (vormultipliziertes RGBA in sRGB) ein `NSImage` der Größe `size` in Punkten.
pub fn image_from(canvas: &Canvas, size: NSSize) -> Option<Retained<NSImage>> {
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
    // SAFETY: Der Speicher fasst genau h Zeilen zu 4·w Bytes, so ist er oben bestellt.
    unsafe { std::ptr::copy_nonoverlapping(canvas.pixels.as_ptr(), data, canvas.pixels.len()) };
    let rep = rep.bitmapImageRepByRetaggingWithColorSpace(&NSColorSpace::sRGBColorSpace()).unwrap_or(rep);
    let image = NSImage::initWithSize(NSImage::alloc(), size);
    image.addRepresentation(&rep);
    Some(image)
}
