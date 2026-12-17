//! Clawd – ein kleiner Claude-Code-Kumpel, der über den Schreibtisch läuft.
//!
//! Etappe 1, der Probebau: Ein Clawd läuft unten am Bildschirm entlang, lässt Klicks neben sich
//! durch, nimmt nie den Fokus und lässt sich ziehen. Der Kern (`core`) kommt ohne Systemcode aus,
//! `platform` spricht mit dem Betriebssystem.

mod cli;
mod core;
mod platform;

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let command = match cli::parse(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        cli::Command::Version => {
            println!("clawd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        cli::Command::RenderPoses(_) => Err("Posen zeichnen kommt im nächsten Schritt.".to_string()),
        cli::Command::Probe { seconds } => platform::run_probe(seconds),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
