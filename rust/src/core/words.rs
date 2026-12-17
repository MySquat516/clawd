//! Alles, was Clawd sagt, wörtlich wie in der Mac-App (`Words` in Clawd.swift).

/// Claude Codes Kringel, vorwärts und zurück.
pub const SPINNER: &[&str] = &["·", "✢", "✳", "∗", "✻", "✽", "✻", "∗", "✳", "✢"];
/// Denkwörter; „…“ hängt der Aufrufer an.
pub const VERBS: &[&str] = &[
    "Clauding", "Pondering", "Noodling", "Moseying", "Meandering", "Musing",
    "Percolating", "Tinkering", "Cogitating", "Ruminating", "Marinating",
    "Puttering", "Mulling", "Schlepping", "Wibbling", "Vibing", "Brewing",
    "Spelunking", "Frolicking", "Simmering", "Combobulating", "Reticulating",
    "Baking", "Booping", "Concocting", "Conjuring", "Crunching", "Flibbertigibbeting",
    "Hatching", "Honking", "Scheming", "Wizarding",
    // und ein paar auf Deutsch, passend zu „Liest…“ und „Schreibt…“
    "Grübelt", "Tüftelt", "Knobelt", "Brütet", "Sinniert", "Werkelt", "Rätselt", "Wuselt",
    "Fuchst sich rein",
];
pub const GREETINGS: &[&str] = &[
    "Hallo!", "Hi!", "Moin!", "Na?", "Hey!",
    "Servus!", "Huhu!", "Na, du?", "Grüß dich!", "Hallöchen!", "Moin moin!", "Tach!", "Ahoi!",
];
/// Wenn Claude Code fertig ist.
pub const DONE: &[&str] = &["Fertig!", "Geschafft!", "Erledigt!", "Tadaa!", "Fertig, schau mal!"];
/// Wenn Claude Code dich braucht (Frage oder Erlaubnis).
pub const CALLS: &[&str] = &["Claude braucht dich!", "Claude wartet auf dich!", "Du bist dran!", "Psst! Claude fragt was."];
// Kurze Reaktionen auf das, was man mit ihm macht.
pub const CLICKED: &[&str] = &["Hihi!", "Das kitzelt!", "Hey, du!", "Juhu!", "Hehe!", "Oh, hallo!", "Kicher!"];
pub const WOKEN: &[&str] = &[
    "Gääähn…", "Bin wach!", "Hä? Was?", "Nur noch 5 Minuten…", "Ich hab nicht geschlafen!", "Wo bin ich?",
];
pub const LIFTED: &[&str] = &["Huch!", "Hui!", "Lass mich runter!", "Wohin geht’s?", "Ich kann fliegen!"];
pub const THROWN: &[&str] = &["Wuiii!", "Juhuuu!", "Ich fliiiege!", "Huiii!"];
pub const LANDED: &[&str] = &["Uff!", "Autsch!", "Nochmal!", "Puh!", "Gelandet!", "Alles heil!"];

/// Das Bild des Kringels zur Zeit `t`: neun Bilder pro Sekunde.
pub fn spinner_frame(t: f64) -> &'static str {
    SPINNER[(t.max(0.0) * 9.0) as usize % SPINNER.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SWIFT: &str = include_str!("../../../Clawd.swift");

    /// Die Liste `static let <name> = [...]` aus Clawd.swift, ohne Kommentare.
    fn swift_list(name: &str) -> Vec<String> {
        swift_list_in(SWIFT, name)
    }

    fn swift_list_in(swift: &str, name: &str) -> Vec<String> {
        let start = swift.find(&format!("static let {name} = [")).expect(name);
        let mut out = Vec::new();
        // lines() schneidet \n und \r\n ab; die Liste endet mit der Zeile, die auf „]“ endet.
        for line in swift[start..].lines() {
            let line = line.split("//").next().unwrap_or("");
            let mut rest = line;
            while let Some(a) = rest.find('"') {
                let Some(b) = rest[a + 1..].find('"') else { break };
                out.push(rest[a + 1..a + 1 + b].to_string());
                rest = &rest[a + 1 + b + 1..];
            }
            if line.trim_end().ends_with(']') {
                return out;
            }
        }
        panic!("Ende der Liste {name}")
    }

    fn all() -> [(&'static str, &'static [&'static str]); 10] {
        [
            ("spinner", SPINNER),
            ("verbs", VERBS),
            ("greetings", GREETINGS),
            ("done", DONE),
            ("calls", CALLS),
            ("clicked", CLICKED),
            ("woken", WOKEN),
            ("lifted", LIFTED),
            ("thrown", THROWN),
            ("landed", LANDED),
        ]
    }

    #[test]
    fn lists_match_the_mac_app() {
        for (name, list) in all() {
            assert_eq!(list.to_vec(), swift_list(name), "{name}");
        }
        let lens: Vec<usize> = all().iter().map(|(_, l)| l.len()).collect();
        assert_eq!(lens, [10, 41, 13, 5, 4, 7, 6, 5, 4, 6]);
    }

    /// Git holt Clawd.swift unter Windows mit \r\n am Zeilenende.
    #[test]
    fn reads_the_mac_app_with_windows_line_endings() {
        let crlf = SWIFT.replace('\n', "\r\n");
        for (name, list) in all() {
            assert_eq!(list.to_vec(), swift_list_in(&crlf, name), "{name}");
        }
    }

    #[test]
    fn no_duplicates_or_empties() {
        for (name, list) in all().into_iter().skip(1) {
            let mut sorted = list.to_vec();
            sorted.sort_unstable();
            sorted.dedup();
            assert_eq!(sorted.len(), list.len(), "{name} doppelt");
            assert!(!list.contains(&""), "{name} leer");
        }
    }

    #[test]
    fn verbs_have_no_dots() {
        assert!(VERBS.iter().all(|v| !v.ends_with('…')));
    }

    #[test]
    fn spinner_turns_nine_frames_per_second() {
        assert_eq!(spinner_frame(0.0), "·");
        assert_eq!(spinner_frame(1.0 / 9.0 + 0.001), "✢");
        assert_eq!(spinner_frame(10.0 / 9.0 + 0.001), "·");
    }
}
