//! Messung für den Probelauf: Bilder pro Sekunde und Rechenlast, ohne die ersten 2 Sekunden,
//! damit der Start nicht mitzählt. Für alle Systeme gleich.

use std::time::Instant;

pub struct Meter {
    started: Instant,
    /// Messpunkt nach 2 s: (Sekunden seit Start, Rechenzeit in s, Bilder bis dahin).
    warm: Option<(f64, f64, u64)>,
    frames: u64,
}

impl Meter {
    pub fn new(started: Instant) -> Self {
        Self { started, warm: None, frames: 0 }
    }

    /// Zählt ein Bild. Nach 2 s wird einmal der Messpunkt gesetzt; nur dann wird `cpu` abgefragt.
    pub fn frame(&mut self, now: Instant, cpu: impl FnOnce() -> f64) {
        self.frames += 1;
        let elapsed = self.elapsed(now);
        if self.warm.is_none() && elapsed >= 2.0 {
            self.warm = Some((elapsed, cpu(), self.frames));
        }
    }

    /// Sekunden seit dem Start.
    pub fn elapsed(&self, now: Instant) -> f64 {
        now.duration_since(self.started).as_secs_f64()
    }

    /// Die Schlusszeile, `cpu_now` ist die bisher verbrauchte Rechenzeit in Sekunden.
    pub fn report(&self, now: Instant, cpu_now: f64) -> String {
        report_line(self.elapsed(now), self.frames, cpu_now, self.warm)
    }
}

/// Die Schlusszeile. Liegt der Messpunkt weniger als 1 s zurück, zählt alles ab dem Start.
pub fn report_line(elapsed: f64, frames: u64, cpu_now: f64, warm: Option<(f64, f64, u64)>) -> String {
    let (t0, cpu0, frames0) = warm.filter(|w| elapsed - w.0 >= 1.0).unwrap_or((0.0, 0.0, 0));
    let span = (elapsed - t0).max(f64::EPSILON);
    format!(
        "Probelauf: {elapsed:.1} s, {:.1} Bilder/s, Rechenlast {:.1} %",
        (frames - frames0) as f64 / span,
        (cpu_now - cpu0) / span * 100.0
    )
}

/// Bisher verbrauchte Rechenzeit dieses Programms in Sekunden.
#[cfg(unix)]
pub fn cpu_seconds() -> f64 {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    let ok = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) } == 0;
    if !ok {
        return 0.0;
    }
    let usage = unsafe { usage.assume_init() };
    let secs = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    secs(usage.ru_utime) + secs(usage.ru_stime)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn report_counts_from_the_warm_point() {
        // ab 2 s: 10 s, 300 Bilder, 2,5 s Rechenzeit
        let line = report_line(12.0, 360, 3.0, Some((2.0, 0.5, 60)));
        assert_eq!(line, "Probelauf: 12.0 s, 30.0 Bilder/s, Rechenlast 25.0 %");
    }

    #[test]
    fn short_runs_count_from_the_start() {
        let line = report_line(2.5, 75, 0.1, Some((2.0, 0.08, 60)));
        assert_eq!(line, "Probelauf: 2.5 s, 30.0 Bilder/s, Rechenlast 4.0 %");
    }

    #[test]
    fn warm_point_is_taken_after_two_seconds() {
        let t0 = Instant::now();
        let mut m = Meter::new(t0);
        m.frame(t0 + Duration::from_millis(1500), || 1.0);
        assert_eq!(m.warm, None);
        m.frame(t0 + Duration::from_millis(2100), || 1.5);
        assert_eq!(m.warm, Some((2.1, 1.5, 2)));
        m.frame(t0 + Duration::from_millis(2200), || panic!("nur einmal messen"));
        assert_eq!(m.frames, 3);
    }
}
