//! Das Programm `clawd`: liest die Kommandozeile und startet, was gewünscht ist.

use clawd::{cli, platform, render};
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
        cli::Command::Hook => {
            // Bis der Nachrichtenweg steht: die Eingabe lesen und still enden, damit Claude Code nie wartet.
            let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
            return ExitCode::SUCCESS;
        }
        cli::Command::Version => {
            println!("clawd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        cli::Command::RenderSheet(path) => render::sheet::sheet(2.0)
            .write_png(&path)
            .map(|()| println!("Posenbogen gezeichnet: {}", path.display()))
            .map_err(|e| format!("Konnte {} nicht schreiben: {e}", path.display())),
        cli::Command::Probe { seconds } => platform::run(platform::RunOptions { seconds, ..Default::default() }),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
