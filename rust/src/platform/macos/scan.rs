//! Fremde Fenster für das Laufen auf Titelleisten, von vorne nach hinten (wie `WindowScanner` der Swift-App).
//! Gelesen werden nur Lage, Ebene und Deckkraft, keine Titel und keine Inhalte; das braucht keine Freigabe.
//! Was die Kanten sind, rechnet der Kern aus.

use crate::core::geometry::Rect;
use crate::core::ledges::WindowInfo;
use objc2_core_foundation::{CFArray, CFDictionary, CFNumber, CFRetained, CFString, CFType, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGRectMakeWithDictionaryRepresentation, CGWindowListCopyWindowInfo, CGWindowListOption, kCGNullWindowID,
    kCGWindowAlpha, kCGWindowBounds, kCGWindowLayer, kCGWindowNumber, kCGWindowOwnerPID,
};

type Info = CFDictionary<CFString, CFType>;

/// Die sichtbaren Fenster von vorne nach hinten. Ihre Lage zählt hier schon von oben.
pub fn visible_windows() -> Vec<WindowInfo> {
    let which = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(which, kCGNullWindowID) else { return Vec::new() };
    // SAFETY: Laut Beschreibung eine Liste aus Verzeichnissen mit Text als Schlüssel.
    let list = unsafe { CFRetained::cast_unchecked::<CFArray<Info>>(list) };
    let own = std::process::id();
    list.iter().filter_map(|info| window(&info, own)).collect()
}

fn window(info: &Info, own_process: u32) -> Option<WindowInfo> {
    let number = |key: &CFString| info.get(key)?.downcast_ref::<CFNumber>()?.as_f64();
    let keys = unsafe { (kCGWindowNumber, kCGWindowOwnerPID, kCGWindowLayer, kCGWindowAlpha, kCGWindowBounds) };
    let bounds = info.get(keys.4)?;
    let mut r = CGRect::new(CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
    if !unsafe { CGRectMakeWithDictionaryRepresentation(Some(bounds.downcast_ref()?), &mut r) } {
        return None;
    }
    Some(WindowInfo {
        id: number(keys.0)? as u64,
        rect: Rect::new(r.origin.x, r.origin.y, r.size.width, r.size.height),
        layer: number(keys.2)? as i32,
        alpha: number(keys.3).unwrap_or(1.0),
        own: number(keys.1)? as u32 == own_process,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_graphics::CGRectCreateDictionaryRepresentation;

    fn entry(pairs: &[(&CFString, &CFType)]) -> CFRetained<Info> {
        let (keys, values): (Vec<_>, Vec<_>) = pairs.iter().copied().unzip();
        Info::from_slices(&keys, &values)
    }

    #[test]
    fn a_window_entry_is_read() {
        let bounds =
            CGRectCreateDictionaryRepresentation(CGRect::new(CGPoint::new(40.0, 60.0), CGSize::new(800.0, 500.0)));
        let number = |v: i32| CFNumber::new_i32(v);
        let (id, pid, layer, alpha) = (number(4711), number(99), number(0), CFNumber::new_f64(0.5));
        let keys = unsafe { [kCGWindowNumber, kCGWindowOwnerPID, kCGWindowLayer, kCGWindowBounds, kCGWindowAlpha] };
        let all: [(&CFString, &CFType); 5] =
            [(keys[0], &id), (keys[1], &pid), (keys[2], &layer), (keys[3], &bounds), (keys[4], &alpha)];
        let rect = Rect::new(40.0, 60.0, 800.0, 500.0);
        let expected = WindowInfo { id: 4711, rect, layer: 0, alpha: 0.5, own: false };
        assert_eq!(window(&entry(&all), 1), Some(expected));
        assert!(window(&entry(&all), 99).unwrap().own, "ein eigenes Fenster");
        assert_eq!(window(&entry(&all[..4]), 1).unwrap().alpha, 1.0, "ohne Angabe undurchsichtig");
        assert_eq!(window(&entry(&all[..3]), 1), None, "ohne Lage");
    }

    #[test]
    fn the_list_can_be_read() {
        for w in visible_windows() {
            assert!(w.rect.w >= 0.0 && w.rect.h >= 0.0 && w.rect.x.is_finite(), "{w:?}");
        }
    }
}
