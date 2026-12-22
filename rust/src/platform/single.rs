//! Es läuft immer nur ein Clawd. Auf dem Mac (und später unter Linux) hält das laufende eine Sperre auf
//! eine Datei. Das System löst sie, sobald das Programm endet, auch nach einem Absturz.

use std::fs::{self, File, TryLockError};
use std::path::Path;

/// Beansprucht die Sperrdatei. `Some`: Dieses Clawd ist das einzige, solange die Datei offen bleibt.
/// `None`: Es läuft schon eins.
pub fn claim(path: &Path) -> Result<Option<File>, String> {
    let failed = |e: std::io::Error| format!("Konnte {} nicht anlegen ({e}).", path.display());
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(failed)?;
    }
    let file = File::options().create(true).write(true).truncate(false).open(path).map_err(failed)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(failed(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_claim_waits_until_the_first_is_gone() {
        let dir = std::env::temp_dir().join(format!("clawd-single-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("Clawd").join("clawd.lock");
        let first = claim(&path).unwrap();
        assert!(first.is_some(), "der Ordner entsteht von selbst");
        assert!(claim(&path).unwrap().is_none(), "läuft schon");
        drop(first);
        // Startet ein anderer Test gerade ein Programm, hält dessen Kopie die Sperre noch einen Moment.
        let mut again = claim(&path).unwrap();
        for _ in 0..100 {
            if again.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(10));
                again = claim(&path).unwrap();
            }
        }
        assert!(again.is_some(), "wieder frei");
        std::fs::write(dir.join("datei"), "").unwrap();
        assert!(claim(&dir.join("datei").join("clawd.lock")).unwrap_err().contains("clawd.lock"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
