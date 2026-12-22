//! Claude Code: Was macht Claude gerade? (Port von `ClaudeEvent` und `ClaudeWatch` aus Clawd.swift)
//!
//! Ein Hook ruft `clawd --hook` auf und gibt ihm Claudes JSON. Davon bleiben nur drei Dinge:
//! die Art des Schritts, die Sitzung und das Werkzeug. Nachrichten, Dateiinhalte und Befehle
//! kommen hier nie an.

use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Prompt,
    ToolStart,
    ToolEnd,
    NeedsYou,
    Idle,
    Stop,
    SessionEnd,
}

impl EventKind {
    const ALL: [EventKind; 7] = [
        EventKind::Prompt,
        EventKind::ToolStart,
        EventKind::ToolEnd,
        EventKind::NeedsYou,
        EventKind::Idle,
        EventKind::Stop,
        EventKind::SessionEnd,
    ];

    /// Der Name auf dem Weg zum laufenden Clawd und im Protokoll (wie `Kind.rawValue` in der Swift-App).
    pub fn name(self) -> &'static str {
        match self {
            EventKind::Prompt => "prompt",
            EventKind::ToolStart => "toolStart",
            EventKind::ToolEnd => "toolEnd",
            EventKind::NeedsYou => "needsYou",
            EventKind::Idle => "idle",
            EventKind::Stop => "stop",
            EventKind::SessionEnd => "sessionEnd",
        }
    }

    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }
}

/// Ein Schritt, den Claude Code über einen Hook meldet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClaudeEvent {
    pub kind: EventKind,
    pub session: String,
    pub tool: Option<String>,
}

impl ClaudeEvent {
    pub fn new(kind: EventKind, session: &str, tool: Option<&str>) -> Self {
        Self { kind, session: session.to_string(), tool: tool.map(str::to_string) }
    }

    /// Liest das JSON, das Claude Code einem Hook gibt.
    pub fn from_hook_json(json: &Value) -> Option<Self> {
        let text = |key: &str| json.get(key).and_then(Value::as_str);
        let kind = match text("hook_event_name")? {
            "UserPromptSubmit" => EventKind::Prompt,
            "PreToolUse" => EventKind::ToolStart,
            "PostToolUse" | "PostToolUseFailure" => EventKind::ToolEnd,
            "Notification" => {
                let wants_you = match text("notification_type") {
                    Some(kind) => ["permission_prompt", "elicitation_dialog"].contains(&kind),
                    None => text("message").unwrap_or("").to_lowercase().contains("permission"),
                };
                if wants_you { EventKind::NeedsYou } else { EventKind::Idle }
            }
            "Stop" => EventKind::Stop,
            "SessionEnd" => EventKind::SessionEnd,
            _ => return None,
        };
        let tool = match kind {
            EventKind::ToolStart | EventKind::ToolEnd => text("tool_name"),
            _ => None,
        };
        Some(Self::new(kind, text("session_id").unwrap_or("?"), tool))
    }

    /// Was zum laufenden Clawd geht: nur Art, Sitzung und Werkzeug (wie `userInfo` in der Swift-App).
    pub fn fields(&self) -> Vec<(&'static str, &str)> {
        let mut fields = vec![("kind", self.kind.name()), ("session", self.session.as_str())];
        fields.extend(self.tool.as_deref().map(|tool| ("tool", tool)));
        fields
    }

    pub fn from_fields(get: impl Fn(&str) -> Option<String>) -> Option<Self> {
        Some(Self { kind: EventKind::from_name(&get("kind")?)?, session: get("session")?, tool: get("tool") })
    }

    /// Dasselbe als eine Zeile JSON.
    pub fn to_line(&self) -> String {
        let map: Map<String, Value> = self.fields().into_iter().map(|(k, v)| (k.into(), v.into())).collect();
        Value::Object(map).to_string()
    }

    pub fn from_line(line: &str) -> Option<Self> {
        let json: Value = serde_json::from_str(line.trim()).ok()?;
        Self::from_fields(|key| json.get(key)?.as_str().map(str::to_string))
    }
}

/// Was eine Sitzung gerade tut.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Thinking,
    Tool(String),
    Waiting,
}

