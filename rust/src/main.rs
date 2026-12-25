//! Das Programm `clawd`: liest die Kommandozeile und startet, was gewünscht ist.
//!
//! Unter Windows ist es ein Fensterprogramm: Ein Start aus dem Explorer oder beim Anmelden öffnet keine
//! Konsole. Mit Befehlen hängt es sich an die Konsole, aus der es gestartet wurde; `--hook` bleibt still.

#![cfg_attr(windows, windows_subsystem = "windows")]

use clawd::{cli, platform, render};
use std::io::Read;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a != "--hook") {
        platform::attach_console();
    }
    let command = match cli::parse(&args) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::from(2);
        }
    };
    let result = match command {
        cli::Command::Hook => {
            // Still und immer mit Code 0, damit Claude Code nie wartet oder etwas meldet.
            let mut input = Vec::new();
            let _ = std::io::stdin().read_to_end(&mut input);
            platform::forward_hook(&String::from_utf8_lossy(&input));
            return ExitCode::SUCCESS;
        }
        cli::Command::Start { seconds, selftest, debug } => {
            let result = platform::run(platform::RunOptions { seconds, selftest, debug });
            if let Err(message) = &result
                && args.is_empty()
            {
                platform::alert(message); // ohne Konsole sähe niemand die Meldung
            }
            result
        }
        cli::Command::ClaudeHooks(mode) => {
            let change = match mode {
                cli::HookMode::On => Some(true),
                cli::HookMode::Off => Some(false),
                cli::HookMode::Status => None,
            };
            platform::claude_hooks(change).map(|line| println!("{line}"))
        }
        cli::Command::Version => {
            println!("clawd {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        cli::Command::RenderSheet(path) => render::sheet::sheet(2.0)
            .write_png(&path)
            .map(|()| println!("Posenbogen gezeichnet: {}", path.display()))
            .map_err(|e| format!("Konnte {} nicht schreiben: {e}", path.display())),
        cli::Command::Install => platform::install().map(|text| println!("{text}")),
        cli::Command::Uninstall => platform::uninstall().map(|text| println!("{text}")),
        cli::Command::RenderIco(path) => write_icon(&path, &render::icon::ico()),
        cli::Command::RenderIcns(path) => write_icon(&path, &render::icon::icns()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn write_icon(path: &Path, data: &[u8]) -> Result<(), String> {
    std::fs::write(path, data)
        .map(|()| println!("Symbol geschrieben: {}", path.display()))
        .map_err(|e| format!("Konnte {} nicht schreiben: {e}", path.display()))
}
