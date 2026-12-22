//! Clawds Einträge in Claude Codes Einstellungen (Port von `ClaudeHook` aus Clawd.swift).
//!
//! Clawd fasst nur eigene Einträge an: Sie tragen die Markierung `MARKER` im Befehl oder in seinen
//! Argumenten. Alles andere in der Datei bleibt, wie es ist, auch die Reihenfolge. Bevor Clawd sich
//! einträgt, sichert er den Inhalt nach `settings.json.clawd-backup`, und eine Datei, die sich nicht
//! lesen lässt, wird nie überschrieben.

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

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

/// Wie Claude Code Clawd aufruft.
#[derive(Clone, Debug, PartialEq)]
pub enum HookCommand {
    /// Eine Zeile für die Shell (macOS und Linux: `sh -c`); die Markierung steht am Ende.
    Shell(String),
    /// Claude Codes Exec-Form: ein Programm mit Argumenten, ganz ohne Shell.
    Exec { program: String, args: Vec<String> },
}

impl HookCommand {
    /// Der Eintrag in `settings.json`.
    pub fn entry(&self) -> Value {
        match self {
            HookCommand::Shell(line) => json!({"type": "command", "command": line, "timeout": 5}),
            HookCommand::Exec { program, args } => {
                json!({"type": "command", "command": program, "args": args, "timeout": 5})
            }
        }
    }
}

/// Der Befehl für macOS und Linux: liest seine Eingabe auch dann, wenn Clawd fehlt, und scheitert nie.
/// Ein `'` im Pfad würde die Anführungszeichen sprengen und wird abgelehnt.
pub fn unix_command(exe: &str) -> Result<HookCommand, String> {
    if exe.contains('\'') {
        return Err(format!("Clawds Pfad enthält ein Hochkomma und lässt sich so nicht eintragen: {exe}"));
    }
    Ok(HookCommand::Shell(format!(
        "if [ -x '{exe}' ]; then '{exe}' --hook 2>/dev/null; else cat > /dev/null; fi; exit 0 {MARKER}"
    )))
}

/// Der Befehl für Windows, in der Exec-Form über cmd.exe: `if exist` hält ihn still, wenn Clawd fehlt, und
/// `more` liest dann Claudes Eingabe, damit Claude Code nie in eine geschlossene Leitung schreibt (wie `cat`
/// am Mac). Eine Shell-Form liefe ohne Git Bash in PowerShell, und dort kann ein scheiternder
/// PreToolUse-Hook Claude blockieren. Zeichen, die cmd umdeuten würde, werden abgelehnt: `%` und `!` immer,
/// Klammern und andere nur ohne Leerzeichen im Pfad, denn mit Leerzeichen steht er in Anführungszeichen
/// (so bei `Clawd-windows-x64 (1)`, dem zweiten Download).
pub fn windows_command(exe: &str, cmd: &str) -> Result<HookCommand, String> {
    let quoted = exe.contains([' ', '\t']);
    let special = |c: &char| "%!\"|<>".contains(*c) || !quoted && "^&(),;=".contains(*c);
    if let Some(bad) = exe.chars().find(special) {
        return Err(format!(
            "Clawds Pfad enthält das Zeichen „{bad}“ und lässt sich so nicht eintragen: {exe}\n\
             Leg Clawd.exe bitte in einen Ordner ohne Sonderzeichen."
        ));
    }
    let args = ["/d", "/c", "if", "exist", exe, "(", exe, "--hook", MARKER, ")", "else", "(", "more", ">nul", ")"];
    Ok(HookCommand::Exec { program: cmd.to_string(), args: args.map(str::to_string).to_vec() })
}

/// Wo cmd.exe liegt: `COMSPEC`, wenn es auf cmd.exe zeigt, sonst im System-Ordner von Windows.
pub fn cmd_path(comspec: Option<&str>, system_root: Option<&str>) -> String {
    if let Some(c) = comspec.filter(|c| c.to_ascii_lowercase().ends_with("cmd.exe")) {
        return c.to_string();
    }
    let root = system_root.filter(|r| !r.is_empty()).unwrap_or(r"C:\Windows");
    format!(r"{}\System32\cmd.exe", root.trim_end_matches(['\\', '/']))
}

