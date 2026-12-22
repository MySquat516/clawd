//! Der Nachrichtenweg: eine Named Pipe pro Benutzer. Wer sie zuerst anlegt, ist das laufende Clawd (die
//! Pipe ist zugleich die Sperre gegen ein zweites); `--hook` und ein zweiter Start schicken je eine Zeile.

use crate::app::message::MAX_LINE;
use std::ptr::{null, null_mut};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_NO_DATA, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, GENERIC_WRITE,
    GetLastError, HANDLE, HWND, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_INBOUND, ReadFile, WriteFile,
};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT, WaitNamedPipeW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use super::layered::wide;

/// Eine neue Zeile ist da; geht an das Fenster, das `Server::start` bekommen hat.
pub const WM_PIPE: u32 = WM_APP + 3;
/// So lange wartet `send` höchstens, wenn das laufende Clawd gerade eine andere Zeile liest.
const BUSY_WAIT: Duration = Duration::from_millis(200);

#[derive(Debug, PartialEq)]
pub enum StartError {
    /// Die Pipe gibt es schon: Ein anderes Clawd läuft.
    Busy,
    Failed(String),
}

/// Liest die Pipe in einem eigenen Faden; die Zeilen holt `drain` ab.
pub struct Server {
    lines: Receiver<String>,
}

impl Server {
    pub fn start(name: &str, wake: HWND) -> Result<Server, StartError> {
        let wname = wide(name);
        let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
        let size = MAX_LINE as u32;
        let open = PIPE_ACCESS_INBOUND | FILE_FLAG_FIRST_PIPE_INSTANCE;
        let pipe = unsafe { CreateNamedPipeW(wname.as_ptr(), open, mode, 1, 0, size, 0, null()) };
        if pipe == INVALID_HANDLE_VALUE {
            return match unsafe { GetLastError() } {
                ERROR_ACCESS_DENIED | ERROR_PIPE_BUSY => Err(StartError::Busy),
                code => {
                    Err(StartError::Failed(format!("Der Nachrichtenweg ließ sich nicht öffnen (Fehler {code}).")))
                }
            };
        }
        let (tx, lines) = channel();
        let (pipe, wake) = (pipe as usize, wake as usize); // rohe Zeiger dürfen nicht in den Faden
        let spawned = std::thread::Builder::new().name("clawd-pipe".into()).spawn(move || {
            let (pipe, wake) = (pipe as HANDLE, wake as HWND);
            // Immer dieselbe Instanz: Die Sperre bleibt, solange Clawd läuft.
            loop {
                // Kam ein Absender schon vor dem Warten (ERROR_PIPE_CONNECTED) oder ist er sogar schon wieder
                // weg (ERROR_NO_DATA), liegen seine Zeilen trotzdem in der Pipe und werden gelesen.
                let connected = unsafe { ConnectNamedPipe(pipe, null_mut()) } != 0
                    || matches!(unsafe { GetLastError() }, ERROR_PIPE_CONNECTED | ERROR_NO_DATA);
                if connected {
                    for line in read_lines(pipe) {
                        if tx.send(line).is_err() {
                            return; // Clawd endet
                        }
                    }
                    unsafe { PostMessageW(wake, WM_PIPE, 0, 0) };
                }
                unsafe { DisconnectNamedPipe(pipe) };
            }
        });
        if let Err(e) = spawned {
            unsafe { CloseHandle(pipe as HANDLE) };
            return Err(StartError::Failed(format!("Der Nachrichtenweg ließ sich nicht starten ({e}).")));
        }
        Ok(Server { lines })
    }

    /// Die Zeilen, die seit dem letzten Mal angekommen sind.
    pub fn drain(&self) -> Vec<String> {
        self.lines.try_iter().collect()
    }
}

