//! Ereignisse für das Protokoll (`--debug`), wie `debugLog` in der Mac-App: Der Kern merkt sich
//! Zeilen nur, wenn jemand zuhört, und die App holt sie mit jedem Bild ab. Jeder Faden hört für sich,
//! so stören sich parallel laufende Tests nicht.

use std::cell::RefCell;

thread_local! {
    static LINES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

/// Ab jetzt Zeilen sammeln (auf diesem Faden).
pub fn listen() {
    LINES.with(|lines| *lines.borrow_mut() = Some(Vec::new()));
}

/// Nichts mehr sammeln; was noch da ist, fällt weg.
pub fn stop() {
    LINES.with(|lines| *lines.borrow_mut() = None);
}

/// Merkt sich eine Zeile, wenn jemand zuhört; sonst wird sie gar nicht erst gebaut.
pub fn note(line: impl FnOnce() -> String) {
    LINES.with(|lines| {
        if let Some(lines) = lines.borrow_mut().as_mut() {
            lines.push(line());
        }
    });
}

/// Alle Zeilen seit dem letzten Abholen, die ältesten zuerst.
pub fn take() -> Vec<String> {
    LINES.with(|lines| lines.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_built_while_nobody_listens() {
        stop();
        note(|| panic!("Zeile gebaut, obwohl niemand zuhört"));
        assert!(take().is_empty());
    }

    #[test]
    fn lines_come_out_once_in_order() {
        listen();
        note(|| "eins".to_string());
        note(|| "zwei".to_string());
        assert_eq!(take(), ["eins", "zwei"]);
        assert!(take().is_empty());
        stop();
        note(|| "drei".to_string());
        assert!(take().is_empty());
    }
}
