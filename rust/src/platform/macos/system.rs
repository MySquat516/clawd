//! Was die App unter macOS vom System braucht: Einstellungen in `~/Library/Application Support/Clawd`,
//! Clawds Einträge in Claude Codes Einstellungen und den Start beim Anmelden.
//!
//! Neben der Rust-Version kann noch die Swift-App installiert sein. Deren Einträge, Anmeldeobjekt und
//! Einstellungen bleiben, wie sie sind.

use crate::app::System;
use crate::core::hooks::{self, claude_settings_path, fixed_place, is_current, set_installed, unix_command};
use crate::core::settings::Settings;
use objc2::rc::Retained;
use objc2::{AllocAnyThread, Encoding};
use objc2_foundation::{NSError, NSNumber, NSString, NSUserDefaults};
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use serde_json::Value;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

/// Unter diesem Namen merkt sich die Swift-App ihre Einstellungen.
const SWIFT_APP: &str = "local.clawd.desktop-buddy";

pub struct MacSystem {
    /// Clawds eigener Ordner.
    folder: Option<PathBuf>,
    /// Das laufende Programm in Clawd.app.
    exe: Option<String>,
    /// Claude Codes `settings.json`.
    claude: Option<PathBuf>,
    /// Woher die ersten Einstellungen kommen.
    old_settings: &'static str,
}

impl MacSystem {
    pub fn new() -> MacSystem {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let home = var("HOME").map(PathBuf::from);
        // Aus dem Terminal gestartet steht im Pfad sonst vielleicht „/./“.
        let exe = std::env::current_exe().ok().map(|p| p.canonicalize().unwrap_or(p).display().to_string());
        MacSystem {
            folder: home.as_ref().map(|h| h.join("Library/Application Support/Clawd")),
            exe,
            claude: home.as_ref().map(|h| claude_settings_path(var("CLAUDE_CONFIG_DIR").as_deref(), h)),
            old_settings: SWIFT_APP,
        }
    }

    /// Wer sie hält, ist das einzige laufende Clawd.
    pub fn lock_file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|f| f.join("clawd.lock"))
    }

    fn settings_file(&self) -> Option<PathBuf> {
        self.folder.as_ref().map(|f| f.join("settings.json"))
    }

    /// Die gemerkten Einstellungen; vor der ersten eigenen Datei die der Swift-App.
    pub fn load_settings(&self) -> Settings {
        match self.settings_file().filter(|f| f.exists()) {
            Some(file) => Settings::load(&file),
            None => swift_settings(self.old_settings),
        }
    }

    /// Die Hook-Ereignisse, die gerade ein Clawd aufrufen (für `--claude-hooks status`).
    pub fn hook_events(&self) -> Vec<String> {
        self.claude_root().map(|root| hooks::installed_events(&root)).unwrap_or_default()
    }

    fn claude_root(&self) -> Option<Value> {
        hooks::parse_settings(&std::fs::read(self.claude.as_deref()?).ok()?).ok()
    }

    /// Ein anderes Clawd, das in den Einträgen steht und noch da ist, etwa die Swift-App.
    fn other_clawd(&self) -> Option<String> {
        let programs = hooks::shell_programs(&self.claude_root()?);
        programs.into_iter().find(|p| self.exe.as_ref() != Some(p) && is_program(Path::new(p)))
    }

    /// Der Eintrag, über den Claude Code dieses Clawd aufruft.
    fn hook_entry(&self) -> Result<Value, String> {
        let exe = self.exe()?;
        fixed_place(exe)?;
        unix_command(exe).map(|command| command.entry())
    }

    fn exe(&self) -> Result<&str, String> {
        self.exe.as_deref().ok_or_else(|| "Der eigene Programmpfad ist unbekannt.".to_string())
    }
}

