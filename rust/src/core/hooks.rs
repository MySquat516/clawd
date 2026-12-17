//! Clawds Einträge in Claude Codes Einstellungen (Port von `ClaudeHook` aus Clawd.swift).
//!
//! Clawd fasst nur eigene Einträge an: Sie tragen die Markierung `MARKER` im Befehl. Alles andere
//! in der Datei bleibt, wie es ist, auch die Reihenfolge. Vor jeder Änderung wird der alte Inhalt
//! nach `settings.json.clawd-backup` gesichert, und eine Datei, die sich nicht lesen lässt, wird
//! nie überschrieben.

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::Path;

/// Kennzeichnet Clawds eigene Einträge.
pub const MARKER: &str = "# clawd-desktop-buddy";

/// Die Hook-Ereignisse, auf die Clawd hört, und der Werkzeug-Filter, den jedes braucht.
pub const EVENTS: [(&str, Option<&str>); 7] = [
    ("UserPromptSubmit", None),
    ("PreToolUse", Some("*")),
    ("PostToolUse", Some("*")),
    ("PostToolUseFailure", Some("*")),
    ("Notification", None),
    ("Stop", None),
    ("SessionEnd", None),
];

/// Der Befehl für macOS und Linux: liest seine Eingabe auch dann, wenn Clawd fehlt, und scheitert nie.
/// Ein `'` im Pfad würde die Anführungszeichen sprengen und wird abgelehnt.
pub fn unix_command(exe: &str) -> Result<String, String> {
    if exe.contains('\'') {
        return Err(format!("Clawds Pfad enthält ein Hochkomma und lässt sich so nicht eintragen: {exe}"));
    }
    Ok(format!("if [ -x '{exe}' ]; then '{exe}' --hook 2>/dev/null; else cat > /dev/null; fi; exit 0 {MARKER}"))
}

fn is_ours(entry: &Value) -> bool {
    entry.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(MARKER))
}

/// Eine Liste aus lauter Objekten (wie `[[String: Any]]` in der Swift-App), sonst `None`.
fn object_list(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().filter(|list| list.iter().all(Value::is_object))
}

/// `root` mit Clawds Einträgen hinzugefügt oder entfernt; alles andere bleibt genau so.
pub fn edited_settings(root: &Value, install: bool, command: &str) -> Value {
    let Some(root_map) = root.as_object() else { return root.clone() };
    let mut hooks = root_map.get("hooks").and_then(Value::as_object).cloned().unwrap_or_default();
    let mut changed = false;

    let names: Vec<String> = hooks.keys().cloned().collect();
    for name in names {
        let Some(groups) = hooks.get(&name).and_then(object_list) else { continue };
        let mut kept = Vec::new();
        let mut touched = false;
        for group in groups {
            match group.get("hooks").and_then(object_list) {
                Some(entries) if entries.iter().any(is_ours) => {
                    touched = true;
                    let others: Vec<Value> = entries.iter().filter(|e| !is_ours(e)).cloned().collect();
                    if !others.is_empty() {
                        let mut trimmed = group.clone();
                        trimmed["hooks"] = Value::Array(others);
                        kept.push(trimmed);
                    }
                }
                _ => kept.push(group.clone()),
            }
        }
        if touched {
            changed = true;
            if kept.is_empty() {
                hooks.shift_remove(&name);
            } else {
                hooks.insert(name, Value::Array(kept));
            }
        }
    }

    if install {
        let entry = json!({"type": "command", "command": command, "timeout": 5});
        for (name, matcher) in EVENTS {
            if let Some(existing) = hooks.get(name)
                && object_list(existing).is_none()
            {
                continue; // nicht unsere Sache, das zu reparieren
            }
            let mut group = Map::new();
            if let Some(matcher) = matcher {
                group.insert("matcher".into(), matcher.into());
            }
            group.insert("hooks".into(), json!([entry]));
            let mut list = hooks.get(name).and_then(Value::as_array).cloned().unwrap_or_default();
            list.push(Value::Object(group));
            hooks.insert(name.to_string(), Value::Array(list));
            changed = true;
        }
    }

    if !changed {
        return root.clone();
    }
    let mut result = root_map.clone();
    if hooks.is_empty() {
        result.shift_remove("hooks");
    } else {
        result.insert("hooks".into(), Value::Object(hooks));
    }
    Value::Object(result)
}

/// Die Hook-Ereignisse, die gerade Clawd aufrufen, sortiert.
pub fn installed_events(root: &Value) -> Vec<String> {
    let Some(hooks) = root.get("hooks").and_then(Value::as_object) else { return Vec::new() };
    let mut names: Vec<String> = hooks
        .iter()
        .filter(|(_, groups)| {
            groups.as_array().into_iter().flatten().any(|group| {
                group.get("hooks").and_then(Value::as_array).into_iter().flatten().any(is_ours)
            })
        })
        .map(|(name, _)| name.clone())
        .collect();
    names.sort();
    names
}

