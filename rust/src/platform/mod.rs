//! Die Schicht zum Betriebssystem: Fenster, Maus, Bildschirme.
//!
//! `run(opts)` startet Clawd. `seconds` begrenzt die Laufzeit für Tests und Messungen; am Ende steht
//! eine Zeile mit Bildern pro Sekunde und Rechenlast.

pub mod meter;
pub mod pace;
pub mod single;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

use std::time::{SystemTime, UNIX_EPOCH};

/// Was beim Start gewünscht ist.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RunOptions {
    /// Nach so vielen Sekunden mit der Messzeile enden.
    pub seconds: Option<f64>,
    /// Jeden Menüpunkt einmal ausführen, prüfen und mit dem Ergebnis enden.
    pub selftest: bool,
    /// Protokoll auf stdout.
    pub debug: bool,
}

impl RunOptions {
    /// Ruht der Takt, solange alle Bildschirme aus sind? Nur im Alltag: Selbsttest und Probelauf haben
    /// ein Ende und sollen es auch ohne Bildschirm erreichen, statt ewig zu warten.
    pub fn rests_while_screens_off(&self) -> bool {
        !self.selftest && self.seconds.is_none()
    }
}

#[cfg(windows)]
pub use windows::{alert, attach_console, claude_hooks, forward_hook, run};

#[cfg(target_os = "macos")]
pub use macos::{alert, claude_hooks, forward_hook, run};

#[cfg(all(unix, not(target_os = "macos")))]
pub use linux::{alert, claude_hooks, forward_hook, install, run, uninstall};

/// Ein Startwert für den Zufall: jedes Mal anders.
fn seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    nanos ^ u64::from(std::process::id()).rotate_left(32)
}

/// `--install` und `--uninstall`: Nur unter Linux trägt sich Clawd selbst ins Startmenü ein.
#[cfg(any(target_os = "macos", windows))]
pub fn install() -> Result<String, String> {
    Err("--install gibt es nur unter Linux. Hier startest du Clawd einfach per Doppelklick.".to_string())
}

#[cfg(any(target_os = "macos", windows))]
pub fn uninstall() -> Result<String, String> {
    Err("--uninstall gibt es nur unter Linux. Wie du Clawd hier entfernst, steht in der Anleitung.".to_string())
}

/// Nur Windows trennt Programme mit und ohne Konsole.
#[cfg(not(windows))]
pub fn attach_console() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_everyday_runs_rest_while_screens_are_off() {
        assert!(RunOptions::default().rests_while_screens_off());
        assert!(RunOptions { debug: true, ..RunOptions::default() }.rests_while_screens_off());
        assert!(!RunOptions { selftest: true, ..RunOptions::default() }.rests_while_screens_off());
        assert!(!RunOptions { seconds: Some(60.0), ..RunOptions::default() }.rests_while_screens_off());
    }
}
