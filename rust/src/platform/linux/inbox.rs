//! Was von außen in Clawds Schleife kommt: Zeilen von `clawd --hook` und einem zweiten Start über ein
//! Unix-Socket, und Nachrichten der eigenen Fäden (Symbol in der Leiste, D-Bus).

use crate::app::message::MAX_LINE;
use crate::core::world::MenuAction;
use crate::platform::single;
use std::fs::{self, File, Permissions};
use std::io::{ErrorKind, Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixDatagram, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

/// Wo Socket und Sperre liegen. Der Ordner folgt aus der Benutzernummer statt aus der Umgebung, damit ein Hook
/// und ein im Startmenü gestartetes Clawd denselben finden. Ohne ihn (etwa ohne systemd) geht es über das
/// Zuhause. `CLAWD_SOCKET_DIR` ist für die Tests da.
pub fn folder() -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let run = PathBuf::from(format!("/run/user/{}", unsafe { libc::geteuid() }));
    var("CLAWD_SOCKET_DIR").or(Some(run).filter(|d| d.is_dir())).or(var("HOME").map(|h| h.join(".config/clawd")))
}

fn socket(folder: &Path) -> PathBuf {
    folder.join("clawd.sock")
}

/// Das Ohr des laufenden Clawd. Jede Zeile kommt als eigenes Paket, also ganz oder gar nicht.
pub struct Server {
    socket: UnixDatagram,
    path: PathBuf,
    /// Solange sie offen ist, ist dieses Clawd das einzige.
    _lock: File,
}

impl Server {
    /// `None`: Es läuft schon ein Clawd.
    pub fn start(folder: &Path) -> Result<Option<Server>, String> {
        let Some(lock) = single::claim(&folder.join("clawd.lock"))? else { return Ok(None) };
        let path = socket(folder);
        let _ = fs::remove_file(&path); // von einem Clawd, das abgestürzt ist: Die Sperre war ja frei
        let open = || {
            let socket = UnixDatagram::bind(&path)?;
            fs::set_permissions(&path, Permissions::from_mode(0o600))?;
            socket.set_nonblocking(true)?;
            Ok(socket)
        };
        let failed = |e: std::io::Error| format!("Clawd hört nichts von Claude Code: {} ({e}).", path.display());
        Ok(Some(Server { socket: open().map_err(failed)?, path, _lock: lock }))
    }

    /// Alles, was seit dem letzten Mal kam.
    pub fn drain(&self) -> Vec<String> {
        let mut buffer = [0; MAX_LINE + 1];
        let mut lines = Vec::new();
        loop {
            match self.socket.recv(&mut buffer) {
                Ok(n) if n <= MAX_LINE => lines.push(String::from_utf8_lossy(&buffer[..n]).trim_end().to_string()),
                Ok(_) => {} // zu lang, also nicht von Clawd
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return lines,
            }
        }
    }

    pub fn fd(&self) -> RawFd {
        self.socket.as_raw_fd()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Schickt dem laufenden Clawd eine Zeile. Still, wenn keins läuft, und nie länger als einen Wimpernschlag.
pub fn send(folder: &Path, line: &str) {
    let Ok(out) = UnixDatagram::unbound() else { return };
    if out.set_nonblocking(true).is_err() {
        return;
    }
    for _ in 0..10 {
        match out.send_to(line.as_bytes(), socket(folder)) {
            // Der Briefkasten ist gerade voll.
            Err(e) if e.kind() == ErrorKind::WouldBlock => std::thread::sleep(Duration::from_millis(5)),
            _ => return,
        }
    }
}

/// Eine Nachricht eines eigenen Fadens.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    /// Im Menü der Leiste gewählt.
    Choose(MenuAction),
    /// Der Desktop ist jetzt dunkel oder hell.
    Dark(bool),
    /// Sekunden ohne Eingabe, vom Desktop gezählt.
    Idle(f64),
}

/// Der Weg in die Schleife; `Bell` weckt sie dafür auf.
#[derive(Clone)]
pub struct Bell {
    notes: Sender<Note>,
    wake: Arc<UnixStream>,
}

pub struct Mailbox {
    notes: Receiver<Note>,
    wake: UnixStream,
    /// Bleibt offen: Wären beide Enden zu, hielte `poll` das für eine Nachricht, und die Schleife schliefe nie.
    _ring: Arc<UnixStream>,
}

pub fn mailbox() -> Result<(Bell, Mailbox), String> {
    let pair = || {
        let (ring, wake) = UnixStream::pair()?;
        ring.set_nonblocking(true)?;
        wake.set_nonblocking(true)?;
        Ok((ring, wake))
    };
    let (ring, wake) = pair().map_err(|e: std::io::Error| format!("Clawds Posteingang geht nicht auf ({e})."))?;
    let (sender, notes) = channel();
    let ring = Arc::new(ring);
    Ok((Bell { notes: sender, wake: ring.clone() }, Mailbox { notes, wake, _ring: ring }))
}

impl Bell {
    /// `false`: Clawd ist schon weg.
    pub fn ring(&self, note: Note) -> bool {
        let sent = self.notes.send(note).is_ok();
        let _ = (&*self.wake).write(&[1]); // voll heißt: Die Schleife ist längst geweckt
        sent
    }
}

impl Mailbox {
    pub fn drain(&mut self) -> Vec<Note> {
        let mut buffer = [0; 64];
        while matches!(self.wake.read(&mut buffer), Ok(n) if n > 0) {}
        self.notes.try_iter().collect()
    }

