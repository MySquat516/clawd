//! Der Takt: wie lange bis zum nächsten Bild. Unter Windows läuft der einfache `SetTimer` im
//! Raster von 15,625 ms (aus 33 ms werden 46,9 ms, also 21 statt 30 Bilder/s); deshalb wartet
//! Clawd dort auf einen hochauflösenden Zeitgeber, dem man die Zeit in 100-ns-Schritten gibt.

/// Relative Wartezeit bis zum nächsten Bild für Windows-Zeitgeber: negativ, in 100-ns-Schritten.
/// Unsinnige Werte fallen auf 30 Bilder/s zurück, damit Clawd nie ohne Pause tickt.
pub fn frame_due_100ns(fps: f64) -> i64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 30.0 };
    -((1e7 / fps).round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thirty_and_sixty_frames_per_second() {
        assert_eq!(frame_due_100ns(30.0), -333_333);
        assert_eq!(frame_due_100ns(60.0), -166_667);
    }

    #[test]
    fn nonsense_falls_back_to_thirty() {
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(frame_due_100ns(bad), -333_333, "{bad}");
        }
    }
}
