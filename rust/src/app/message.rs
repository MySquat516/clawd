//! Was über den Nachrichtenweg zum laufenden Clawd kommt: eine Zeile pro Nachricht.
//!
//! `clawd --hook` schickt einen Schritt von Claude Code, ein zweiter Start schickt `call` (alle
//! Clawds kommen zum Mauszeiger). Alles andere wird still verworfen.

use crate::core::claude::ClaudeEvent;

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Claude(ClaudeEvent),
    /// Ein zweiter Start: alle zu mir rufen.
    Call,
}

/// Längere Zeilen sind nie von Clawd und werden verworfen.
pub const MAX_LINE: usize = 4096;

impl Message {
    pub fn parse(line: &str) -> Option<Message> {
        let line = line.trim();
        if line.len() > MAX_LINE {
            return None;
        }
        if line == "call" {
            return Some(Message::Call);
        }
        ClaudeEvent::from_line(line).map(Message::Claude)
    }

    pub fn line(&self) -> String {
        match self {
            Message::Claude(event) => event.to_line(),
            Message::Call => "call".to_string(),
        }
    }
}

/// Der Name der Pipe unter Windows: einer pro Benutzer, ohne Zeichen, die im Namen stören könnten.
pub fn pipe_name(user: &str) -> String {
    let keep = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    let safe: String = user.chars().map(|c| if keep(c) { c } else { '_' }).collect();
    format!(r"\\.\pipe\clawd-desktop-buddy-{safe}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::claude::EventKind;

    #[test]
    fn lines_round_trip() {
        let event = ClaudeEvent::new(EventKind::ToolStart, "s1", Some("Read"));
        let line = Message::Claude(event.clone()).line();
        assert_eq!(Message::parse(&line), Some(Message::Claude(event.clone())));
        assert_eq!(Message::parse(&format!("{line}\r\n")), Some(Message::Claude(event)), "Zeilenende stört nicht");
    }

    #[test]
    fn call_line() {
        assert_eq!(Message::Call.line(), "call");
        assert_eq!(Message::parse("call\n"), Some(Message::Call));
    }

    #[test]
    fn garbage_is_ignored() {
        for bad in ["", "{}", "{\"kind\":", "callx", "\u{0}", "{\"kind\":\"fliegen\",\"session\":\"s\"}"] {
            assert_eq!(Message::parse(bad), None, "{bad:?}");
        }
        let long = format!("{{\"kind\":\"prompt\",\"session\":\"{}\"}}", "x".repeat(5000));
        assert_eq!(Message::parse(&long), None, "überlange Zeilen fallen weg");
    }

    #[test]
    fn pipe_name_is_per_user_and_safe() {
        assert_eq!(pipe_name("Leon"), r"\\.\pipe\clawd-desktop-buddy-Leon");
        assert_eq!(pipe_name(r"Mein Name\x"), r"\\.\pipe\clawd-desktop-buddy-Mein_Name_x");
        assert_ne!(pipe_name("a"), pipe_name("b"));
    }
}