/// Eine Datei, die sich ausführen lässt (so prüft es auch der Eintrag mit `-x`).
fn is_program(path: &Path) -> bool {
    path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

/// Was sich die Swift-App unter `name` gemerkt hat; ohne sie die Standardwerte. Wird nur gelesen.
fn swift_settings(name: &str) -> Settings {
    let store = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&NSString::from_str(name)));
    Settings::from_values(|key| {
        let value = store.as_ref()?.objectForKey(&NSString::from_str(key))?;
        let number = value.downcast_ref::<NSNumber>()?;
        Some(match number.encoding() {
            Encoding::Char | Encoding::Bool => number.as_bool().into(),
            Encoding::Float | Encoding::Double => number.as_f64().into(),
            _ => number.as_i64().into(),
        })
    })
}

impl System for MacSystem {
    fn save_settings(&mut self, settings: &Settings) {
        if let Some(path) = self.settings_file()
            && let Err(e) = settings.save(&path)
        {
            crate::app::log::line(&e);
        }
    }

    fn hooks_installed(&mut self) -> bool {
        !self.hook_events().is_empty()
    }

    fn set_hooks(&mut self, on: bool) -> Result<(), String> {
        let missing = "Claude Codes Einstellungen sind nicht zu finden (HOME fehlt).";
        let file = self.claude.as_deref().ok_or(missing)?;
        if let Some(other) = self.other_clawd() {
            return Err(format!(
                "Bei Claude Code ist schon ein anderes Clawd eingetragen:\n{other}\n\nDieses hier denkt trotzdem mit. \
                 Ein- und ausschalten kannst du es nur dort, oder du löschst das andere und versuchst es noch einmal."
            ));
        }
        // Austragen braucht keinen gültigen Eintrag: Es geht nach der Markierung.
        let entry = if on { self.hook_entry()? } else { Value::Null };
        set_installed(file, on, &entry)
    }

    /// Wurde Clawd verschoben, kommen die Einträge auf den neuen Ort. Einem anderen Clawd, das es noch gibt,
    /// nimmt er sie nicht weg.
    fn refresh_hooks(&mut self) {
        let (Ok(entry), Some(root), Some(file)) = (self.hook_entry(), self.claude_root(), &self.claude) else {
            return;
        };
        if self.other_clawd().is_none()
            && !is_current(&root, &entry)
            && let Err(e) = set_installed(file, true, &entry)
        {
            crate::app::log::line(&e);
        }
    }

    fn autostart(&mut self) -> bool {
        login_status() == SMAppServiceStatus::Enabled
    }

    /// Der offizielle Weg: Clawd steht unter Systemeinstellungen → Allgemein → Anmeldeobjekte.
    fn set_autostart(&mut self, on: bool) -> Result<(), String> {
        const WHERE: &str = "Systemeinstellungen → Allgemein → Anmeldeobjekte";
        if on {
            fixed_place(self.exe()?)?;
        }
        let service = unsafe { SMAppService::mainAppService() };
        let result = unsafe { if on { service.registerAndReturnError() } else { service.unregisterAndReturnError() } };
        if on && login_status() == SMAppServiceStatus::RequiresApproval {
            return Err(format!("macOS wartet noch auf deine Freigabe. Schalte Clawd hier ein: {WHERE}."));
        }
        result.map_err(|e: Retained<NSError>| {
            let what = if on { "einschalten" } else { "ausschalten" };
            format!(
                "Der Autostart ließ sich nicht {what}. {}\n\nDu kannst Clawd auch selbst unter {WHERE} eintragen \
                 oder entfernen.",
                e.localizedDescription()
            )
        })
    }
}

