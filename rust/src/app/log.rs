//! Das Protokoll für `--debug`: Zeilen mit den Sekunden seit dem Start, wie `debugLog` der Mac-App.

use std::io::Write;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

static ON: AtomicBool = AtomicBool::new(false);
static START: OnceLock<Instant> = OnceLock::new();

/// Schaltet das Protokoll ein (mit `--debug`); die Uhr läuft ab hier. Ab jetzt sammelt auch der Kern
/// (auf diesem Faden) Ereignisse wie Klicks, Landungen und Claude-Meldungen, die `App::frame` hier abliefert.
pub fn enable() {
    START.get_or_init(Instant::now);
    ON.store(true, Ordering::Relaxed);
    crate::core::trace::listen();
}

pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Schreibt eine Zeile nach stdout, wenn das Protokoll an ist. Wer teure Zeilen baut, fragt vorher `enabled()`.
pub fn line(msg: &str) {
    if enabled() {
        let secs = START.get_or_init(Instant::now).elapsed().as_secs_f64();
        // Ohne Konsole oder mit geschlossener Pipe geht die Zeile verloren, Clawd läuft weiter.
        let _ = writeln!(std::io::stdout().lock(), "{}", stamp(secs, msg));
    }
}

fn stamp(secs: f64, msg: &str) -> String {
    format!("[{secs:9.2}] {msg}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_is_quiet_by_default() {
        assert!(!enabled());
    }

    #[test]
    fn lines_carry_seconds() {
        assert_eq!(stamp(12.3, "hallo"), "[    12.30] hallo");
    }
}
