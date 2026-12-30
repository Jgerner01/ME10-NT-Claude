//! Zweck:    Vorgaben des Benutzers, gespeichert in %APPDATA%\ME10-NT\einstellungen.json
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Neue Vorgaben hier ergänzen; fehlende Werte in alten Dateien erhalten den Standard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Standardverzeichnis für Zeichnungen (leer = keines)
    pub drawing_dir: String,
    /// Versionsverzeichnis (leer = Vorgabe, siehe versions::root)
    pub version_dir: String,
    /// zuletzt benutzte Zeichnung beim Start laden
    pub load_last: bool,
    pub last_file: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { drawing_dir: String::new(), version_dir: String::new(), load_last: true, last_file: None }
    }
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ME10-NT").join("einstellungen.json"))
}

pub fn read(file: &Path) -> Settings {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn write(file: &Path, s: &Settings) -> std::io::Result<()> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // erst daneben schreiben: mehrere Programme dürfen nie eine halbe Datei lesen
    let part = file.with_extension(format!("{}.neu", std::process::id()));
    std::fs::write(&part, serde_json::to_vec_pretty(s)?)?;
    std::fs::rename(&part, file)
}

/// Ändert nur einzelne Werte auf dem aktuellen Stand der Datei, damit mehrere
/// geöffnete Programme sich nicht gegenseitig die Vorgaben überschreiben.
pub fn update(file: &Path, change: impl FnOnce(&mut Settings)) -> std::io::Result<Settings> {
    let mut s = read(file);
    change(&mut s);
    write(file, &s)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_and_keeps_other_values() {
        let dir = std::env::temp_dir().join(format!("me10-settings-{}", std::process::id()));
        let file = dir.join("e.json");
        assert_eq!(read(&file), Settings::default());
        update(&file, |s| s.drawing_dir = "C:\\Zeichnungen".into()).unwrap();
        update(&file, |s| s.last_file = Some("a.dxf".into())).unwrap();
        let s = read(&file);
        assert_eq!(s.drawing_dir, "C:\\Zeichnungen");
        assert_eq!(s.last_file, Some("a.dxf".into()));
        assert!(s.load_last);
        let _ = std::fs::remove_dir_all(dir);
    }
}