/// JSON wie in Claude Codes Einstellungen: 4 Leerzeichen, `"key": value`, Zeilenende am Schluss.
pub fn json_text(value: &Value) -> String {
    let mut out = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut out, formatter);
    value.serialize(&mut serializer).expect("ein JSON-Wert lässt sich immer schreiben");
    let mut text = String::from_utf8(out).expect("serde_json schreibt UTF-8");
    text.push('\n');
    text
}

/// Trägt Clawds Hooks in die Datei ein oder aus.
pub fn set_installed(settings: &Path, on: bool, command: &str) -> Result<(), String> {
    let shown = settings.display();
    let original = match fs::read(settings) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Konnte {shown} nicht lesen ({e}). Die Datei bleibt unverändert.")),
    };
    let root = match &original {
        Some(data) => {
            let value: Value = serde_json::from_slice(data)
                .map_err(|e| format!("{shown} ist kein gültiges JSON ({e}). Die Datei bleibt unverändert."))?;
            if !value.is_object() {
                return Err(format!("{shown} enthält kein JSON-Objekt. Die Datei bleibt unverändert."));
            }
            value
        }
        None if !on => return Ok(()),
        None => Value::Object(Map::new()),
    };

    let edited = edited_settings(&root, on, command);
    match &original {
        Some(data) => {
            if edited == root {
                return Ok(());
            }
            let backup = settings.with_file_name(format!(
                "{}.clawd-backup",
                settings.file_name().and_then(|n| n.to_str()).unwrap_or("settings.json")
            ));
            fs::write(&backup, data).map_err(|e| format!("Konnte die Sicherung {} nicht schreiben ({e}).", backup.display()))?;
        }
        None => {
            if let Some(dir) = settings.parent() {
                fs::create_dir_all(dir).map_err(|e| format!("Konnte {} nicht anlegen ({e}).", dir.display()))?;
            }
        }
    }
    // Erst vollständig daneben schreiben, dann austauschen: So bleibt nie eine halbe Datei zurück.
    let temp = settings.with_extension("json.clawd-new");
    fs::write(&temp, json_text(&edited)).map_err(|e| format!("Konnte {} nicht schreiben ({e}).", temp.display()))?;
    fs::rename(&temp, settings).map_err(|e| format!("Konnte {shown} nicht ersetzen ({e})."))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;
    use std::path::PathBuf;

    const EXE: &str = "/Applications/Clawd.app/Contents/MacOS/Clawd";

    fn command() -> String {
        unix_command(EXE).unwrap()
    }

    fn original() -> Value {
        json!({
            "theme": "dark",
            "hooks": {
                "UserPromptSubmit": [{"hooks": [{"type": "command", "timeout": 5, "command": "other-tool prompt"}]}],
                "Stop": [{"hooks": [{"type": "command", "timeout": 5, "command": "other-tool stop"}]}]
            }
        })
    }

    fn groups(root: &Value, event: &str) -> Vec<Value> {
        root["hooks"][event].as_array().cloned().unwrap_or_default()
    }

    fn clawd_count(root: &Value, event: &str) -> usize {
        groups(root, event)
            .iter()
            .flat_map(|g| g["hooks"].as_array().cloned().unwrap_or_default())
            .filter(|e| e["command"].as_str().unwrap_or("").contains(MARKER))
            .count()
    }

    #[test]
    fn install_keeps_foreign_hooks_first() {
        let installed = edited_settings(&original(), true, &command());
        let prompts = groups(&installed, "UserPromptSubmit");
        assert_eq!(prompts.len(), 2);
        assert_eq!(prompts[0], original()["hooks"]["UserPromptSubmit"][0], "fremder Hook bleibt zuerst und unverändert");
        for (event, _) in EVENTS {
            assert_eq!(clawd_count(&installed, event), 1, "{event}");
        }
        assert_eq!(installed["theme"], "dark", "andere Einstellungen bleiben");
        assert_eq!(groups(&installed, "PreToolUse")[0]["matcher"], "*", "PreToolUse gilt für alle Werkzeuge");
        assert!(groups(&installed, "Stop").last().unwrap().get("matcher").is_none(), "Stop ohne matcher");
        assert_eq!(groups(&installed, "Stop").last().unwrap()["hooks"][0]["timeout"], 5);
    }

    #[test]
    fn twice_gives_no_duplicates_and_removing_restores() {
        let once = edited_settings(&original(), true, &command());
        let twice = edited_settings(&once, true, &command());
        for (event, _) in EVENTS {
            assert_eq!(clawd_count(&twice, event), 1, "{event}");
        }
        let removed = edited_settings(&twice, false, &command());
        assert_eq!(removed, original(), "austragen stellt den Ausgangszustand her");
        assert_eq!(json_text(&removed), json_text(&original()), "auch in derselben Reihenfolge");
    }

    #[test]
    fn empty_settings() {
        assert_eq!(edited_settings(&json!({}), false, &command()), json!({}), "austragen ohne Hooks ändert nichts");
        let fresh = edited_settings(&json!({}), true, &command());
        for (event, _) in EVENTS {
            assert_eq!(clawd_count(&fresh, event), 1, "{event}");
        }
        assert_eq!(edited_settings(&fresh, false, &command()), json!({}), "wieder austragen: leer");
    }

    #[test]
    fn foreign_shapes_are_not_ours_to_fix() {
        let odd = json!({"hooks": {"Stop": "kein Array"}});
        let installed = edited_settings(&odd, true, &command());
        assert_eq!(installed["hooks"]["Stop"], "kein Array");
        assert_eq!(clawd_count(&installed, "Notification"), 1);
    }

    #[test]
    fn installed_events_are_listed() {
        assert!(installed_events(&original()).is_empty());
        let installed = edited_settings(&original(), true, &command());
        let mut names: Vec<String> = EVENTS.iter().map(|(n, _)| n.to_string()).collect();
        names.sort();
        assert_eq!(installed_events(&installed), names);
    }

    #[test]
    fn command_has_path_exit_and_marker() {
        let c = command();
        assert!(c.contains(&format!("'{EXE}' --hook")) && c.contains("exit 0") && c.ends_with(MARKER));
        assert!(unix_command("/tmp/O'Brien/clawd").is_err(), "ein ' im Pfad wird abgelehnt");
    }

    #[test]
    fn key_order_is_kept() {
        let root = json!({"zeta": 1, "hooks": {}, "alpha": 2});
        let text = json_text(&edited_settings(&root, true, &command()));
        let (z, h, a) = (text.find("zeta").unwrap(), text.find("\"hooks\"").unwrap(), text.find("alpha").unwrap());
        assert!(z < h && h < a, "{text}");
    }

    #[test]
    fn json_text_uses_four_spaces() {
        assert_eq!(
            json_text(&json!({"b": 1, "a": {"x": "/p"}})),
            "{\n    \"b\": 1,\n    \"a\": {\n        \"x\": \"/p\"\n    }\n}\n"
        );
        assert!(json_text(&json!({"k": "a \" : b"})).contains(r#""a \" : b""#));
    }

    /// Ein frischer, leerer Ordner für einen Dateitest.
    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("clawd-hooks-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn install_writes_backup_first() {
        let dir = temp_dir("backup");
        let settings = dir.join("settings.json");
        let before = json_text(&original());
        fs::write(&settings, &before).unwrap();
        set_installed(&settings, true, &command()).unwrap();
        assert_eq!(fs::read_to_string(dir.join("settings.json.clawd-backup")).unwrap(), before);
        let now: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(installed_events(&now).len(), 7);
        set_installed(&settings, false, &command()).unwrap();
        assert_eq!(fs::read_to_string(&settings).unwrap(), before);
    }

    #[test]
    fn nothing_to_do_writes_nothing() {
        let dir = temp_dir("noop");
        let settings = dir.join("settings.json");
        fs::write(&settings, "{\"theme\":\"dark\"}").unwrap();
        set_installed(&settings, false, &command()).unwrap();
        assert_eq!(fs::read_to_string(&settings).unwrap(), "{\"theme\":\"dark\"}", "unverändert, auch die Schreibweise");
        assert!(!dir.join("settings.json.clawd-backup").exists());
    }

    #[test]
    fn unreadable_settings_are_left_alone() {
        let dir = temp_dir("broken");
        let settings = dir.join("settings.json");
        fs::write(&settings, "{kaputt").unwrap();
        let err = set_installed(&settings, true, &command()).unwrap_err();
        assert!(err.contains("unverändert"), "{err}");
        assert_eq!(fs::read_to_string(&settings).unwrap(), "{kaputt");
        assert!(!dir.join("settings.json.clawd-backup").exists());
        fs::write(&settings, "[1, 2]").unwrap();
        assert!(set_installed(&settings, true, &command()).is_err(), "kein Objekt");
    }

    #[test]
    fn missing_file_is_created_on_install() {
        let dir = temp_dir("missing");
        let settings = dir.join("neu").join("settings.json");
        set_installed(&settings, true, &command()).unwrap();
        let now: Value = serde_json::from_str(&fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!(installed_events(&now).len(), 7);
    }

    #[test]
    fn missing_file_and_uninstall_does_nothing() {
        let dir = temp_dir("missing-off");
        let settings = dir.join("settings.json");
        set_installed(&settings, false, &command()).unwrap();
        assert!(!settings.exists());
    }
}
