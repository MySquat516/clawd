//! Der Takt: wann das nächste Bild fällig ist. Unter Windows läuft der einfache `SetTimer` im
//! Raster von 15,625 ms (aus 33 ms werden 46,9 ms, also 21 statt 30 Bilder/s); deshalb wartet
//! Clawd dort auf einen hochauflösenden Zeitgeber, dem man die Zeit in 100-ns-Schritten gibt.
//! Gerechnet wird von festen Sollzeiten aus, damit sich Rechenzeit und Aufwachverzögerung nicht
//! Bild für Bild aufsummieren (sonst 29,3 statt 30 Bilder/s).

/// Sekunden pro Bild. Unsinnige Werte fallen auf 30 Bilder/s zurück, damit Clawd nie ohne Pause tickt.
pub fn frame_period(fps: f64) -> f64 {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 30.0 };
    1.0 / fps
}

/// Plant das nächste Bild: neues Soll = letztes Soll + eine Periode. Hinkt Clawd mehr als ein Bild
/// hinterher (Ruhezustand, Debugger), wird ab jetzt neu angesetzt statt nachzuholen.
/// Gibt das neue Soll (Sekunden auf derselben Uhr wie `now`) und die Wartezeit bis dahin für
/// Windows-Zeitgeber zurück: relativ, also negativ, in 100-ns-Schritten, mindestens 100 ns.
pub fn next_frame(target: f64, now: f64, fps: f64) -> (f64, i64) {
    let period = frame_period(fps);
    let mut next = target + period;
    if next <= now {
        next = now + period;
    }
    let due = -(((next - now) * 1e7).round() as i64).max(1);
    (next, due)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn periods() {
        assert_eq!(frame_period(30.0), 1.0 / 30.0);
        assert_eq!(frame_period(60.0), 1.0 / 60.0);
        for bad in [0.0, -5.0, f64::NAN, f64::INFINITY] {
            assert_eq!(frame_period(bad), 1.0 / 30.0, "{bad}");
        }
    }

    #[test]
    fn work_time_is_taken_off_the_wait() {
        // 0,8 ms Arbeit seit dem Soll: die Wartezeit wird um genau so viel kürzer.
        let (target, due) = next_frame(1.0, 1.0008, 30.0);
        assert!((target - (1.0 + 1.0 / 30.0)).abs() < 1e-12);
        assert_eq!(due, -325_333);
    }

    #[test]
    fn thirty_frames_take_one_second() {
        let (mut target, mut now) = (0.0, 0.0);
        for _ in 0..30 {
            now += 0.0008; // Arbeit pro Bild
            let (t, due) = next_frame(target, now, 30.0);
            target = t;
            now += -(due as f64) / 1e7; // pünktlich aufgewacht
        }
        assert!((now - 1.0).abs() < 1e-4, "{now}");
    }

    #[test]
    fn a_little_late_catches_up() {
        // 10 ms zu spät aufgewacht: das nächste Bild kommt entsprechend früher.
        let (target, due) = next_frame(1.0, 1.01, 30.0);
        assert!((target - (1.0 + 1.0 / 30.0)).abs() < 1e-12);
        assert_eq!(due, -233_333);
    }

    #[test]
    fn far_behind_starts_afresh() {
        let (target, due) = next_frame(1.0, 3.0, 30.0);
        assert!((target - (3.0 + 1.0 / 30.0)).abs() < 1e-12);
        assert_eq!(due, -333_333);
    }

    #[test]
    fn always_waits_at_least_a_moment() {
        let (_, due) = next_frame(1.0, 1.0 + 1.0 / 30.0 - 1e-12, 30.0);
        assert!(due <= -1, "{due}");
    }
}
