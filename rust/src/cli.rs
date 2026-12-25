//! Kommandozeile: was Clawd beim Start tun soll.

use std::path::PathBuf;

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Von Claude Code aufgerufen: einen Schritt an das laufende Clawd weitergeben, still und mit Code 0.
    Hook,
    /// Clawd starten. `seconds` beendet ihn nach so vielen Sekunden mit einer Messzeile (`--probe`),
    /// `selftest` führt jeden Menüpunkt einmal aus, `debug` schreibt ein Protokoll.
    Start { seconds: Option<f64>, selftest: bool, debug: bool },
    /// Clawds Einträge in Claude Codes Einstellungen ein- oder austragen oder nur nachsehen.
    ClaudeHooks(HookMode),
    /// Den Posenbogen wie bei der Mac-App (alle Posen und Szenen mit Blasen) in ein PNG zeichnen.
    RenderSheet(PathBuf),
    /// Das Symbol von Clawd.exe als ICO-Datei schreiben (`assets/clawd.ico`).
    RenderIco(PathBuf),
    /// Das Symbol von Clawd.app als ICNS-Datei schreiben (macht `pack.sh`).
    RenderIcns(PathBuf),
    Version,
    /// Linux: Clawd in den Benutzerordner legen und ins Startmenü eintragen.
    Install,
    /// Linux: alles davon wieder entfernen.
    Uninstall,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum HookMode {
    On,
    Off,
    Status,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    // Die Exec-Form unter Windows hängt die Markierung als weiteres Argument an.
    if args.first().is_some_and(|a| a == "--hook") {
        return Ok(Command::Hook);
    }
    let debug = args.iter().any(|a| a == "--debug");
    let rest: Vec<&str> = args.iter().map(String::as_str).filter(|a| *a != "--debug").collect();
    let start = |seconds, selftest| Ok(Command::Start { seconds, selftest, debug });
    match rest.as_slice() {
        [] => start(None, false),
        ["--selftest"] => start(None, true),
        ["--probe", value] => match value.parse::<f64>() {
            Ok(seconds) if seconds.is_finite() && seconds > 0.0 => start(Some(seconds), false),
            _ => Err(format!("--probe braucht eine positive Zahl von Sekunden, nicht „{value}“.")),
        },
        ["--claude-hooks", mode] => match *mode {
            "an" | "on" => Ok(Command::ClaudeHooks(HookMode::On)),
            "aus" | "off" => Ok(Command::ClaudeHooks(HookMode::Off)),
            "status" => Ok(Command::ClaudeHooks(HookMode::Status)),
            _ => Err(format!("--claude-hooks kennt an, aus oder status, nicht „{mode}“.")),
        },
        ["--claude-hooks"] => Err("--claude-hooks braucht an, aus oder status, zum Beispiel: --claude-hooks an".into()),
        ["--probe"] => Err("--probe braucht eine Zahl von Sekunden, zum Beispiel: --probe 20".to_string()),
        ["--render-sheet", path] => Ok(Command::RenderSheet(PathBuf::from(path))),
        ["--render-sheet"] => {
            Err("--render-sheet braucht einen Dateinamen, zum Beispiel: --render-sheet posen.png".to_string())
        }
        ["--render-ico", path] => Ok(Command::RenderIco(PathBuf::from(path))),
        ["--render-ico"] => {
            Err("--render-ico braucht einen Dateinamen, zum Beispiel: --render-ico clawd.ico".to_string())
        }
        ["--render-icns", path] => Ok(Command::RenderIcns(PathBuf::from(path))),
        ["--render-icns"] => {
            Err("--render-icns braucht einen Dateinamen, zum Beispiel: --render-icns clawd.icns".to_string())
        }
        ["--version"] => Ok(Command::Version),
        ["--install"] => Ok(Command::Install),
        ["--uninstall"] => Ok(Command::Uninstall),
        _ => Err(format!(
            "Unbekannter Aufruf: {}\nMöglich sind: --selftest, --debug, --probe <Sekunden>, \
             --claude-hooks an|aus|status, --render-sheet <Datei.png>, \
             --render-ico <Datei.ico>, --render-icns <Datei.icns>, --version, \
             unter Linux auch --install und --uninstall",
            args.join(" ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    fn start(seconds: Option<f64>, selftest: bool, debug: bool) -> Result<Command, String> {
        Ok(Command::Start { seconds, selftest, debug })
    }

    #[test]
    fn no_args_starts_clawd() {
        assert_eq!(parse(&[]), start(None, false, false));
    }

    #[test]
    fn probe_with_seconds() {
        assert_eq!(parse(&args(&["--probe", "2.5"])), start(Some(2.5), false, false));
    }

    #[test]
    fn claude_hooks_modes() {
        let modes = [
            ("an", HookMode::On),
            ("on", HookMode::On),
            ("aus", HookMode::Off),
            ("off", HookMode::Off),
            ("status", HookMode::Status),
        ];
        for (arg, mode) in modes {
            assert_eq!(parse(&args(&["--claude-hooks", arg])), Ok(Command::ClaudeHooks(mode)), "{arg}");
        }
        assert!(parse(&args(&["--claude-hooks"])).unwrap_err().contains("an, aus oder status"));
        assert!(parse(&args(&["--claude-hooks", "vielleicht"])).unwrap_err().contains("vielleicht"));
    }

    #[test]
    fn selftest_and_debug() {
        assert_eq!(parse(&args(&["--selftest"])), start(None, true, false));
        assert_eq!(parse(&args(&["--selftest", "--debug"])), start(None, true, true));
        assert_eq!(parse(&args(&["--debug", "--selftest"])), start(None, true, true));
        assert_eq!(parse(&args(&["--debug"])), start(None, false, true));
        assert_eq!(parse(&args(&["--probe", "6", "--debug"])), start(Some(6.0), false, true));
    }

    #[test]
    fn probe_requires_positive_seconds() {
        for bad in ["0", "-1", "nan", "inf", "x"] {
            assert!(parse(&args(&["--probe", bad])).is_err(), "{bad}");
        }
        assert!(parse(&args(&["--probe"])).is_err());
    }

    #[test]
    fn render_sheet_takes_a_path() {
        assert_eq!(parse(&args(&["--render-sheet", "p.png"])), Ok(Command::RenderSheet("p.png".into())));
        assert!(parse(&args(&["--render-sheet"])).unwrap_err().contains("Dateinamen"));
    }

    #[test]
    fn render_ico_takes_a_path() {
        assert_eq!(parse(&args(&["--render-ico", "c.ico"])), Ok(Command::RenderIco("c.ico".into())));
        assert!(parse(&args(&["--render-ico"])).unwrap_err().contains("Dateinamen"));
    }

    #[test]
    fn hook_ignores_extra_args() {
        assert_eq!(parse(&args(&["--hook"])), Ok(Command::Hook));
        let marked = args(&["--hook", "# clawd-desktop-buddy"]);
        assert_eq!(parse(&marked), Ok(Command::Hook), "die Markierung der Exec-Form");
    }

    #[test]
    fn version() {
        assert_eq!(parse(&args(&["--version"])), Ok(Command::Version));
    }

    #[test]
    fn unknown_is_an_error_in_german() {
        assert!(parse(&args(&["--quatsch"])).unwrap_err().contains("Unbekannt"));
    }

    #[test]
    fn install_and_uninstall() {
        assert_eq!(parse(&args(&["--install"])), Ok(Command::Install));
        assert_eq!(parse(&args(&["--uninstall"])), Ok(Command::Uninstall));
        assert!(parse(&args(&["--install", "/opt"])).is_err());
    }

    #[test]
    fn render_icns_takes_a_path() {
        assert_eq!(parse(&args(&["--render-icns", "c.icns"])), Ok(Command::RenderIcns("c.icns".into())));
        assert!(parse(&args(&["--render-icns"])).unwrap_err().contains("Dateinamen"));
    }
}
