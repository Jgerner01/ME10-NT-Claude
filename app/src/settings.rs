//! Zweck:    Vorgaben des Benutzers, gespeichert in %APPDATA%\ME10-NT\einstellungen.json
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::model::Format;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Neue Vorgaben hier ergänzen; fehlende Werte in alten Dateien erhalten den Standard.
/// Alle Längen sind Millimeter auf dem Papier.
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
    /// Zielordner für heruntergeladene Anleitungen (leer = Download-Ordner)
    pub manual_dir: String,
    pub grid_step: f64,

    // Blatt und Rahmen
    pub default_scale: f64,
    pub default_format: Format,
    pub default_landscape: bool,
    pub custom_w: f64,
    pub custom_h: f64,
    pub frame_on: bool,
    pub margin_left: f64,
    pub margin_right: f64,
    pub margin_top: f64,
    pub margin_bottom: f64,
    pub frame_width: f64,
    /// Strichbreiten der Zeichnung im Druck
    pub line_wide: f64,
    pub line_thin: f64,

    // Beschriftungsfeld
    pub block_on: bool,
    pub block_width: f64,
    pub row_height: f64,
    /// Abstand der Zeilen unter der Rahmenlinie
    pub foot_gap: f64,
    pub block_line: f64,
    pub label_h: f64,
    pub value_h: f64,
    pub name_h: f64,
    pub copyright_h: f64,
    pub path_pt: f64,
    pub company: String,
    pub author: String,
    /// {jahr} und {firma} werden ersetzt
    pub copyright: String,
    pub customer_file: String,
    /// Layer für den übernommenen Rahmen
    pub frame_layer: String,
    /// die Übernahme von selbst anbieten
    pub offer_adopt: bool,
    /// TTF-Datei für Zeichnungstexte: Pfad oder Dateiname in den Schriftordnern (leer = Standardschrift)
    pub font_file: String,

    // Bemaßung und Text
    pub text_size: f64,
    pub arrow_len: f64,
    pub ext_len: f64,
    pub offset_point: f64,
    pub text_gap: f64,
    pub offset_line: f64,
    pub decimals: usize,
    pub hatch_angle: f64,
    pub hatch_dist: f64,
    /// genormte Schrifthöhen nach DIN EN ISO 3098, mit „;“ getrennt
    pub text_sizes: String,
    /// Hilfslinien: Layername, AutoCAD-Farbnummer und Strichart (DXF-Name)
    pub help_layer: String,
    pub help_color: u8,
    pub help_ltype: String,
    /// Linienstärke der Hilfslinien am Bildschirm (Bildpunkte)
    pub help_width: f64,
    /// Streckfaktor des Strichmusters: klein = fein
    pub help_dash: f64,

    /// Ändern: angeschlossene Linien und Maße mitziehen (Startzustand)
    pub connect: bool,
    /// Vorgaben für Rundung, Fase (mm) und Anzahl einer Reihe
    pub fillet_radius: f64,
    pub chamfer: f64,
    pub array_count: f64,
    /// Linienfang beim Programmstart eingeschaltet
    pub line_snap: bool,
    /// Fangbereich um den Mauszeiger in Bildpunkten
    pub snap_radius: f64,

    /// bis Version 0.1.3: A3 statt A4
    #[serde(skip_serializing)]
    pub default_a3: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            drawing_dir: String::new(),
            version_dir: String::new(),
            load_last: true,
            last_file: None,
            manual_dir: String::new(),
            grid_step: 10.0,
            default_scale: 10.0,
            default_format: Format::A4,
            default_landscape: true,
            custom_w: 600.0,
            custom_h: 297.0,
            frame_on: true,
            margin_left: 15.0,
            margin_right: 10.0,
            margin_top: 10.0,
            margin_bottom: 10.0,
            frame_width: 0.7,
            line_wide: 0.35,
            line_thin: 0.18,
            block_on: true,
            block_width: 180.0,
            row_height: 10.0,
            foot_gap: 1.0,
            block_line: 0.35,
            label_h: 1.8,
            value_h: 3.5,
            name_h: 5.0,
            copyright_h: 2.0,
            path_pt: 8.0,
            company: String::new(),
            author: String::new(),
            copyright: "© {jahr} {firma} - Weitergabe nur mit Zustimmung".into(),
            customer_file: "kunde.txt".into(),
            frame_layer: "Rahmen".into(),
            offer_adopt: true,
            font_file: "isocpeur.ttf".into(),
            text_size: 3.5,
            arrow_len: 3.0,
            ext_len: 2.0,
            offset_point: 1.0,
            text_gap: 1.0,
            offset_line: 7.0,
            decimals: 2,
            hatch_angle: 45.0,
            hatch_dist: 2.0,
            text_sizes: "1.8; 2.5; 3.5; 5; 7; 10; 14; 20".into(),
            help_layer: "Hilfslinien".into(),
            help_color: 6,
            help_ltype: "DASHED".into(),
            help_width: 1.0,
            help_dash: 1.5,
            connect: true,
            fillet_radius: 10.0,
            chamfer: 5.0,
            array_count: 5.0,
            line_snap: true,
            snap_radius: 10.0,
            default_a3: false,
        }
    }
}

pub fn path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|d| PathBuf::from(d).join("ME10-NT").join("einstellungen.json"))
}

pub fn read(file: &Path) -> Settings {
    let mut s: Settings = std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if std::mem::take(&mut s.default_a3) {
        s.default_format = Format::A3;
    }
    s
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