/// Claude Codes Einstellungen: `CLAUDE_CONFIG_DIR` (mit `~` für den Benutzerordner), sonst `~/.claude`.
pub fn claude_settings_path(config_dir: Option<&str>, home: &Path) -> PathBuf {
    let dir = match config_dir.filter(|d| !d.is_empty()) {
        Some("~") => home.to_path_buf(),
        Some(d) => match d.strip_prefix("~/").or_else(|| d.strip_prefix("~\\")) {
            Some(rest) => home.join(rest),
            None => PathBuf::from(d),
        },
        None => home.join(".claude"),
    };
    dir.join("settings.json")
}

fn is_ours(entry: &Value) -> bool {
    let marked = |v: &Value| v.as_str().is_some_and(|t| t.contains(MARKER));
    entry.get("command").is_some_and(marked)
        || entry.get("args").and_then(Value::as_array).is_some_and(|args| args.iter().any(marked))
}

/// Eine Liste aus lauter Objekten (wie `[[String: Any]]` in der Swift-App), sonst `None`.
fn object_list(value: &Value) -> Option<&Vec<Value>> {
    value.as_array().filter(|list| list.iter().all(Value::is_object))
}

/// `root` mit Clawds Einträgen hinzugefügt oder entfernt; alles andere bleibt genau so.
pub fn edited_settings(root: &Value, install: bool, entry: &Value) -> Value {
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

/// Steht in jedem Ereignis aus `EVENTS` genau `entry` und sonst kein eigener Eintrag? Dann braucht es nach
/// einem Umzug von Clawd nichts neu einzutragen.
pub fn is_current(root: &Value, entry: &Value) -> bool {
    let Some(hooks) = root.get("hooks").and_then(Value::as_object) else { return false };
    let ours = |groups: &Value| -> Vec<Value> {
        let entries = groups.as_array().into_iter().flatten().filter_map(|g| g.get("hooks").and_then(Value::as_array));
        entries.flatten().filter(|e| is_ours(e)).cloned().collect()
    };
    let every_event = EVENTS.iter().all(|(name, _)| hooks.get(*name).is_some_and(|g| ours(g) == [entry.clone()]));
    every_event && hooks.values().flat_map(ours).all(|e| e == *entry)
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

/// Was `--claude-hooks` antwortet.
pub fn status_line(events: &[String]) -> String {
    if events.is_empty() {
        return "Claude-Code-Hooks: aus".to_string();
    }
    format!("Claude-Code-Hooks: an ({} Ereignisse: {})", events.len(), events.join(", "))
}

/// Die Clawd-Programme, die in den Einträgen für die Shell stehen, jedes einmal und sortiert. Auf dem Mac
/// kann das eine andere Fassung von Clawd sein, die noch da ist und ihre Einträge behalten soll.
pub fn shell_programs(root: &Value) -> Vec<String> {
    let program = |entry: &Value| {
        let rest = entry.get("command")?.as_str()?.strip_prefix("if [ -x '")?;
        Some(rest.split_once("' ]; then '")?.0.to_string())
    };
    let groups = root.get("hooks").and_then(Value::as_object).into_iter().flat_map(|hooks| hooks.values());
    let entries = groups
        .flat_map(|groups| groups.as_array().into_iter().flatten())
        .flat_map(|group| group.get("hooks").and_then(Value::as_array).into_iter().flatten());
    let programs: BTreeSet<String> = entries.filter(|e| is_ours(e)).filter_map(program).collect();
    programs.into_iter().collect()
}

/// Liegt Clawd an einem Ort, den man eintragen darf? Eine geladene App, die nie bewegt wurde, startet macOS
/// aus einem Ordner mit zufälligem Namen, den es beim nächsten Mal nicht mehr gibt.
pub fn fixed_place(exe: &str) -> Result<(), String> {
    if exe.contains("/AppTranslocation/") {
        return Err("Clawd liegt noch dort, wohin er heruntergeladen wurde. Beende ihn, zieh Clawd im Finder in \
                    den Ordner „Programme“ und starte ihn von dort. Dann geht es."
            .to_string());
    }
    Ok(())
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

/// Liest Claude Codes Einstellungen, auch mit einem UTF-8-BOM am Anfang (Windows PowerShell 5 schreibt eines).
pub fn parse_settings(data: &[u8]) -> serde_json::Result<Value> {
    serde_json::from_slice(data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data))
}

/// Trägt Clawds Hooks in die Datei ein oder aus.
pub fn set_installed(settings: &Path, on: bool, entry: &Value) -> Result<(), String> {
    let shown = settings.display();
    let original = match fs::read(settings) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(format!("Konnte {shown} nicht lesen ({e}). Die Datei bleibt unverändert.")),
    };
    let root = match &original {
        Some(data) => {
            let value = parse_settings(data)
                .map_err(|e| format!("{shown} ist kein gültiges JSON ({e}). Die Datei bleibt unverändert."))?;
            if !value.is_object() {
                return Err(format!("{shown} enthält kein JSON-Objekt. Die Datei bleibt unverändert."));
            }
            value
        }
        None if !on => return Ok(()),
        None => Value::Object(Map::new()),
    };

    let edited = edited_settings(&root, on, entry);
    match &original {
        Some(data) => {
            if edited == root {
                return Ok(());
            }
            let backup = settings.with_file_name(format!(
                "{}.clawd-backup",
                settings.file_name().and_then(|n| n.to_str()).unwrap_or("settings.json")
            ));
            // Sie hält den letzten Stand ohne Clawd: Umtragen und Austragen überschreiben sie nicht.
            if installed_events(&root).is_empty() || !backup.exists() {
                fs::write(&backup, data)
                    .map_err(|e| format!("Konnte die Sicherung {} nicht schreiben ({e}).", backup.display()))?;
            }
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
    const WIN_EXE: &str = r"C:\Users\Mein Name\Clawd\Clawd.exe";
    const CMD: &str = r"C:\Windows\System32\cmd.exe";

    fn command() -> Value {
        unix_command(EXE).unwrap().entry()
    }

    fn windows() -> Value {
        windows_command(WIN_EXE, CMD).unwrap().entry()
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
            .filter(is_ours)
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
        let HookCommand::Shell(c) = unix_command(EXE).unwrap() else { panic!("macOS nimmt die Shell-Form") };
        assert!(c.contains(&format!("'{EXE}' --hook")) && c.contains("exit 0") && c.ends_with(MARKER));
        assert!(unix_command("/tmp/O'Brien/clawd").is_err(), "ein ' im Pfad wird abgelehnt");
    }

    #[test]
    fn unix_entry_is_unchanged() {
        let line =
            format!("if [ -x '{EXE}' ]; then '{EXE}' --hook 2>/dev/null; else cat > /dev/null; fi; exit 0 {MARKER}");
        let wanted = json!({"type": "command", "command": line, "timeout": 5});
        assert_eq!(json_text(&command()), json_text(&wanted), "für macOS Byte für Byte wie bisher");
    }

    #[test]
    fn windows_entry_runs_clawd_through_cmd() {
        let entry = windows();
        assert_eq!(entry["command"], CMD);
        let run = ["(", WIN_EXE, "--hook", MARKER, ")"];
        let args = [&["/d", "/c", "if", "exist", WIN_EXE][..], &run, &["else", "(", "more", ">nul", ")"]].concat();
        assert_eq!(entry["args"], json!(args), "fehlt Clawd.exe, liest `more` Claudes Eingabe (wie `cat` am Mac)");
        assert_eq!(entry["timeout"], 5);
        assert!(entry.get("shell").is_none(), "keine Shell: weder Git Bash noch PowerShell");
        assert!(is_ours(&entry), "die Markierung steht in den Argumenten");
    }

    #[test]
    fn quoted_paths_may_hold_special_characters() {
        // Mit Leerzeichen setzt Claude Code den Pfad in Anführungszeichen, dann deutet cmd diese Zeichen nicht um.
        for good in [WIN_EXE, r"C:\Clawd-windows-x64 (1)\Clawd.exe", r"C:\a & b,c;d=e^f\Clawd.exe"] {
            assert!(windows_command(good, CMD).is_ok(), "{good}");
        }
        for bad in ["x(1)", "a&b", "a^b", "a,b", "a;b", "a=b"] {
            assert!(windows_command(&format!(r"C:\{bad}\Clawd.exe"), CMD).is_err(), "ohne Anführungszeichen: {bad}");
        }
        for bad in [r"C:\100%\Clawd.exe", r"C:\100 % x\Clawd.exe", r"C:\a!b\x.exe", r"C:\a ! b\x.exe"] {
            assert!(windows_command(bad, CMD).is_err(), "auch in Anführungszeichen: {bad}");
        }
    }

    /// Der ganze Weg mit dem echten cmd.exe, so gestartet wie von Claude Code (Programm und Argumente).
    #[cfg(windows)]
    #[test]
    fn cmd_runs_the_hook_from_a_download_folder() {
        use std::io::Write;
        use std::process::{Command, Stdio};
        let dir = temp_dir("download").join("Clawd-windows-x64 (1) & mehr");
        fs::create_dir_all(&dir).unwrap();
        // Statt Clawd.exe eine Stapeldatei, die zeigt, dass und womit sie lief.
        let exe = dir.join("Clawd.cmd");
        fs::write(&exe, "@echo %1 %2>\"%~dp0lief.txt\"\r\n@more >nul\r\n").unwrap();
        let Ok(HookCommand::Exec { program, args }) =
            windows_command(&exe.display().to_string(), &cmd_path(None, std::env::var("SystemRoot").ok().as_deref()))
        else {
            panic!("der Pfad wird abgelehnt")
        };
        let run = || {
            let pipe = || Stdio::piped();
            let mut child =
                Command::new(&program).args(&args).stdin(pipe()).stdout(pipe()).stderr(pipe()).spawn().unwrap();
            child.stdin.take().unwrap().write_all(&vec![b'x'; 200_000]).expect("die Eingabe wird gelesen");
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success(), "{out:?}");
            assert!(out.stdout.is_empty() && out.stderr.is_empty(), "still: {out:?}");
        };
        run();
        assert_eq!(fs::read_to_string(dir.join("lief.txt")).unwrap().trim(), format!("--hook \"{MARKER}\""));
        fs::remove_file(&exe).unwrap();
        fs::remove_file(dir.join("lief.txt")).unwrap();
        run();
        assert!(!dir.join("lief.txt").exists(), "ohne Clawd bleibt es still");
    }

    #[test]
    fn exec_entries_are_recognized_and_removed() {
        let installed = edited_settings(&original(), true, &windows());
        for (event, _) in EVENTS {
            assert_eq!(clawd_count(&installed, event), 1, "{event}");
        }
        assert_eq!(installed_events(&installed).len(), EVENTS.len());
        assert_eq!(edited_settings(&installed, false, &windows()), original(), "fremde bleiben, eigene gehen");
        let switched = edited_settings(&installed, true, &command());
        for (event, _) in EVENTS {
            assert_eq!(clawd_count(&switched, event), 1, "ein Wechsel der Form ersetzt statt zu verdoppeln: {event}");
        }
    }

    #[test]
    fn is_current_sees_an_old_path() {
        let installed = edited_settings(&original(), true, &windows());
        assert!(is_current(&installed, &windows()));
        let moved = windows_command(r"D:\Neu\Clawd.exe", CMD).unwrap().entry();
        assert!(!is_current(&installed, &moved), "alter Ort");
        assert!(!is_current(&installed, &command()), "andere Form");
        assert!(!is_current(&original(), &windows()), "gar nicht eingetragen");
        let mut partial = installed.clone();
        partial["hooks"].as_object_mut().unwrap().shift_remove("Stop");
        assert!(!is_current(&partial, &windows()), "ein Ereignis fehlt");
    }

    #[test]
    fn claude_settings_path_honours_config_dir() {
        let home = Path::new("/home/leon");
        let default = PathBuf::from("/home/leon/.claude/settings.json");
        assert_eq!(claude_settings_path(None, home), default);
        assert_eq!(claude_settings_path(Some(""), home), default);
        assert_eq!(claude_settings_path(Some("/etc/claude"), home), PathBuf::from("/etc/claude/settings.json"));
        assert_eq!(claude_settings_path(Some("~/cc"), home), PathBuf::from("/home/leon/cc/settings.json"));
        assert_eq!(claude_settings_path(Some("~"), home), PathBuf::from("/home/leon/settings.json"));
    }

    #[test]
    fn cmd_path_from_the_environment() {
        assert_eq!(cmd_path(Some(r"C:\Windows\system32\CMD.EXE"), None), r"C:\Windows\system32\CMD.EXE");
        assert_eq!(cmd_path(Some(r"C:\tools\tcc.exe"), Some(r"D:\Win")), r"D:\Win\System32\cmd.exe");
        assert_eq!(cmd_path(None, Some("")), r"C:\Windows\System32\cmd.exe");
        assert_eq!(cmd_path(None, None), r"C:\Windows\System32\cmd.exe");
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
    fn backup_keeps_the_state_without_clawd() {
        let dir = temp_dir("backup-kept");
        let settings = dir.join("settings.json");
        let backup = || fs::read_to_string(dir.join("settings.json.clawd-backup")).unwrap();
        let before = "{ \"theme\": \"dark\" }";
        fs::write(&settings, before).unwrap();
        set_installed(&settings, true, &windows()).unwrap();
        let moved = windows_command(r"D:\Clawd\Clawd.exe", CMD).unwrap().entry();
        set_installed(&settings, true, &moved).unwrap();
        assert_eq!(backup(), before, "ein neuer Ort überschreibt sie nicht");
        set_installed(&settings, false, &moved).unwrap();
        assert_eq!(backup(), before, "Austragen auch nicht");

        let changed = "{ \"theme\": \"light\" }";
        fs::write(&settings, changed).unwrap();
        set_installed(&settings, true, &windows()).unwrap();
        assert_eq!(backup(), changed, "beim nächsten Eintragen zählt der neue Stand");

        fs::remove_file(dir.join("settings.json.clawd-backup")).unwrap();
        let with_clawd = fs::read_to_string(&settings).unwrap();
        set_installed(&settings, false, &windows()).unwrap();
        assert_eq!(backup(), with_clawd, "ohne Sicherung lieber diese als keine");
    }

    #[test]
    fn a_byte_order_mark_is_fine() {
        // Windows PowerShell 5 speichert UTF-8 mit diesem Zeichen am Anfang.
        let dir = temp_dir("bom");
        let settings = dir.join("settings.json");
        fs::write(&settings, "\u{feff}{\"theme\":\"dark\"}").unwrap();
        set_installed(&settings, true, &windows()).unwrap();
        let now = parse_settings(&fs::read(&settings).unwrap()).unwrap();
        assert_eq!((now["theme"].as_str(), installed_events(&now).len()), (Some("dark"), 7));
        assert_eq!(parse_settings(b"\xef\xbb\xbf{\"a\":1}").unwrap(), json!({"a": 1}));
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

    #[test]
    fn shell_programs_name_the_called_clawds() {
        let with = |exe: &str| edited_settings(&json!({}), true, &unix_command(exe).unwrap().entry());
        assert_eq!(shell_programs(&with(EXE)), [EXE]);
        let spaces = "/Users/ich/Meine Apps/Clawd.app/Contents/MacOS/Clawd";
        assert_eq!(shell_programs(&with(spaces)), [spaces], "Leerzeichen im Pfad");

        let mut mixed = with(EXE);
        mixed["hooks"]["Stop"] = with(spaces)["hooks"]["Stop"].clone();
        assert_eq!(shell_programs(&mixed), [EXE, spaces], "jedes einmal, sortiert");

        assert!(shell_programs(&original()).is_empty(), "fremde Befehle zählen nicht");
        assert!(shell_programs(&json!({})).is_empty());
        assert!(shell_programs(&edited_settings(&json!({}), true, &windows())).is_empty(), "Exec-Form");
    }

    #[test]
    fn a_random_folder_is_no_fixed_place() {
        // So startet macOS eine App, die noch da liegt, wohin der Browser sie geladen hat.
        let random = "/private/var/folders/ab/T/AppTranslocation/0-1-2/d/Clawd.app/Contents/MacOS/Clawd";
        assert!(fixed_place(random).unwrap_err().contains("Programme"));
        for good in [EXE, "/Volumes/Clawd/Clawd.app/Contents/MacOS/Clawd", "/opt/clawd"] {
            assert_eq!(fixed_place(good), Ok(()), "{good}");
        }
    }

    #[test]
    fn status_line_like_the_mac_app() {
        assert_eq!(status_line(&[]), "Claude-Code-Hooks: aus");
        let events = ["PreToolUse".to_string(), "Stop".to_string()];
        assert_eq!(status_line(&events), "Claude-Code-Hooks: an (2 Ereignisse: PreToolUse, Stop)");
    }
}
