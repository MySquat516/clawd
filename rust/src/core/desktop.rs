//! Was Linux-Desktops lesen: der Eintrag im Startmenü, der Start beim Anmelden (beides `.desktop`-Dateien)
//! und der Maßstab aus den X-Einstellungen.

/// Der Eintrag im Startmenü (`~/.local/share/applications/clawd.desktop`).
pub fn menu_entry(exe: &str) -> String {
    format!("{}Categories=Utility;\n", entry(exe))
}

/// Der Start beim Anmelden (`~/.config/autostart/clawd.desktop`).
pub fn autostart_entry(exe: &str) -> String {
    format!("{}X-GNOME-Autostart-enabled=true\n", entry(exe))
}

fn entry(exe: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=Clawd\nComment=Ein kleiner Claude-Code-Kumpel für den \
         Schreibtisch\nExec={}\nIcon=clawd\nTerminal=false\nStartupNotify=false\n",
        exec(exe)
    )
}

/// Der Programmpfad, wie ihn `Exec=` verlangt: in Anführungszeichen, `"`, `` ` ``, `$` und `\` mit `\`
/// davor, `%` doppelt. Danach verdoppelt die Datei selbst noch einmal jeden `\`.
pub fn exec(exe: &str) -> String {
    let mut quoted = String::from("\"");
    for c in exe.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\")
}

/// Der Wert einer Zeile `key=…`.
pub fn value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.strip_prefix(key)?.trim_start().strip_prefix('=')).map(str::trim)
}

/// Startet dieser Eintrag beim Anmelden? Die Einstellungen des Desktops schalten ihn oft nur ab, statt
/// ihn zu löschen.
pub fn is_enabled(text: &str) -> bool {
    value(text, "Hidden") != Some("true") && value(text, "X-GNOME-Autostart-enabled") != Some("false")
}

/// Pixel pro Punkt aus den X-Einstellungen (`Xft.dpi`, 96 = 1). Unsinn zählt nicht.
pub fn scale_from_resources(resources: &str) -> f64 {
    let dpi = resources.lines().find_map(|line| line.strip_prefix("Xft.dpi:")?.trim().parse::<f64>().ok());
    dpi.filter(|d| d.is_finite() && *d > 0.0).map_or(1.0, |d| (d / 96.0).clamp(0.75, 4.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_start_clawd() {
        let menu = menu_entry("/home/ich/.local/bin/clawd");
        assert!(menu.starts_with("[Desktop Entry]\n"));
        assert_eq!(value(&menu, "Exec"), Some("\"/home/ich/.local/bin/clawd\""));
        assert_eq!((value(&menu, "Name"), value(&menu, "Icon")), (Some("Clawd"), Some("clawd")));
        assert_eq!((value(&menu, "Terminal"), value(&menu, "Categories")), (Some("false"), Some("Utility;")));
        assert!(is_enabled(&autostart_entry("/x")));
        assert_eq!(value(&menu, "Kategorie"), None);
    }

    /// Beispiele aus der „Desktop Entry Specification“, Abschnitt „The Exec key“.
    #[test]
    fn odd_paths_are_quoted() {
        assert_eq!(exec("/home/ich/Meine Apps/clawd"), "\"/home/ich/Meine Apps/clawd\"");
        assert_eq!(exec("/a$b"), r#""/a\\$b""#);
        assert_eq!(exec(r"/a\b"), r#""/a\\\\b""#);
        assert_eq!(exec("/50%"), "\"/50%%\"");
        assert_eq!(exec("/a\"b`c"), r#""/a\\"b\\`c""#);
    }

    #[test]
    fn a_switched_off_entry_is_off() {
        let on = autostart_entry("/x");
        assert!(!is_enabled(&on.replace("enabled=true", "enabled=false")), "GNOME");
        assert!(!is_enabled(&format!("{on}Hidden=true\n")), "KDE und andere");
        assert!(!is_enabled("[Desktop Entry]\nHidden = true\n"), "mit Leerzeichen");
    }

    #[test]
    fn scale_from_dpi() {
        assert_eq!(scale_from_resources("Xft.antialias:\t1\nXft.dpi:\t192\nXft.hinting:\t1\n"), 2.0);
        assert_eq!(scale_from_resources("Xft.dpi: 120"), 1.25);
        for text in ["", "Xft.dpi: viel", "Xft.dpi: 0", "Xft.dpi: NaN", "XXft.dpi: 192"] {
            assert_eq!(scale_from_resources(text), 1.0, "{text}");
        }
        assert_eq!(scale_from_resources("Xft.dpi: 9600"), 4.0);
    }
}
