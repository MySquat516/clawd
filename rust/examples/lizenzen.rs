//! Schreibt `LIZENZEN.txt`: die Lizenztexte aller Bausteine, die in Clawd.exe stecken, und der Schrift.
//! Die ZIP-Datei für Windows legt sie bei, denn das verlangen die Lizenzen.
//!
//! `cargo run --example lizenzen` schreibt die Datei neu, mit `-- --check` prüft es nur, ob sie stimmt.
//! Die Lizenzen der Standardbibliothek von Rust legt `pack.ps1` aus der benutzten Rust-Version dazu.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, ExitCode};

const TARGETS: [&str; 2] = ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"];
const LINE: &str = "------------------------------------------------------------------------------";

fn main() -> ExitCode {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let path = root.join("LIZENZEN.txt");
    let text = match text(root) {
        Ok(text) => text,
        Err(message) => {
            eprintln!("{message}");
            return ExitCode::FAILURE;
        }
    };
    if std::env::args().any(|a| a == "--check") {
        let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
        if file != text {
            eprintln!("LIZENZEN.txt ist veraltet. Neu schreiben mit: cargo run --example lizenzen");
            return ExitCode::FAILURE;
        }
        println!("LIZENZEN.txt stimmt.");
    } else if let Err(e) = std::fs::write(&path, text) {
        eprintln!("Konnte {} nicht schreiben: {e}", path.display());
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

fn text(root: &Path) -> Result<String, String> {
    // Lizenztext → die Bausteine, die ihn mitbringen; viele teilen sich denselben.
    let mut licenses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for target in TARGETS {
        for (name, dir) in crates(root, target)? {
            let license = license_text(Path::new(&dir)).ok_or(format!("Kein Lizenztext für {name} in {dir}"))?;
            licenses.entry(license).or_default().insert(name);
        }
    }
    let font = std::fs::read_to_string(root.join("assets/fonts/OFL.txt")).map_err(|e| format!("OFL.txt: {e}"))?;

    let mut sections: Vec<(String, String)> = licenses
        .into_iter()
        .map(|(license, names)| (names.into_iter().collect::<Vec<_>>().join(", "), license))
        .collect();
    sections.sort();
    sections.insert(0, ("JetBrains Mono (die Schrift in den Sprechblasen)".into(), tidy(&font)));
    let mut out = String::from(
        "Clawd selbst steht unter der MIT-Lizenz (siehe Clawd.txt).\n\
         In Clawd.exe stecken außerdem diese freien Bausteine. Danke an alle, die sie geschrieben haben!\n\
         Die Lizenzen der Standardbibliothek von Rust liegen im Ordner Rust.\n",
    );
    for (names, license) in sections {
        out += &format!("\n{LINE}\n{names}\n{LINE}\n\n{license}\n");
    }
    Ok(out)
}

/// Name mit Version und Ordner aller Bausteine, die für `target` ins Programm kommen. Makros (`serde_derive`
/// und was sie brauchen) laufen nur beim Bauen und zählen nicht.
fn crates(root: &Path, target: &str) -> Result<Vec<(String, String)>, String> {
    let output = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--locked", "--filter-platform", target])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    let data: Value = serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let string = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let packages: BTreeMap<String, Value> =
        list(&data["packages"]).into_iter().map(|p| (string(&p["id"]), p)).collect();
    let nodes: BTreeMap<String, Value> =
        list(&data["resolve"]["nodes"]).into_iter().map(|n| (string(&n["id"]), n)).collect();
    let is_macro = |id: &String| {
        list(&packages[id]["targets"]).iter().any(|t| list(&t["kind"]).iter().any(|k| k == "proc-macro"))
    };

    let own = string(&data["resolve"]["root"]);
    let mut seen = BTreeSet::from([own.clone()]);
    let mut open = vec![own.clone()];
    while let Some(id) = open.pop() {
        for dep in list(&nodes[&id]["deps"]) {
            let to = string(&dep["pkg"]);
            let normal = list(&dep["dep_kinds"]).iter().any(|k| k["kind"].is_null());
            if normal && !is_macro(&to) && seen.insert(to.clone()) {
                open.push(to);
            }
        }
    }
    seen.remove(&own);
    let found = seen.iter().map(|id| {
        let p = &packages[id];
        let dir = Path::new(p["manifest_path"].as_str()?).parent()?;
        Some((format!("{} {}", p["name"].as_str()?, p["version"].as_str()?), dir.display().to_string()))
    });
    found.collect::<Option<_>>().ok_or_else(|| "cargo metadata: unerwarteter Aufbau".into())
}

/// Der Lizenztext eines Bausteins; wo es mehrere zur Wahl gibt, die MIT-Lizenz.
fn license_text(dir: &Path) -> Option<String> {
    let mut names: Vec<String> =
        std::fs::read_dir(dir).ok()?.filter_map(|e| e.ok()?.file_name().into_string().ok()).collect();
    names.retain(|n| n.to_lowercase().starts_with("licen"));
    names.sort_by_key(|n| (!n.to_lowercase().contains("mit"), n.clone()));
    Some(tidy(&std::fs::read_to_string(dir.join(names.first()?)).ok()?))
}

/// Ohne Windows-Zeilenenden, Leerzeichen am Zeilenende und leere Zeilen am Rand.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().map(str::trim_end).collect();
    lines.join("\n").trim_matches('\n').to_string()
}
