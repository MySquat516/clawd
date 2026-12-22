//! Was die App unter Linux vom System braucht: Einstellungen in `~/.config/clawd`, Clawds Einträge in Claude
//! Codes Einstellungen, den Start beim Anmelden und den Platz im Startmenü (`--install`).

use crate::app::System;
use crate::core::desktop;
use crate::core::hooks::{self, claude_settings_path, is_current, set_installed, unix_command};
use crate::core::settings::Settings;
use crate::render::icon;
use serde_json::Value;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Wo Linux Dateien eines Benutzers erwartet.
#[derive(Clone, Debug, PartialEq)]
struct Places {
    /// `~/.config`
    config: PathBuf,
    /// `~/.local/share`
    data: PathBuf,
    /// `~/.local/bin`
    bin: PathBuf,
    /// Claude Codes `settings.json`.
    claude: PathBuf,
}

impl Places {
    fn new(home: &Path, var: impl Fn(&str) -> Option<String>) -> Places {
        // Laut XDG gelten nur ganze Pfade.
        let xdg = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
        Places {
            config: xdg("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config")),
            data: xdg("XDG_DATA_HOME").unwrap_or_else(|| home.join(".local/share")),
            bin: home.join(".local/bin"),
            claude: claude_settings_path(var("CLAUDE_CONFIG_DIR").as_deref(), home),
        }
    }

    fn settings(&self) -> PathBuf {
        self.config.join("clawd/settings.json")
    }

    fn autostart(&self) -> PathBuf {
        self.config.join("autostart/clawd.desktop")
    }

    fn program(&self) -> PathBuf {
        self.bin.join("clawd")
    }

    fn icon(&self) -> PathBuf {
        self.data.join("icons/hicolor/256x256/apps/clawd.png")
    }

    fn menu(&self) -> PathBuf {
        self.data.join("applications/clawd.desktop")
    }
}

pub struct LinuxSystem {
    places: Option<Places>,
    /// Das laufende Programm.
    exe: Option<String>,
}

impl LinuxSystem {
    pub fn new() -> LinuxSystem {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        LinuxSystem {
            places: var("HOME").map(|home| Places::new(Path::new(&home), var)),
            exe: std::env::current_exe().ok().map(|p| p.display().to_string()),
        }
    }

    fn places(&self) -> Result<&Places, String> {
        self.places.as_ref().ok_or_else(|| "Dein Benutzerordner ist unbekannt (HOME fehlt).".to_string())
    }

    fn exe(&self) -> Result<&str, String> {
        self.exe.as_deref().ok_or_else(|| "Der eigene Programmpfad ist unbekannt.".to_string())
    }

    /// Die gemerkten Einstellungen; ohne Datei die Standardwerte.
    pub fn load_settings(&self) -> Settings {
        self.places.as_ref().map(|p| Settings::load(&p.settings())).unwrap_or_default()
    }

    /// Steht Clawd im Autostart, aber mit einem alten Pfad (Clawd wurde verschoben): neu eintragen.
    pub fn refresh_autostart(&mut self) {
        let (Some(entry), Some(exe)) = (self.autostart_entry(), self.exe.as_deref()) else { return };
        if desktop::is_enabled(&entry)
            && desktop::value(&entry, "Exec") != Some(desktop::exec(exe).as_str())
            && let Err(e) = self.set_autostart(true)
        {
            crate::app::log::line(&e);
        }
    }

    fn autostart_entry(&self) -> Option<String> {
        fs::read_to_string(self.places.as_ref()?.autostart()).ok()
    }

    /// Die Hook-Ereignisse, die gerade Clawd aufrufen (für `--claude-hooks status`).
    pub fn hook_events(&self) -> Vec<String> {
        self.claude_root().map(|root| hooks::installed_events(&root)).unwrap_or_default()
    }

    fn claude_root(&self) -> Option<Value> {
        hooks::parse_settings(&fs::read(&self.places.as_ref()?.claude).ok()?).ok()
    }

    /// Der Eintrag, über den Claude Code dieses Clawd aufruft.
    fn hook_entry(&self) -> Result<Value, String> {
        unix_command(self.exe()?).map(|command| command.entry())
    }

