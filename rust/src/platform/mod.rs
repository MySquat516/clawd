//! Die Schicht zum Betriebssystem: Fenster, Maus, Bildschirme.
//!
//! `run(opts)` startet Clawd. `seconds` begrenzt die Laufzeit für Tests und Messungen; am Ende steht
//! eine Zeile mit Bildern pro Sekunde und Rechenlast. Unter macOS läuft bis zum Umzug der Mac-App
//! weiter der Probebau.

pub mod meter;
pub mod pace;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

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

#[cfg(windows)]
pub use windows::run;

#[cfg(target_os = "macos")]
pub fn run(opts: RunOptions) -> Result<(), String> {
    if opts.selftest {
        return Err("Der Selbsttest kommt mit dem Umzug der Mac-App.".to_string());
    }
    macos::run_probe(opts.seconds)
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn run(_opts: RunOptions) -> Result<(), String> {
    Err("Der Probebau läuft auf diesem System noch nicht.".to_string())
}
