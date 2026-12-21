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
pub use windows::{alert, attach_console, claude_hooks, forward_hook, run};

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

/// `--claude-hooks` gibt es bisher nur unter Windows: Auf dem Mac darf die Rust-Version die echten
/// Einstellungen noch nicht ändern, Linux kommt später.
#[cfg(not(windows))]
pub fn claude_hooks(_change: Option<bool>) -> Result<String, String> {
    Err("--claude-hooks kommt auf diesem System später.".to_string())
}

/// `--hook`: bisher nur unter Windows; sonst still nichts.
#[cfg(not(windows))]
pub fn forward_hook(_input: &str) {}

#[cfg(not(windows))]
pub fn attach_console() {}

#[cfg(not(windows))]
pub fn alert(text: &str) {
    eprintln!("{text}");
}
