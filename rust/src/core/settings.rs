//! Was Clawd sich bis zum nächsten Start merkt (Port von `Settings` aus Clawd.swift).
//! Die Schlüssel heißen wie in der Mac-App. Lesen ist großzügig: Was fehlt oder nicht passt,
//! bekommt den Standardwert, eine kaputte Datei bringt Clawd nicht zum Absturz.

use serde::Serialize;
use serde_json::Value;
use std::fs;
use std::path::Path;

/// Höchstens so viele Clawds.
pub const MAX_PETS: usize = 12;
/// Die Größen Klein, Mittel und Groß in Punkten pro Rastereinheit.
pub const SIZES: [f64; 3] = [3.0, 5.0, 7.0];

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub pet_count: usize,
    pub unit: f64,
    pub walk_on_windows: bool,
    pub thought_bubbles: bool,
    pub follow_claude: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { pet_count: 1, unit: 5.0, walk_on_windows: true, thought_bubbles: true, follow_claude: true }
    }
}

impl Settings {
    pub fn from_json(text: &str) -> Settings {
        let text = text.trim_start_matches('\u{feff}'); // UTF-8-BOM aus Windows PowerShell
        let map = serde_json::from_str::<Value>(text).unwrap_or_default();
        Settings::from_values(|key| map.get(key).cloned())
    }

    /// Aus einzelnen Werten mit den Namen der Mac-App, woher sie auch kommen.
    pub fn from_values(get: impl Fn(&str) -> Option<Value>) -> Settings {
        let defaults = Settings::default();
        let flag = |key: &str, default: bool| get(key).and_then(|v| v.as_bool()).unwrap_or(default);
        let pet_count = match get("petCount").and_then(|v| v.as_i64()) {
            Some(n) => n.clamp(1, MAX_PETS as i64) as usize,
            None => defaults.pet_count,
        };
        Settings {
            pet_count,
            unit: get("unit").and_then(|v| v.as_f64()).filter(|u| SIZES.contains(u)).unwrap_or(defaults.unit),
            walk_on_windows: flag("walkOnWindows", defaults.walk_on_windows),
            thought_bubbles: flag("thoughtBubbles", defaults.thought_bubbles),
            follow_claude: flag("followClaude", defaults.follow_claude),
        }
    }

    /// Liest die Datei; fehlt sie oder ist sie kaputt, gelten die Standardwerte.
    pub fn load(path: &Path) -> Settings {
        fs::read_to_string(path).map(|text| Settings::from_json(&text)).unwrap_or_default()
    }

    /// Schreibt über eine Zwischendatei und Umbenennen, damit nie eine halbe Datei liegen bleibt.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("Konnte {} nicht anlegen ({e}).", dir.display()))?;
        }
        let temp = path.with_extension("json.tmp");
        fs::write(&temp, self.to_json()).map_err(|e| format!("Konnte {} nicht schreiben ({e}).", temp.display()))?;
        fs::rename(&temp, path).map_err(|e| format!("Konnte {} nicht ersetzen ({e}).", path.display()))
    }

    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("Einstellungen lassen sich immer schreiben");
        text.push('\n');
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_round_trip() {
        let dir = std::env::temp_dir().join(format!("clawd-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("Clawd").join("settings.json");
        let s = Settings { pet_count: 3, unit: 7.0, walk_on_windows: false, ..Settings::default() };
        s.save(&path).unwrap();
        assert_eq!(Settings::load(&path), s);
        assert!(!path.with_extension("json.tmp").exists(), "keine Zwischendatei bleibt liegen");
        Settings::default().save(&path).unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "die alte Datei wird ersetzt");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn load_without_file_gives_defaults() {
        let missing = std::env::temp_dir().join("clawd-gibt-es-nicht").join("settings.json");
        assert_eq!(Settings::load(&missing), Settings::default());
    }

    #[test]
    fn defaults_like_the_mac_app() {
        let d = Settings::default();
        assert_eq!(
            d,
            Settings { pet_count: 1, unit: 5.0, walk_on_windows: true, thought_bubbles: true, follow_claude: true }
        );
    }

    #[test]
    fn round_trip() {
        let s = Settings { pet_count: 3, unit: 7.0, walk_on_windows: false, thought_bubbles: true, follow_claude: false };
        assert_eq!(Settings::from_json(&s.to_json()), s);
    }

    #[test]
    fn keys_like_the_mac_app() {
        let text = Settings::default().to_json();
        for key in ["petCount", "unit", "walkOnWindows", "thoughtBubbles", "followClaude"] {
            assert!(text.contains(&format!("\"{key}\"")), "{key} fehlt in {text}");
        }
        assert!(text.ends_with('\n'));
    }

    #[test]
    fn broken_settings_fall_back() {
        let d = Settings::default();
        assert_eq!(Settings::from_json("{kaputt"), d);
        assert_eq!(Settings::from_json("[]"), d);
        assert_eq!(Settings::from_json(r#"{"petCount":"drei","unit":4,"walkOnWindows":"ja"}"#), d);
        assert_eq!(Settings::from_json(r#"{"petCount":0}"#).pet_count, 1);
        assert_eq!(Settings::from_json(r#"{"petCount":-3}"#).pet_count, 1);
        assert_eq!(Settings::from_json(r#"{"petCount":99}"#).pet_count, MAX_PETS);
        assert_eq!(Settings::from_json(r#"{"unit":3}"#).unit, 3.0);
        assert!(!Settings::from_json(r#"{"followClaude":false}"#).follow_claude);
        assert_eq!(Settings::from_json("\u{feff}{\"petCount\":4}").pet_count, 4, "mit UTF-8-BOM gespeichert");
    }

    #[test]
    fn values_from_the_swift_app() {
        let get = |list: Vec<(&'static str, Value)>| {
            Settings::from_values(move |key| list.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone()))
        };
        let some = vec![("petCount", 3.into()), ("unit", 7.0.into()), ("walkOnWindows", false.into())];
        let expected = Settings { pet_count: 3, unit: 7.0, walk_on_windows: false, ..Settings::default() };
        assert_eq!(get(some), expected);
        assert_eq!(get(vec![]), Settings::default(), "sie wurde nie benutzt");
        assert_eq!(get(vec![("petCount", 99.into())]).pet_count, MAX_PETS);
    }
}