#[derive(Clone, Debug)]
struct Session {
    phase: Phase,
    last: f64,
}

/// Claude Code meldet kein Stop, wenn man Esc drückt. Eine Sitzung, die so lange still ist, wird
/// deshalb vergessen; Werkzeuge (ein langer Build) und Rückfragen bekommen mehr Zeit.
pub const QUIET_LIMIT: f64 = 600.0;
pub const BUSY_LIMIT: f64 = 1800.0;

/// Behält jede Claude-Code-Sitzung im Blick, die arbeitet, auf dich wartet oder fertig ist.
#[derive(Default)]
pub struct ClaudeWatch {
    sessions: BTreeMap<String, Session>,
}

impl ClaudeWatch {
    pub fn is_working(&self) -> bool {
        self.sessions.values().any(|s| s.phase != Phase::Waiting)
    }

    pub fn needs_you(&self) -> bool {
        self.sessions.values().any(|s| s.phase == Phase::Waiting)
    }

    pub fn sessions(&self) -> usize {
        self.sessions.len()
    }

    /// Was die arbeitende Sitzung mit der neuesten Meldung gerade tut.
    pub fn activity(&self) -> Option<&Phase> {
        self.sessions
            .values()
            .filter(|s| s.phase != Phase::Waiting)
            .max_by(|a, b| a.last.total_cmp(&b.last))
            .map(|s| &s.phase)
    }

    /// Gibt `true` zurück, wenn eine Sitzung gerade fertig geworden ist.
    pub fn apply(&mut self, event: &ClaudeEvent, now: f64) -> bool {
        let mut set = |phase: Phase| {
            self.sessions.insert(event.session.clone(), Session { phase, last: now });
        };
        match event.kind {
            EventKind::Prompt | EventKind::ToolEnd => set(Phase::Thinking),
            EventKind::ToolStart => {
                let tool = event.tool.clone().unwrap_or_else(|| "?".to_string());
                set(if tool == "AskUserQuestion" { Phase::Waiting } else { Phase::Tool(tool) });
            }
            EventKind::NeedsYou => set(Phase::Waiting),
            EventKind::Idle => {}
            EventKind::Stop => {
                self.sessions.remove(&event.session);
                return true;
            }
            EventKind::SessionEnd => {
                self.sessions.remove(&event.session);
            }
        }
        false
    }

    /// Vergisst still gewordene Sitzungen; `true`, wenn welche wegfielen.
    pub fn prune(&mut self, now: f64) -> bool {
        let before = self.sessions.len();
        self.sessions.retain(|_, s| {
            now - s.last <= if s.phase == Phase::Thinking { QUIET_LIMIT } else { BUSY_LIMIT }
        });
        self.sessions.len() != before
    }
}

