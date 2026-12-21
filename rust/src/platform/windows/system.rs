//! Was die App unter Windows vom System braucht: Einstellungen in `%APPDATA%\Clawd\settings.json`.
//! Hooks und Autostart kommen mit dem Nachrichtenweg dazu.

use crate::app::System;
use crate::core::settings::Settings;
use std::path::PathBuf;

pub struct WinSystem {
    settings: Option<PathBuf>,
}

impl WinSystem {
    pub fn new() -> WinSystem {
        let settings = std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Clawd").join("settings.json"));
        WinSystem { settings }
    }

    /// Die gemerkten Einstellungen; ohne Datei die Standardwerte.
    pub fn load_settings(&self) -> Settings {
        self.settings.as_deref().map(Settings::load).unwrap_or_default()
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
        false
    }

    fn set_hooks(&mut self, _on: bool) -> Result<(), String> {
        Err("Das Mitdenken bei Claude Code kommt mit dem nächsten Schritt.".to_string())
    }

    fn refresh_hooks(&mut self) {}

    fn autostart(&mut self) -> bool {
        false
    }

    fn set_autostart(&mut self, _on: bool) -> Result<(), String> {
        Err("Der Start beim Anmelden kommt mit dem nächsten Schritt.".to_string())
    }
}
