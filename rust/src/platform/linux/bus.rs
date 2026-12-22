//! Was der Desktop über D-Bus weiß oder zeigt: hell oder dunkel, Leerlauf unter Wayland, Meldungen. Alles in
//! eigenen Fäden, damit ein langsamer oder fehlender Dienst Clawd nie anhält.

use super::inbox::{Bell, Note};
use crate::app::log;
use std::collections::HashMap;
use std::sync::mpsc::channel;
use std::thread;
use std::time::Duration;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{OwnedValue, Value};

const LOOK: (&str, &str) = ("org.freedesktop.appearance", "color-scheme");

/// Meldet jetzt und bei jeder Änderung, ob der Desktop dunkel ist.
pub fn watch_colors(bell: Bell) {
    thread::spawn(move || {
        if let Err(e) = follow_colors(&bell) {
            log::line(&format!("Hell oder dunkel ist unbekannt ({e})."));
        }
    });
}

fn follow_colors(bell: &Bell) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let (path, name) = ("/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings");
    let portal = Proxy::new(&conn, "org.freedesktop.portal.Desktop", path, name)?;
    // Erst zuhören, dann fragen: So geht keine Änderung dazwischen verloren.
    let changes = portal.receive_signal("SettingChanged")?;
    let now: OwnedValue = portal.call("Read", &LOOK)?;
    bell.ring(Note::Dark(is_dark(&now)));
    for change in changes {
        let (namespace, key, value): (String, String, OwnedValue) = change.body().deserialize()?;
        if (namespace.as_str(), key.as_str()) == LOOK && !bell.ring(Note::Dark(is_dark(&value))) {
            break;
        }
    }
    Ok(())
}

/// 1 ist dunkel, 2 hell und 0 „keine Vorliebe“, was die Desktops hell zeigen. Der Wert kann verpackt sein.
fn is_dark(value: &Value) -> bool {
    match value {
        Value::Value(inner) => is_dark(inner),
        Value::U32(scheme) => *scheme == 1,
        _ => false,
    }
}

/// Unter Wayland sieht X11 die meisten Eingaben nicht. GNOME sagt es, wenn man fragt; ohne GNOME endet der
/// Faden gleich, und der Leerlauf bleibt unbekannt.
pub fn watch_idle(bell: Bell) {
    thread::spawn(move || {
        let _ = follow_idle(&bell);
    });
}

fn follow_idle(bell: &Bell) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let (path, name) = ("/org/gnome/Mutter/IdleMonitor/Core", "org.gnome.Mutter.IdleMonitor");
    let monitor = Proxy::new(&conn, name, path, name)?;
    let mut first = true;
    loop {
        let millis: u64 = monitor.call("GetIdletime", &())?;
        if std::mem::take(&mut first) {
            log::line(&format!("Leerlauf laut Desktop: {} s", millis / 1000));
        }
        if !bell.ring(Note::Idle(millis as f64 / 1000.0)) {
            return Ok(());
        }
        thread::sleep(Duration::from_secs(1));
    }
}

/// Zeigt eine Meldung des Desktops. Wartet höchstens zwei Sekunden darauf, dass sie ankommt; `false`: Hier
/// zeigt niemand Meldungen.
pub fn notify(text: &str) -> bool {
    let (done, result) = channel();
    let text = text.to_string();
    thread::spawn(move || done.send(show(&text).is_ok()));
    result.recv_timeout(Duration::from_secs(2)).unwrap_or(false)
}

fn show(text: &str) -> zbus::Result<()> {
    let conn = Connection::session()?;
    let (path, name) = ("/org/freedesktop/Notifications", "org.freedesktop.Notifications");
    let message = ("Clawd", 0u32, "clawd", "Clawd", text, Vec::<&str>::new(), HashMap::<&str, Value>::new(), -1i32);
    conn.call_method(Some(name), path, Some(name), "Notify", &message)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_only_when_the_desktop_says_so() {
        assert!(is_dark(&Value::U32(1)));
        assert!(is_dark(&Value::Value(Box::new(Value::Value(Box::new(Value::U32(1)))))), "doppelt verpackt");
        for light in [Value::U32(0), Value::U32(2), Value::from("prefer-dark")] {
            assert!(!is_dark(&light), "{light:?}");
        }
    }
}