/// Liest, bis der Absender zumacht. Zeilen über `MAX_LINE` Bytes und kaputtes UTF-8 fallen weg.
fn read_lines(pipe: HANDLE) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line: Vec<u8> = Vec::new();
    let mut overlong = false;
    let mut buf = [0u8; 1024];
    loop {
        let mut got = 0;
        let ok = unsafe { ReadFile(pipe, buf.as_mut_ptr(), buf.len() as u32, &mut got, null_mut()) } != 0;
        if !ok || got == 0 {
            break;
        }
        for &byte in &buf[..got as usize] {
            if byte == b'\n' {
                if !overlong && let Ok(text) = String::from_utf8(std::mem::take(&mut line)) {
                    lines.push(text);
                }
                line.clear();
                overlong = false;
            } else if line.len() >= MAX_LINE {
                overlong = true;
                line.clear();
            } else if !overlong {
                line.push(byte);
            }
        }
    }
    if !overlong && !line.is_empty() && let Ok(text) = String::from_utf8(line) {
        lines.push(text);
    }
    lines
}

/// Schickt eine Zeile an das laufende Clawd. Läuft keins, kommt sofort `false`; ist es gerade beschäftigt,
/// wird höchstens 200 ms gewartet.
pub fn send(name: &str, line: &str) -> bool {
    let wname = wide(name);
    let deadline = Instant::now() + BUSY_WAIT;
    loop {
        let pipe = unsafe { CreateFileW(wname.as_ptr(), GENERIC_WRITE, 0, null(), OPEN_EXISTING, 0, null_mut()) };
        if pipe != INVALID_HANDLE_VALUE {
            let data = format!("{line}\n");
            let ok = write_all(pipe, data.as_bytes());
            unsafe { CloseHandle(pipe) };
            return ok;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if unsafe { GetLastError() } != ERROR_PIPE_BUSY || left.is_zero() {
            return false;
        }
        unsafe { WaitNamedPipeW(wname.as_ptr(), left.as_millis().max(1) as u32) };
    }
}

fn write_all(pipe: HANDLE, mut data: &[u8]) -> bool {
    while !data.is_empty() {
        let mut written = 0;
        let ok = unsafe { WriteFile(pipe, data.as_ptr(), data.len() as u32, &mut written, null_mut()) } != 0;
        if !ok || written == 0 {
            return false;
        }
        data = &data[written as usize..];
    }
    true
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn unique_name() -> String {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        format!(r"\\.\pipe\clawd-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Wartet bis zu 2 s auf `count` Zeilen.
    fn collect(server: &Server, count: usize) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(2);
        let mut lines = Vec::new();
        while lines.len() < count && Instant::now() < deadline {
            lines.extend(server.drain());
            std::thread::sleep(Duration::from_millis(5));
        }
        lines
    }

    #[test]
    fn pipe_round_trip() {
        let name = unique_name();
        let server = Server::start(&name, null_mut()).unwrap();
        assert!(send(&name, "call"));
        assert!(send(&name, r#"{"kind":"prompt","session":"s"}"#));
        assert_eq!(collect(&server, 2), ["call", r#"{"kind":"prompt","session":"s"}"#]);
    }

    #[test]
    fn second_server_is_refused() {
        let name = unique_name();
        let _first = Server::start(&name, null_mut()).unwrap();
        assert_eq!(Server::start(&name, null_mut()).err(), Some(StartError::Busy));
    }

    #[test]
    fn overlong_lines_are_dropped() {
        let name = unique_name();
        let server = Server::start(&name, null_mut()).unwrap();
        let long = "x".repeat(MAX_LINE + 900);
        assert!(send(&name, &format!("{long}\nkurz")));
        assert!(send(&name, "danach"));
        assert_eq!(collect(&server, 2), ["kurz", "danach"]);
    }

    #[test]
    fn send_without_server_is_quick() {
        let started = Instant::now();
        assert!(!send(&unique_name(), "call"));
        assert!(started.elapsed() < Duration::from_millis(100), "{:?}", started.elapsed());
    }
}