    pub fn fd(&self) -> RawFd {
        self.wake.as_raw_fd()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::linux::desk::wait_for;
    use std::time::Instant;

    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("clawd-inbox-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            Folder(dir)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lines_arrive_in_order() {
        let dir = Folder::new("zeilen");
        let server = Server::start(&dir.0).unwrap().unwrap();
        assert!(server.drain().is_empty());
        send(&dir.0, "call");
        send(&dir.0, "{\"ä\":1}\n");
        assert_eq!(server.drain(), ["call", "{\"ä\":1}"]);
        let longest = "x".repeat(MAX_LINE);
        send(&dir.0, &longest);
        send(&dir.0, &format!("{longest}y"));
        assert_eq!(server.drain(), [longest], "zu lange Zeilen fallen weg");
        let mode = fs::metadata(socket(&dir.0)).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "nur für diesen Benutzer");
    }

    #[test]
    fn only_one_clawd_listens() {
        let dir = Folder::new("eins");
        let first = Server::start(&dir.0).unwrap().unwrap();
        assert!(Server::start(&dir.0).unwrap().is_none());
        send(&dir.0, "call");
        assert_eq!(first.drain(), ["call"], "der zweite Versuch stört den ersten nicht");
        drop(first);
        assert!(!socket(&dir.0).exists(), "räumt hinter sich auf");
        // Startet ein anderer Test gerade ein Programm, hält dessen Kopie die Sperre noch einen Moment.
        wait_for("wieder frei", 1.0, || Server::start(&dir.0).unwrap());
    }

    #[test]
    fn a_crashed_clawd_leaves_its_socket() {
        let dir = Folder::new("absturz");
        fs::create_dir_all(&dir.0).unwrap();
        drop(UnixDatagram::bind(socket(&dir.0)).unwrap()); // die Datei bleibt liegen
        send(&dir.0, "ins Leere");
        let server = Server::start(&dir.0).unwrap().unwrap();
        send(&dir.0, "call");
        assert_eq!(server.drain(), ["call"]);
    }

    #[test]
    fn sending_never_waits_long() {
        let dir = Folder::new("voll");
        let start = Instant::now();
        send(&dir.0, "niemand da");
        assert!(start.elapsed() < Duration::from_millis(40));
        let _server = Server::start(&dir.0).unwrap().unwrap(); // hört nie zu
        let mut slowest = Duration::ZERO;
        for _ in 0..600 {
            let start = Instant::now();
            send(&dir.0, "voll");
            slowest = slowest.max(start.elapsed());
            if slowest > Duration::from_millis(40) {
                break;
            }
        }
        assert!(slowest < Duration::from_millis(400), "{slowest:?}");
    }

    #[test]
    fn notes_wake_the_loop() {
        let (bell, mut mailbox) = mailbox().unwrap();
        let other = bell.clone();
        std::thread::spawn(move || other.ring(Note::Dark(true))).join().unwrap();
        assert!(bell.ring(Note::Idle(3.0)));
        let mut wait = libc::pollfd { fd: mailbox.fd(), events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut wait, 1, 1000) }, 1);
        assert_eq!(mailbox.drain(), [Note::Dark(true), Note::Idle(3.0)]);
        assert_eq!(unsafe { libc::poll(&mut wait, 1, 0) }, 0, "danach ist Ruhe");
        drop(mailbox);
        assert!(!bell.ring(Note::Dark(false)));
    }

    #[test]
    fn without_bells_the_loop_still_sleeps() {
        let (bell, mailbox) = mailbox().unwrap();
        drop(bell); // ohne D-Bus enden alle Fäden, die klingeln könnten
        let mut wait = libc::pollfd { fd: mailbox.fd(), events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut wait, 1, 50) }, 0, "sonst dreht die Schleife durch");
    }
}
