//! Beim Anmelden starten: ein Wert `Clawd` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.
//! Schaltet jemand Clawd im Task-Manager unter „Autostart“ ab, steht dort weiter der Wert, aber unter
//! `StartupApproved\Run` liegt eine Sperre (erstes Byte ungerade); auch das zählt als aus.

use super::layered::wide;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};

/// Wo der Eintrag und die Sperre des Task-Managers stehen (unter `HKEY_CURRENT_USER`).
pub struct Keys {
    pub run: &'static str,
    pub approved: &'static str,
}

pub const SYSTEM: Keys = Keys {
    run: r"Software\Microsoft\Windows\CurrentVersion\Run",
    approved: r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run",
};

const VALUE: &str = "Clawd";

/// Was beim Anmelden ausgeführt wird: der Pfad in Anführungszeichen.
pub fn command(exe: &str) -> String {
    format!("\"{exe}\"")
}

/// Der eingetragene Befehl, falls es einen gibt.
pub fn entry(keys: &Keys) -> Option<String> {
    let (key, name) = (wide(keys.run), wide(VALUE));
    let mut buf = [0u16; 1024];
    let mut size = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1); // ohne die abschließende Null
    Some(String::from_utf16_lossy(&buf[..len.min(buf.len())]))
}

/// Startet Clawd beim Anmelden? Eingetragen und nicht im Task-Manager abgeschaltet.
pub fn enabled(keys: &Keys) -> bool {
    entry(keys).is_some() && !disabled_in_task_manager(keys)
}

fn disabled_in_task_manager(keys: &Keys) -> bool {
    let (key, name) = (wide(keys.approved), wide(VALUE));
    let mut data = [0u8; 16];
    let mut size = data.len() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    status == ERROR_SUCCESS && size >= 1 && data[0] & 1 == 1
}

/// Ein- oder austragen. Einschalten nimmt auch die Sperre des Task-Managers weg.
pub fn set(keys: &Keys, on: bool, exe: &str) -> Result<(), String> {
    let (run, approved, name) = (wide(keys.run), wide(keys.approved), wide(VALUE));
    unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, approved.as_ptr(), name.as_ptr()) };
    if !on {
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr()) };
        return match status {
            ERROR_SUCCESS => Ok(()),
            _ if entry(keys).is_none() => Ok(()),
            code => Err(format!("Der Autostart ließ sich nicht austragen (Fehler {code}).")),
        };
    }
    let value = wide(&command(exe));
    let (data, bytes) = (value.as_ptr().cast(), (value.len() * 2) as u32);
    let status = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr(), REG_SZ, data, bytes) };
    match status {
        ERROR_SUCCESS => Ok(()),
        code => Err(format!("Der Autostart ließ sich nicht eintragen (Fehler {code}).")),
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use windows_sys::Win32::System::Registry::{REG_BINARY, RegDeleteTreeW};

    fn clean(root: &str) {
        let key = wide(root);
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, key.as_ptr()) };
    }

    #[test]
    fn autostart_round_trip_on_a_test_key() {
        let keys = Keys {
            run: r"Software\ClawdTest\RoundTrip\Run",
            approved: r"Software\ClawdTest\RoundTrip\Approved",
        };
        clean(r"Software\ClawdTest\RoundTrip");
        let exe = r"C:\Pfad mit Leerzeichen\Clawd.exe";
        assert!(!enabled(&keys));
        set(&keys, true, exe).unwrap();
        assert!(enabled(&keys));
        assert_eq!(entry(&keys).as_deref(), Some(r#""C:\Pfad mit Leerzeichen\Clawd.exe""#));
        set(&keys, false, exe).unwrap();
        assert!(!enabled(&keys));
        assert_eq!(entry(&keys), None);
        set(&keys, false, exe).unwrap(); // zweimal aus ist kein Fehler
        clean(r"Software\ClawdTest\RoundTrip");
    }

    #[test]
    fn disabled_in_task_manager_counts_as_off() {
        let keys = Keys {
            run: r"Software\ClawdTest\Disabled\Run",
            approved: r"Software\ClawdTest\Disabled\Approved",
        };
        clean(r"Software\ClawdTest\Disabled");
        set(&keys, true, r"C:\Clawd\Clawd.exe").unwrap();
        let (approved, name) = (wide(keys.approved), wide(VALUE));
        let blocked = [3u8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let data = blocked.as_ptr().cast();
        let status =
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, approved.as_ptr(), name.as_ptr(), REG_BINARY, data, 12) };
        assert_eq!(status, ERROR_SUCCESS);
        assert!(!enabled(&keys), "im Task-Manager abgeschaltet");
        set(&keys, true, r"C:\Clawd\Clawd.exe").unwrap();
        assert!(enabled(&keys), "einschalten nimmt die Sperre weg");
        clean(r"Software\ClawdTest\Disabled");
    }
}
