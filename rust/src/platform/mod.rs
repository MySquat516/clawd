//! Die Schicht zum Betriebssystem: Fenster, Maus, Bildschirme.
//!
//! `run_probe(seconds)` startet den Probebau. `seconds` begrenzt die Laufzeit für Tests und
//! Messungen; am Ende steht eine Zeile mit Bildern pro Sekunde und Rechenlast.

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub use macos::run_probe;

#[cfg(not(target_os = "macos"))]
pub fn run_probe(_seconds: Option<f64>) -> Result<(), String> {
    Err("Der Probebau läuft auf diesem System noch nicht.".to_string())
}
