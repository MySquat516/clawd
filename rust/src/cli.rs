//! Kommandozeile: was Clawd beim Start tun soll.

use std::path::PathBuf;

#[derive(Debug, PartialEq)]
pub enum Command {
    /// Von Claude Code aufgerufen: einen Schritt an das laufende Clawd weitergeben, still und mit Code 0.
    Hook,
    /// Der Probebau: ein Clawd läuft unten am Bildschirm, auf Wunsch nur `seconds` lang.
    Probe { seconds: Option<f64> },
    /// Den Posenbogen wie bei der Mac-App (alle Posen und Szenen mit Blasen) in ein PNG zeichnen.
    RenderSheet(PathBuf),
    Version,
}

pub fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        // Die Exec-Form unter Windows hängt die Markierung als weiteres Argument an.
        [flag, ..] if flag == "--hook" => Ok(Command::Hook),
        [] => Ok(Command::Probe { seconds: None }),
        [flag, value] if flag == "--probe" => match value.parse::<f64>() {
            Ok(seconds) if seconds.is_finite() && seconds > 0.0 => Ok(Command::Probe { seconds: Some(seconds) }),
            _ => Err(format!("--probe braucht eine positive Zahl von Sekunden, nicht „{value}“.")),
        },
        [flag] if flag == "--probe" => Err("--probe braucht eine Zahl von Sekunden, zum Beispiel: --probe 20".to_string()),
        [flag, path] if flag == "--render-sheet" => Ok(Command::RenderSheet(PathBuf::from(path))),
        [flag] if flag == "--render-sheet" => {
            Err("--render-sheet braucht einen Dateinamen, zum Beispiel: --render-sheet posen.png".to_string())
        }
        [flag] if flag == "--version" => Ok(Command::Version),
        _ => Err(format!(
            "Unbekannter Aufruf: {}\nMöglich sind: --probe <Sekunden>, --render-sheet <Datei.png>, --version",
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

    #[test]
    fn no_args_means_endless_probe() {
        assert_eq!(parse(&[]), Ok(Command::Probe { seconds: None }));
    }

    #[test]
    fn probe_with_seconds() {
        assert_eq!(parse(&args(&["--probe", "2.5"])), Ok(Command::Probe { seconds: Some(2.5) }));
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
}