    /// Hat `--install` das Programm unter `~/.local/bin/clawd` angelegt? Sonst gehört es jemand anderem.
    fn owns_program(&self, places: &Places) -> bool {
        let program = places.program();
        let entry = fs::read_to_string(places.menu()).unwrap_or_default();
        self.exe.as_deref().is_some_and(|exe| Path::new(exe) == program)
            || desktop::value(&entry, "Exec") == Some(desktop::exec(&program.display().to_string()).as_str())
    }

    /// `--install`: Programm, Symbol und Startmenü-Eintrag in den Benutzerordner legen.
    pub fn install(&self) -> Result<String, String> {
        let (places, exe) = (self.places()?, Path::new(self.exe()?));
        let program = places.program();
        if program.exists() && !self.owns_program(places) {
            return Err(format!(
                "Dort, wo Clawd hin soll, liegt schon ein anderes Programm: {}\nVerschiebe oder lösche es zuerst.",
                program.display()
            ));
        }
        let icon = icon::app(256).png().map_err(|e| format!("Das Symbol ließ sich nicht zeichnen ({e})."))?;
        put(&places.icon(), &icon, 0o644)?;
        put(&places.menu(), desktop::menu_entry(&program.display().to_string()).as_bytes(), 0o644)?;
        if exe != program {
            let data = fs::read(exe).map_err(|e| format!("Konnte {} nicht lesen ({e}).", exe.display()))?;
            put(&program, &data, 0o755)?;
        }
        Ok(format!(
            "Fertig. Clawd liegt jetzt in {0} und steht im Startmenü.\nStarte ihn dort oder hiermit: {0}\n\
             Den Ordner, aus dem du ihn eingerichtet hast, brauchst du nicht mehr.",
            program.display()
        ))
    }

    /// `--uninstall`: alles wieder weg, was `--install` und Clawd selbst angelegt haben.
    pub fn uninstall(&mut self) -> Result<String, String> {
        // Zuerst Claude Code: Geht das nicht, bleibt alles, wie es ist, und man kann es noch einmal versuchen.
        if !self.hook_events().is_empty() {
            self.set_hooks(false)?;
        }
        let places = self.places()?;
        let mut files = vec![places.autostart(), places.menu(), places.icon(), places.settings()];
        if self.owns_program(places) {
            files.push(places.program());
        }
        let mut gone = 0;
        for file in &files {
            gone += usize::from(remove(file)?);
        }
        let folder = places.config.join("clawd");
        let _ = fs::remove_file(folder.join("clawd.lock"));
        let _ = fs::remove_dir(folder); // nur, wenn er leer ist
        if gone == 0 {
            return Ok("Hier war nichts von Clawd zu entfernen.".to_string());
        }
        Ok("Clawd ist entfernt, auch bei Claude Code und beim Anmelden.\n\
            Läuft er noch? Dann beende ihn mit einem Rechtsklick auf ihn."
            .to_string())
    }
}

/// Legt eine Datei an oder ersetzt sie, auch wenn sie gerade läuft: erst daneben schreiben, dann umbenennen.
fn put(path: &Path, data: &[u8], mode: u32) -> Result<(), String> {
    let failed = |e: std::io::Error| format!("Konnte {} nicht schreiben ({e}).", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    let mut temp = path.as_os_str().to_owned();
    temp.push(".neu");
    fs::write(&temp, data).map_err(failed)?;
    fs::set_permissions(&temp, fs::Permissions::from_mode(mode)).map_err(failed)?;
    fs::rename(&temp, path).map_err(failed)
}

/// `true`, wenn es die Datei gab.
fn remove(path: &Path) -> Result<bool, String> {
    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => Ok(false),
        Err(e) => Err(format!("Konnte {} nicht löschen ({e}).", path.display())),
    }
}

impl System for LinuxSystem {
    fn save_settings(&mut self, settings: &Settings) {
        if let Some(places) = &self.places
            && let Err(e) = settings.save(&places.settings())
        {
            crate::app::log::line(&e);
        }
    }

