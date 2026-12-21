//! Was die App unter Windows vom System braucht: Einstellungen in `%APPDATA%\Clawd\settings.json`,
//! Clawds Einträge in Claude Codes Einstellungen und den Start beim Anmelden.

use super::autostart;
use crate::app::System;
use crate::core::hooks::{self, claude_settings_path, cmd_path, is_current, set_installed, windows_command};
use crate::core::settings::Settings;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub struct WinSystem {
    settings: Option<PathBuf>,
    /// Wo Clawd.exe gerade liegt.
    exe: Option<String>,
    /// Claude Codes `settings.json`.
    claude: Option<PathBuf>,
    /// `cmd.exe`, über das Claude Code Clawd aufruft.
    cmd: String,
}

impl WinSystem {
    pub fn new() -> WinSystem {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        let settings = var("APPDATA").map(|dir| PathBuf::from(dir).join("Clawd").join("settings.json"));
        let exe = std::env::current_exe().ok().map(|p| p.display().to_string());
        let config = var("CLAUDE_CONFIG_DIR");
        let claude = var("USERPROFILE").map(|home| claude_settings_path(config.as_deref(), Path::new(&home)));
        let cmd = cmd_path(var("COMSPEC").as_deref(), var("SystemRoot").as_deref());
        WinSystem { settings, exe, claude, cmd }
    }

    /// Die gemerkten Einstellungen; ohne Datei die Standardwerte.
    pub fn load_settings(&self) -> Settings {
        self.settings.as_deref().map(Settings::load).unwrap_or_default()
    }

    /// Steht Clawd im Autostart, aber mit einem alten Pfad (Clawd wurde verschoben): neu eintragen.
    pub fn refresh_autostart(&mut self) {
        if let Some(exe) = &self.exe
            && autostart::enabled(&autostart::SYSTEM)
            && autostart::entry(&autostart::SYSTEM) != Some(autostart::command(exe))
            && let Err(e) = autostart::set(&autostart::SYSTEM, true, exe)
        {
            crate::app::log::line(&e);
        }
    }

    /// Die Hook-Ereignisse, die gerade Clawd aufrufen (für `--claude-hooks status`).
    pub fn hook_events(&self) -> Vec<String> {
        self.claude_root().map(|root| hooks::installed_events(&root)).unwrap_or_default()
    }

    fn claude_file(&self) -> Result<&Path, String> {
        let missing = "Claude Codes Einstellungen sind nicht zu finden (USERPROFILE fehlt).";
        self.claude.as_deref().ok_or_else(|| missing.to_string())
    }

    fn claude_root(&self) -> Option<Value> {
        let text = std::fs::read_to_string(self.claude.as_deref()?).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Der Eintrag, über den Claude Code dieses Clawd.exe aufruft.
    fn hook_entry(&self) -> Result<Value, String> {
        let exe = self.exe.as_deref().ok_or("Der eigene Programmpfad ist unbekannt.")?;
        windows_command(exe, &self.cmd).map(|command| command.entry())
    }
}

impl System for WinSystem {
    fn save_settings(&mut self, settings: &Settings) {
        if let Some(path) = &self.settings
            && let Err(e) = settings.save(path)
        {
            crate::app::log::line(&e);
        }
    }

    fn hooks_installed(&mut self) -> bool {
        !self.hook_events().is_empty()
    }

    fn set_hooks(&mut self, on: bool) -> Result<(), String> {
        let file = self.claude_file()?;
        // Austragen braucht keinen gültigen Eintrag: Es geht nach der Markierung.
        let entry = if on { self.hook_entry()? } else { Value::Null };
        set_installed(file, on, &entry)
    }

    fn refresh_hooks(&mut self) {
        let (Ok(entry), Some(root), Ok(file)) = (self.hook_entry(), self.claude_root(), self.claude_file()) else {
            return;
        };
        if !is_current(&root, &entry)
            && let Err(e) = set_installed(file, true, &entry)
        {
            crate::app::log::line(&e);
        }
    }

    fn autostart(&mut self) -> bool {
        autostart::enabled(&autostart::SYSTEM)
    }

    fn set_autostart(&mut self, on: bool) -> Result<(), String> {
        let exe = self.exe.as_deref().ok_or("Der eigene Programmpfad ist unbekannt.")?;
        autostart::set(&autostart::SYSTEM, on, exe)
    }
}
