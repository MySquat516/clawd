//! Die Schicht zum Betriebssystem: Fenster, Maus, Bildschirme.

/// Startet den Probebau. `seconds` begrenzt die Laufzeit, für Tests und Messungen.
pub fn run_probe(_seconds: Option<f64>) -> Result<(), String> {
    Err("Der Probebau läuft auf diesem System noch nicht.".to_string())
}