    fn hooks_installed(&mut self) -> bool {
        !self.hook_events().is_empty()
    }

    fn set_hooks(&mut self, on: bool) -> Result<(), String> {
        // Austragen braucht keinen gültigen Eintrag: Es geht nach der Markierung.
        let entry = if on { self.hook_entry()? } else { Value::Null };
        set_installed(&self.places()?.claude, on, &entry)
    }

    fn refresh_hooks(&mut self) {
        let (Ok(entry), Some(root), Ok(places)) = (self.hook_entry(), self.claude_root(), self.places()) else {
            return;
        };
        if !is_current(&root, &entry)
            && let Err(e) = set_installed(&places.claude, true, &entry)
        {
            crate::app::log::line(&e);
        }
    }

    fn autostart(&mut self) -> bool {
        self.autostart_entry().is_some_and(|entry| desktop::is_enabled(&entry))
    }

    fn set_autostart(&mut self, on: bool) -> Result<(), String> {
        let file = self.places()?.autostart();
        if on { put(&file, desktop::autostart_entry(self.exe()?).as_bytes(), 0o644) } else { remove(&file).map(drop) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ein eigener Benutzerordner für einen Test, mit einem ausgepackten Clawd darin.
    struct Home {
        dir: PathBuf,
        sys: LinuxSystem,
    }

    impl Home {
        fn new(name: &str) -> Home {
            let dir = std::env::temp_dir().join(format!("clawd-system-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            let exe = dir.join("Meine Downloads/clawd");
            put(&exe, b"#!/bin/sh\n", 0o755).unwrap();
            let sys = LinuxSystem {
                places: Some(Places::new(&dir, |_| None)),
                exe: Some(exe.display().to_string()),
            };
            Home { dir, sys }
        }

        fn text(&self, file: &str) -> String {
            fs::read_to_string(self.dir.join(file)).unwrap_or_default()
        }

        fn files(&self) -> Vec<String> {
            fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
                for entry in fs::read_dir(dir).unwrap().flatten() {
                    let path = entry.path();
                    if path.is_dir() { walk(&path, out) } else { out.push(path) }
                }
            }
            let mut found = Vec::new();
            walk(&self.dir, &mut found);
            let name = |p: &PathBuf| p.strip_prefix(&self.dir).unwrap().display().to_string();
            let mut names: Vec<String> = found.iter().map(name).collect();
            names.sort();
            names
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn places_follow_xdg() {
        let home = Path::new("/home/ich");
        let plain = Places::new(home, |_| None);
        assert_eq!(plain.settings(), Path::new("/home/ich/.config/clawd/settings.json"));
        assert_eq!(plain.icon(), Path::new("/home/ich/.local/share/icons/hicolor/256x256/apps/clawd.png"));
        assert_eq!(plain.claude, Path::new("/home/ich/.claude/settings.json"));
        let var = |name: &str| match name {
            "XDG_CONFIG_HOME" => Some("/anders/config".to_string()),
            "XDG_DATA_HOME" => Some("halber/pfad".to_string()),
            _ => None,
        };
        let moved = Places::new(home, var);
        assert_eq!(moved.autostart(), Path::new("/anders/config/autostart/clawd.desktop"));
        assert_eq!(moved.menu(), Path::new("/home/ich/.local/share/applications/clawd.desktop"));
    }

    #[test]
    fn autostart_goes_on_and_off() {
        let mut home = Home::new("autostart");
        assert!(!home.sys.autostart());
        home.sys.set_autostart(true).unwrap();
        assert!(home.sys.autostart());
        let file = ".config/autostart/clawd.desktop";
        assert!(home.text(file).contains("/Meine Downloads/clawd\"\n"), "{}", home.text(file));
        // In den Einstellungen des Desktops abgeschaltet: Clawd schaltet es nicht heimlich wieder ein.
        let off = home.text(file).replace("enabled=true", "enabled=false").replace("Meine Downloads", "alt");
        fs::write(home.dir.join(file), &off).unwrap();
        home.sys.refresh_autostart();
        assert!(!home.sys.autostart() && home.text(file) == off);
        // Noch an, aber mit einem alten Ort: neu eintragen.
        fs::write(home.dir.join(file), off.replace("enabled=false", "enabled=true")).unwrap();
        home.sys.refresh_autostart();
        assert!(home.text(file).contains("Meine Downloads"));
        home.sys.set_autostart(false).unwrap();
        home.sys.set_autostart(false).unwrap();
        assert!(!home.sys.autostart());
    }

    #[test]
    fn hooks_follow_a_move() {
        let mut home = Home::new("hooks");
        put(&home.dir.join(".claude/settings.json"), b"{\n    \"model\": \"opus\"\n}\n", 0o644).unwrap();
        home.sys.refresh_hooks();
        home.sys.set_hooks(true).unwrap();
        assert!(home.sys.hooks_installed());
        let old = home.sys.exe.replace(home.dir.join("neu/clawd").display().to_string()).unwrap();
        home.sys.refresh_hooks();
        let text = home.text(".claude/settings.json");
        assert!(text.contains("/neu/clawd") && !text.contains(&old), "{text}");
        home.sys.set_hooks(false).unwrap();
        assert_eq!(home.text(".claude/settings.json"), "{\n    \"model\": \"opus\"\n}\n");
    }

    #[test]
    fn settings_have_their_own_file() {
        let mut home = Home::new("einstellungen");
        assert_eq!(home.sys.load_settings(), Settings::default());
        let two = Settings { pet_count: 2, ..Settings::default() };
        home.sys.save_settings(&two);
        assert_eq!(home.sys.load_settings(), two);
    }

    #[test]
    fn install_and_uninstall_leave_no_trace() {
        let mut home = Home::new("einrichten");
        let before = home.files();
        assert!(home.sys.uninstall().unwrap().contains("nichts"));
        let text = home.sys.install().unwrap();
        let program = home.dir.join(".local/bin/clawd");
        assert!(text.contains(&program.display().to_string()), "{text}");
        assert_eq!(program.metadata().unwrap().permissions().mode() & 0o777, 0o755);
        let menu = home.text(".local/share/applications/clawd.desktop");
        assert_eq!(desktop::value(&menu, "Exec"), Some(desktop::exec(&program.display().to_string()).as_str()));
        assert!(home.dir.join(".local/share/icons/hicolor/256x256/apps/clawd.png").exists());
        // Ein zweites Mal, auch aus dem eingerichteten heraus.
        home.sys.install().unwrap();
        home.sys.exe = Some(program.display().to_string());
        home.sys.install().unwrap();
        assert!(fs::read(&program).unwrap().starts_with(b"#!"), "sich selbst nicht überschrieben");

        home.sys.set_hooks(true).unwrap();
        home.sys.set_autostart(true).unwrap();
        home.sys.save_settings(&Settings::default());
        fs::write(home.dir.join(".config/clawd/clawd.lock"), "").unwrap(); // ohne `/run/user` liegt sie hier
        assert!(home.sys.uninstall().unwrap().contains("entfernt"));
        let mut after = home.files();
        after.retain(|f| !f.starts_with(".claude/")); // Claude Codes Datei bleibt, ohne Clawd darin
        assert_eq!(after, before);
        assert!(!home.text(".claude/settings.json").contains("clawd"));
    }

    #[test]
    fn someone_elses_program_stays() {
        let mut home = Home::new("fremd");
        let program = home.dir.join(".local/bin/clawd");
        put(&program, b"etwas ganz anderes", 0o755).unwrap();
        let before = home.files();
        assert!(home.sys.install().unwrap_err().contains(&program.display().to_string()));
        assert!(home.sys.uninstall().unwrap().contains("nichts"));
        assert_eq!(home.files(), before);
        assert_eq!(home.text(".local/bin/clawd"), "etwas ganz anderes");
    }

    #[test]
    fn a_broken_claude_file_stops_the_uninstall() {
        let mut home = Home::new("kaputt");
        home.sys.places = None;
        assert!(home.sys.uninstall().unwrap_err().contains("HOME"));
        assert!(home.sys.install().unwrap_err().contains("HOME"));
    }
}
