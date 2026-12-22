//! Bildschirme, Mauszeiger, helles oder dunkles Design und Leerlauf.
//!
//! AppKit zählt y von unten, der Kern von oben. Beide Räume beziehen sich auf den Hauptbildschirm, den mit
//! der Menüleiste: Umgerechnet wird über seine Höhe. Punkte sind auf dem Mac für alle Bildschirme gleich
//! groß, nur die Zahl der Pixel darin unterscheidet sich.

use crate::core::geometry::{FALLBACK_SCREEN, Point, Rect, Screen};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSEvent, NSScreen};
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize};

/// Wie die Bildschirme gerade stehen.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// In Punkten mit y nach unten, der Hauptbildschirm zuerst.
    pub screens: Vec<Screen>,
    /// Pixel pro Punkt auf dem schärfsten Bildschirm. Für gröbere rechnet macOS das Bild herunter.
    pub scale: f64,
    /// Höhe des Hauptbildschirms, zum Umrechnen von y.
    pub height: f64,
}

/// `None`, wenn macOS gerade keinen Bildschirm meldet (etwa beim Umstecken).
pub fn layout(mtm: MainThreadMarker) -> Option<Layout> {
    let all = NSScreen::screens(mtm);
    let height = all.firstObject()?.frame().size.height;
    let points = |r: NSRect| to_rect(r).upside_down(height);
    let screens = all.iter().map(|s| Screen { frame: points(s.frame()), visible: points(s.visibleFrame()) }).collect();
    let scale = all.iter().map(|s| s.backingScaleFactor()).fold(1.0, f64::max);
    Some(Layout { screens, scale, height })
}

/// Ohne Bildschirm: der gedachte aus dem Kern.
pub fn fallback() -> Layout {
    Layout { screens: vec![FALLBACK_SCREEN], scale: 2.0, height: FALLBACK_SCREEN.frame.h }
}

fn to_rect(r: NSRect) -> Rect {
    Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
}

/// Ein Rechteck des Kerns als Rahmen für AppKit.
pub fn to_ns(r: Rect, height: f64) -> NSRect {
    let r = r.upside_down(height);
    NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h))
}

/// Der Mauszeiger in Punkten des Kerns.
pub fn mouse(height: f64) -> Point {
    let m = NSEvent::mouseLocation();
    Point::new(m.x, height - m.y)
}

/// Dunkles Erscheinungsbild?
pub fn dark_mode(mtm: MainThreadMarker) -> bool {
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let best = NSApplication::sharedApplication(mtm)
        .effectiveAppearance()
        .bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[dark, light]));
    best.is_some_and(|name| &*name == dark)
}

/// Sekunden seit der letzten Eingabe mit Maus oder Tastatur.
pub fn idle_seconds() -> f64 {
    const ANY_INPUT: CGEventType = CGEventType(!0); // kCGAnyInputEventType
    CGEventSource::seconds_since_last_event_type(CGEventSourceStateID::CombinedSessionState, ANY_INPUT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_go_back_and_forth() {
        let clawd = Rect::new(100.0, 800.0, 100.0, 65.0);
        let frame = to_ns(clawd, 900.0);
        assert_eq!((frame.origin.x, frame.origin.y), (100.0, 35.0), "AppKit zählt von unten");
        assert_eq!(to_rect(frame).upside_down(900.0), clawd);
    }

    #[test]
    fn idle_is_known() {
        let idle = idle_seconds();
        assert!(idle.is_finite() && idle >= 0.0, "Leerlauf {idle}");
    }
}
