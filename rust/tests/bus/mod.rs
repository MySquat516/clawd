//! Ein eigener D-Bus für einen Test, auf dem der Test selbst den Desktop spielt: die Leiste mit den Symbolen,
//! Meldungen, hell und dunkel, Leerlauf.

use crate::desk::wait_for;
use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use zbus::blocking::{Connection, connection};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedValue, Value};

const ITEM: &str = "/StatusNotifierItem";
const MENU: &str = "/MenuBar";

pub struct Bus {
    daemon: Child,
    pub address: String,
}

impl Bus {
    pub fn new() -> Bus {
        let mut daemon = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("diese Tests brauchen dbus-daemon (Ubuntu und Debian: sudo apt install dbus)");
        let mut address = String::new();
        BufReader::new(daemon.stdout.take().unwrap()).read_line(&mut address).unwrap();
        Bus { daemon, address: address.trim().to_string() }
    }

    fn serve<T: zbus::object_server::Interface>(&self, name: &str, path: &str, thing: T) -> Connection {
        let builder = connection::Builder::address(self.address.as_str()).unwrap();
        builder.name(name).unwrap().serve_at(path, thing).unwrap().build().unwrap()
    }

    pub fn tray(&self) -> Tray {
        let item = Arc::new(Mutex::new(None));
        let watcher = Watcher { item: item.clone() };
        Tray { conn: self.serve("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher", watcher), item }
    }

    pub fn notifications(&self) -> Receiver<String> {
        let (sender, texts) = channel();
        let conn = self.serve("org.freedesktop.Notifications", "/org/freedesktop/Notifications", Notes(sender));
        std::mem::forget(conn); // lebt bis zum Ende des Tests
        texts
    }

    /// 0 ohne Vorliebe, 1 dunkel, 2 hell.
    pub fn portal(&self, scheme: u32) -> Desktop {
        Desktop(self.serve("org.freedesktop.portal.Desktop", "/org/freedesktop/portal/desktop", Portal(scheme)))
    }

    pub fn gnome_idle(&self, millis: u64) -> Connection {
        self.serve("org.gnome.Mutter.IdleMonitor", "/org/gnome/Mutter/IdleMonitor/Core", Gnome(millis))
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

struct Watcher {
    item: Arc<Mutex<Option<String>>>,
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    fn register_status_notifier_item(&self, service: String) {
        *self.item.lock().unwrap() = Some(service);
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

pub struct Tray {
    conn: Connection,
    item: Arc<Mutex<Option<String>>>,
}

/// Clawds Symbol, wie es die Leiste sieht.
pub struct Item {
    conn: Connection,
    service: String,
}

impl Tray {
    pub fn item(&self, seconds: f64) -> Item {
        let service = wait_for("das Symbol meldet sich an", seconds, || self.item.lock().unwrap().clone());
        Item { conn: self.conn.clone(), service }
    }
}

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

impl Item {
    /// Alle Menüpunkte: Kennung, Titel, Haken.
    pub fn menu(&self) -> Vec<(i32, String, bool)> {
        let ask = (0i32, -1i32, Vec::<String>::new());
        let reply = self
            .conn
            .call_method(Some(self.service.as_str()), MENU, Some("com.canonical.dbusmenu"), "GetLayout", &ask)
            .unwrap();
        let (_, root): (u32, Node) = reply.body().deserialize().unwrap();
        let mut items = Vec::new();
        collect(root, &mut items);
        items
    }

    pub fn choose(&self, title: &str) {
        let menu = self.menu();
        let id = menu.iter().find(|(_, t, _)| t == title).unwrap_or_else(|| panic!("{title} fehlt: {menu:?}")).0;
        let click = (id, "clicked", Value::from(0i32), 0u32);
        let (service, name) = (Some(self.service.as_str()), Some("com.canonical.dbusmenu"));
        // Beim Beenden kann Clawd weg sein, bevor es antwortet.
        let _ = self.conn.call_method(service, MENU, name, "Event", &click);
    }

    pub fn icon_sizes(&self) -> Vec<(i32, i32)> {
        let ask = ("org.kde.StatusNotifierItem", "IconPixmap");
        let (service, name) = (Some(self.service.as_str()), Some("org.freedesktop.DBus.Properties"));
        let reply = self.conn.call_method(service, ITEM, name, "Get", &ask).unwrap();
        let value: OwnedValue = reply.body().deserialize().unwrap();
        let icons: Vec<(i32, i32, Vec<u8>)> = value.try_into().unwrap();
        assert!(icons.iter().all(|(w, h, data)| data.len() == (w * h * 4) as usize));
        icons.into_iter().map(|(w, h, _)| (w, h)).collect()
    }
}

fn collect(node: Node, items: &mut Vec<(i32, String, bool)>) {
    let (id, about, children) = node;
    if let Some(title) = about.get("label").and_then(|v| v.downcast_ref::<String>().ok()) {
        let checked = about.get("toggle-state").and_then(|v| v.downcast_ref::<i32>().ok()) == Some(1);
        items.push((id, title, checked));
    }
    for child in children {
        collect(child.try_into().unwrap(), items);
    }
}

struct Notes(Sender<String>);

#[zbus::interface(name = "org.freedesktop.Notifications")]
impl Notes {
    #[allow(clippy::too_many_arguments)] // so steht es in der Spezifikation
    fn notify(
        &self,
        _app: String,
        _replaces: u32,
        _icon: String,
        title: String,
        body: String,
        _actions: Vec<String>,
        _hints: HashMap<String, OwnedValue>,
        _timeout: i32,
    ) -> u32 {
        let _ = self.0.send(format!("{title}: {body}"));
        1
    }
}

struct Portal(u32);

#[zbus::interface(name = "org.freedesktop.portal.Settings")]
impl Portal {
    /// Wie das echte: der Wert steckt doppelt verpackt.
    fn read(&self, namespace: String, key: String) -> zbus::fdo::Result<Value<'static>> {
        match (namespace.as_str(), key.as_str()) {
            ("org.freedesktop.appearance", "color-scheme") => Ok(Value::Value(Box::new(Value::U32(self.0)))),
            _ => Err(zbus::fdo::Error::Failed("unbekannt".to_string())),
        }
    }

    #[zbus(signal)]
    async fn setting_changed(
        emitter: &SignalEmitter<'_>,
        namespace: &str,
        key: &str,
        value: Value<'_>,
    ) -> zbus::Result<()>;
}

pub struct Desktop(Connection);

impl Desktop {
    pub fn change(&self, scheme: u32) {
        let news = ("org.freedesktop.appearance", "color-scheme", Value::U32(scheme));
        let (path, name) = ("/org/freedesktop/portal/desktop", "org.freedesktop.portal.Settings");
        self.0.emit_signal(None::<&str>, path, name, "SettingChanged", &news).unwrap();
    }
}

struct Gnome(u64);

#[zbus::interface(name = "org.gnome.Mutter.IdleMonitor")]
impl Gnome {
    fn get_idletime(&self) -> u64 {
        self.0
    }
}