/// Die Worte in der Blase für ein Werkzeug; `None` heißt „denkt einfach nach“.
pub fn verb_for_tool(tool: &str) -> Option<&'static str> {
    match tool {
        "Read" | "NotebookRead" => Some("Liest…"),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => Some("Schreibt…"),
        "Bash" | "PowerShell" => Some("Führt Befehl aus…"),
        "Glob" | "Grep" => Some("Sucht…"),
        "WebFetch" | "WebSearch" => Some("Surft…"),
        "TodoWrite" | "Task" | "Agent" => Some("Plant…"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use EventKind::*;

    fn event(v: Value) -> Option<ClaudeEvent> {
        ClaudeEvent::from_hook_json(&v)
    }

    fn ev(kind: EventKind, session: &str, tool: Option<&str>) -> ClaudeEvent {
        ClaudeEvent::new(kind, session, tool)
    }

    #[test]
    fn prompt_keeps_only_the_session() {
        let prompt = event(json!({"hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": "geheim"}));
        assert_eq!(prompt, Some(ev(Prompt, "s1", None)));
    }

    #[test]
    fn secret_prompt_text_is_dropped() {
        let prompt = event(json!({"hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": "geheim"}))
            .unwrap();
        assert!(!format!("{prompt:?} {}", prompt.to_line()).contains("geheim"));
    }

    #[test]
    fn tool_events() {
        let start = event(json!({"hook_event_name": "PreToolUse", "session_id": "s1", "tool_name": "Read",
                                 "tool_input": {"file_path": "/etc/hosts"}}));
        assert_eq!(start, Some(ev(ToolStart, "s1", Some("Read"))));
        assert!(!start.unwrap().to_line().contains("/etc/hosts"));
        for name in ["PostToolUse", "PostToolUseFailure"] {
            let end = event(json!({"hook_event_name": name, "session_id": "s1", "tool_name": "Bash"}));
            assert_eq!(end, Some(ev(ToolEnd, "s1", Some("Bash"))), "{name}");
        }
    }

    #[test]
    fn notifications() {
        let note = |extra: Value| {
            let mut v = json!({"hook_event_name": "Notification", "session_id": "s1"});
            v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            event(v).map(|e| e.kind)
        };
        assert_eq!(note(json!({"notification_type": "permission_prompt"})), Some(NeedsYou));
        assert_eq!(note(json!({"notification_type": "elicitation_dialog"})), Some(NeedsYou));
        assert_eq!(note(json!({"notification_type": "idle_prompt"})), Some(Idle));
        assert_eq!(note(json!({"message": "Claude needs your permission to use Bash"})), Some(NeedsYou));
        assert_eq!(note(json!({"message": "Claude is waiting for your input"})), Some(Idle));
    }

    #[test]
    fn stop_session_end_and_unknown() {
        assert_eq!(event(json!({"hook_event_name": "Stop", "session_id": "s1"})).map(|e| e.kind), Some(Stop));
        assert_eq!(
            event(json!({"hook_event_name": "SessionEnd", "session_id": "s1"})).map(|e| e.kind),
            Some(SessionEnd)
        );
        assert_eq!(event(json!({"hook_event_name": "SubagentStop", "session_id": "s1"})), None);
        assert_eq!(event(json!({"session_id": "s1"})), None);
        assert_eq!(event(json!({"hook_event_name": "Stop"})).map(|e| e.session), Some("?".to_string()));
    }

    #[test]
    fn line_round_trip() {
        for e in [ev(ToolStart, "s1", Some("Read")), ev(Stop, "a b \"c\"", None), ev(Idle, "x", None)] {
            assert_eq!(ClaudeEvent::from_line(&e.to_line()), Some(e.clone()));
            assert!(!e.to_line().contains('\n'));
        }
        assert_eq!(ClaudeEvent::from_line("Quatsch"), None);
        assert_eq!(ClaudeEvent::from_line(r#"{"kind":"fliegen","session":"s"}"#), None);
    }

    #[test]
    fn watch_follows_one_session() {
        let mut w = ClaudeWatch::default();
        w.apply(&ev(Prompt, "a", None), 0.0);
        assert!(w.is_working() && !w.needs_you() && w.activity() == Some(&Phase::Thinking), "nach dem Prompt: denkt");
        w.apply(&ev(ToolStart, "a", Some("Read")), 1.0);
        assert_eq!(w.activity(), Some(&Phase::Tool("Read".into())), "Read läuft");
        w.apply(&ev(ToolStart, "a", Some("AskUserQuestion")), 2.0);
        assert!(w.needs_you() && !w.is_working(), "Rückfrage: braucht dich");
        w.apply(&ev(ToolEnd, "a", Some("AskUserQuestion")), 3.0);
        assert!(w.is_working() && !w.needs_you(), "Rückfrage beantwortet: arbeitet wieder");
        w.apply(&ev(NeedsYou, "a", None), 4.0);
        assert!(w.needs_you() && !w.is_working(), "Erlaubnis gefragt: braucht dich");
        w.apply(&ev(ToolEnd, "a", Some("Bash")), 5.0);
        assert!(w.activity() == Some(&Phase::Thinking) && !w.needs_you(), "Erlaubnis erteilt: denkt weiter");
        assert!(w.apply(&ev(Stop, "a", None), 6.0) && w.sessions() == 0 && !w.is_working(), "Stop: fertig");
    }

    #[test]
    fn watch_two_sessions_and_odd_orders() {
        let mut two = ClaudeWatch::default();
        two.apply(&ev(Prompt, "a", None), 0.0);
        two.apply(&ev(Prompt, "b", None), 0.0);
        assert!(two.apply(&ev(Stop, "a", None), 1.0) && two.is_working(), "eine fertig, die andere arbeitet");

        let mut odd = ClaudeWatch::default();
        odd.apply(&ev(Idle, "x", None), 0.0);
        assert_eq!(odd.sessions(), 0, "idle legt keine Sitzung an");
        odd.apply(&ev(ToolStart, "y", Some("Grep")), 0.0);
        assert!(odd.is_working(), "Werkzeug ohne vorherigen Prompt: arbeitet");
        assert!(!odd.apply(&ev(SessionEnd, "y", None), 1.0) && odd.sessions() == 0, "SessionEnd ohne Freudensprung");

        let mut latest = ClaudeWatch::default();
        latest.apply(&ev(ToolStart, "a", Some("Read")), 1.0);
        latest.apply(&ev(ToolStart, "b", Some("Bash")), 2.0);
        assert_eq!(latest.activity(), Some(&Phase::Tool("Bash".into())), "das neueste Ereignis bestimmt die Anzeige");
    }

    #[test]
    fn quiet_sessions_are_forgotten() {
        let mut quiet = ClaudeWatch::default();
        quiet.apply(&ev(Prompt, "a", None), 0.0);
        assert!(!quiet.prune(599.0) && quiet.is_working(), "599 s still beim Denken: bleibt");
        assert!(quiet.prune(601.0) && !quiet.is_working(), "601 s still beim Denken: vergessen (Esc)");
        let mut long = ClaudeWatch::default();
        long.apply(&ev(ToolStart, "a", Some("Bash")), 0.0);
        long.prune(1000.0);
        assert!(long.is_working(), "Befehl läuft seit 1000 s: bleibt");
        long.prune(1801.0);
        assert!(!long.is_working(), "Befehl seit 1801 s still: vergessen");
    }

    #[test]
    fn verbs_for_tools() {
        let expected = [
            ("Read", Some("Liest…")), ("NotebookRead", Some("Liest…")),
            ("Edit", Some("Schreibt…")), ("MultiEdit", Some("Schreibt…")), ("Write", Some("Schreibt…")),
            ("NotebookEdit", Some("Schreibt…")),
            ("Bash", Some("Führt Befehl aus…")),
            ("Glob", Some("Sucht…")), ("Grep", Some("Sucht…")),
            ("WebFetch", Some("Surft…")), ("WebSearch", Some("Surft…")),
            ("TodoWrite", Some("Plant…")), ("Task", Some("Plant…")), ("Agent", Some("Plant…")),
            ("mcp__x__y", None),
        ];
        for (tool, verb) in expected {
            assert_eq!(verb_for_tool(tool), verb, "{tool}");
        }
    }

    #[test]
    fn powershell_runs_commands_like_bash() {
        // Unter Windows führt Claude Code Befehle mit dem Werkzeug „PowerShell“ aus (Testrunde auf dem PC).
        assert_eq!(verb_for_tool("PowerShell"), verb_for_tool("Bash"));
    }

    #[test]
    fn fields_round_trip_like_the_swift_app() {
        let lookup = |fields: Vec<(&'static str, String)>| {
            move |key: &str| fields.iter().find(|(k, _)| *k == key).map(|(_, v)| v.clone())
        };
        let read = ev(ToolStart, "s1", Some("Read"));
        let fields: Vec<_> = read.fields().into_iter().map(|(k, v)| (k, v.to_string())).collect();
        assert_eq!(fields, [("kind", "toolStart".into()), ("session", "s1".into()), ("tool", "Read".into())]);
        assert_eq!(ClaudeEvent::from_fields(lookup(fields)), Some(read));

        assert_eq!(ev(Stop, "s1", None).fields().len(), 2, "ohne Werkzeug kein Feld dafür");
        assert_eq!(ClaudeEvent::from_fields(lookup(vec![("kind", "stop".into())])), None, "ohne Sitzung");
        let odd = vec![("kind", "fliegen".into()), ("session", "s1".into())];
        assert_eq!(ClaudeEvent::from_fields(lookup(odd)), None, "unbekannte Art");
    }
}