fn login_status() -> SMAppServiceStatus {
    unsafe { SMAppService::mainAppService().status() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    /// Ein eigener Ordner für einen Test, mit einem Clawd darin.
    struct Desk {
        dir: PathBuf,
        sys: MacSystem,
    }

    impl Desk {
        fn new(name: &str) -> Desk {
            let dir = std::env::temp_dir().join(format!("clawd-mac-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            let exe = program(&dir, "neu/Clawd");
            let (folder, claude) = (Some(dir.join("Clawd")), Some(dir.join("claude").join("settings.json")));
            let sys = MacSystem { folder, exe: Some(exe), claude, old_settings: "local.clawd.gibt-es-nicht" };
            Desk { dir, sys }
        }

        /// Claude Codes Einstellungen mit Einträgen für das Clawd in `exe`.
        fn entries_for(&self, exe: &str) -> Vec<u8> {
            let file = self.sys.claude.as_ref().unwrap();
            set_installed(file, true, &unix_command(exe).unwrap().entry()).unwrap();
            fs::read(file).unwrap()
        }

        fn claude_settings(&self) -> Vec<u8> {
            fs::read(self.sys.claude.as_ref().unwrap()).unwrap_or_default()
        }

        fn programs(&self) -> Vec<String> {
            hooks::shell_programs(&self.sys.claude_root().unwrap())
        }
    }

    impl Drop for Desk {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn program(dir: &Path, name: &str) -> String {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "#!/bin/sh\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.display().to_string()
    }

    #[test]
    fn entries_of_another_clawd_stay() {
        let mut desk = Desk::new("anderes");
        let other = program(&desk.dir, "alt/Clawd");
        let before = desk.entries_for(&other);
        assert!(desk.sys.hooks_installed(), "er denkt trotzdem mit");
        desk.sys.refresh_hooks();
        for on in [true, false] {
            assert!(desk.sys.set_hooks(on).unwrap_err().contains(&other), "{on}");
        }
        assert_eq!(desk.claude_settings(), before, "Byte für Byte gleich");
    }

    #[test]
    fn entries_of_a_vanished_clawd_are_taken_over() {
        let mut desk = Desk::new("weg");
        let own = desk.sys.exe.clone().unwrap();
        let other = program(&desk.dir, "alt/Clawd");
        desk.entries_for(&other);
        fs::remove_file(&other).unwrap();
        desk.sys.refresh_hooks();
        assert_eq!(desk.programs(), [own]);
        desk.sys.set_hooks(false).unwrap();
        assert!(!desk.sys.hooks_installed());
    }

    #[test]
    fn a_random_folder_is_never_written() {
        let mut desk = Desk::new("zufall");
        let gone = desk.dir.join("weg/Clawd").display().to_string();
        let before = desk.entries_for(&gone);
        desk.sys.exe = Some(program(&desk.dir, "AppTranslocation/0-1/d/Clawd.app/Contents/MacOS/Clawd"));
        desk.sys.refresh_hooks();
        assert!(desk.sys.set_hooks(true).unwrap_err().contains("Programme"));
        assert!(desk.sys.set_autostart(true).unwrap_err().contains("Programme"));
        assert_eq!(desk.claude_settings(), before);
        desk.sys.set_hooks(false).unwrap(); // austragen geht von überall
        assert!(!desk.sys.hooks_installed());
    }

    #[test]
    fn settings_have_their_own_file() {
        let mut desk = Desk::new("einstellungen");
        assert_eq!(desk.sys.load_settings(), Settings::default());
        let two = Settings { pet_count: 2, ..Settings::default() };
        desk.sys.save_settings(&two);
        assert_eq!(desk.sys.load_settings(), two);
        assert!(desk.dir.join("Clawd/settings.json").exists());
        assert_eq!(desk.sys.lock_file(), Some(desk.dir.join("Clawd/clawd.lock")));
    }

    #[test]
    fn first_settings_come_from_the_swift_app() {
        let name = format!("local.clawd.test-{}", std::process::id());
        let suite = NSString::from_str(&name);
        let store = NSUserDefaults::initWithSuiteName(NSUserDefaults::alloc(), Some(&suite)).unwrap();
        store.setInteger_forKey(3, &NSString::from_str("petCount"));
        store.setDouble_forKey(7.0, &NSString::from_str("unit"));
        store.setBool_forKey(false, &NSString::from_str("walkOnWindows"));
        let found = swift_settings(&name);
        store.removePersistentDomainForName(&suite);
        let expected = Settings { pet_count: 3, unit: 7.0, walk_on_windows: false, ..Settings::default() };
        assert_eq!(found, expected);
    }
}
