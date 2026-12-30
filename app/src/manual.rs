//! Zweck:    Anleitungen (Schnelleinstieg und Handbuch, Word) aus dem aktuellen Release herunterladen;
//!           Bereich „Anleitungen“ im Fenster „Info“
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::{update, version};
use anyhow::{bail, Context, Result};
use eframe::egui::{self, Color32, Ui};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

/// Beschriftung und Dateiname; die Dateien liegen in `anleitung/` und werden jedem Release beigelegt.
pub const MANUALS: [(&str, &str); 2] = [("Schnelleinstieg", "ME10-NT-Schnelleinstieg.docx"), ("Ausführliches Handbuch", "ME10-NT-Handbuch.docx")];
const TIMEOUT: Duration = Duration::from_secs(180);
const MAX_SIZE: u64 = 100 * 1024 * 1024;

#[derive(Default)]
pub struct Manuals {
    job: Option<Receiver<Result<PathBuf, String>>>,
    result: Option<Result<PathBuf, String>>,
}

fn url(name: &str) -> String {
    format!("https://github.com/{}/releases/latest/download/{name}", version::REPOSITORY)
}

/// Eingestellter Ordner, sonst der Download-Ordner des Benutzers
pub fn target_dir(setting: &str) -> PathBuf {
    match setting.trim() {
        "" => dirs::download_dir().or_else(dirs::document_dir).unwrap_or_else(std::env::temp_dir),
        s => PathBuf::from(s),
    }
}

/// Vorhandene Dateien bleiben erhalten: `Name.docx`, `Name (2).docx`, …
fn write_new(dir: &Path, name: &str, data: &[u8]) -> Result<PathBuf> {
    // Word-Dateien sind ZIP-Archive; eine Fehlerseite wird so erkannt
    if !data.starts_with(b"PK") {
        bail!("Die geladene Datei ist kein Word-Dokument.");
    }
    std::fs::create_dir_all(dir).with_context(|| format!("{} nicht anlegbar", dir.display()))?;
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "docx"));
    let path = (1..).map(|i| dir.join(if i == 1 { name.to_string() } else { format!("{stem} ({i}).{ext}") })).find(|p| !p.exists()).context("kein freier Dateiname")?;
    std::fs::write(&path, data).with_context(|| format!("{} nicht schreibbar", path.display()))?;
    Ok(path)
}

fn download(name: &str, dir: &Path) -> Result<PathBuf> {
    let mut response = update::get(&update::agent(Some(TIMEOUT)), &url(name))?;
    let mut data = Vec::new();
    response.body_mut().as_reader().take(MAX_SIZE + 1).read_to_end(&mut data).context("Download unterbrochen")?;
    if data.len() as u64 > MAX_SIZE {
        bail!("Die Datei ist unerwartet groß.");
    }
    write_new(dir, name, &data)
}

impl App {
    /// Bereich „Anleitungen“ im Fenster „Info“
    pub fn manuals_ui(&mut self, ui: &mut Ui) {
        if let Some(answer) = self.manuals.job.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.manuals.job, self.manuals.result) = (None, Some(answer));
        }
        ui.strong("Anleitungen herunterladen (Word)");
        let dir = target_dir(&self.prefs.manual_dir);
        let busy = self.manuals.job.is_some();
        ui.horizontal(|ui| {
            for (label, name) in MANUALS {
                if ui.add_enabled(!busy, egui::Button::new(label)).clicked() {
                    let (tx, rx) = mpsc::channel();
                    let (ctx, dir) = (ui.ctx().clone(), dir.clone());
                    std::thread::spawn(move || {
                        let _ = tx.send(download(name, &dir).map_err(|e| format!("{e:#}")));
                        ctx.request_repaint();
                    });
                    (self.manuals.job, self.manuals.result) = (Some(rx), None);
                }
            }
            if busy {
                ui.spinner();
            }
        });
        match &self.manuals.result {
            Some(Ok(path)) => {
                ui.label(format!("Gespeichert: {}", path.display()));
                ui.horizontal(|ui| {
                    if ui.button("Öffnen").clicked() {
                        let _ = std::process::Command::new("explorer").arg(path).spawn();
                    }
                    if ui.button("Ordner öffnen").clicked() {
                        if let Some(d) = path.parent() {
                            let _ = std::process::Command::new("explorer").arg(d).spawn();
                        }
                    }
                });
            }
            Some(Err(e)) => {
                ui.colored_label(Color32::from_rgb(220, 110, 100), format!("Download fehlgeschlagen: {e}"));
            }
            None => {
                ui.small("Ziel: Download-Ordner, änderbar in den Einstellungen (Allgemein)");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_existing_files_and_rejects_error_pages() {
        let dir = std::env::temp_dir().join(format!("me10-manual-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(write_new(&dir, "a.docx", b"PK1").unwrap(), dir.join("a.docx"));
        assert_eq!(write_new(&dir, "a.docx", b"PK2").unwrap(), dir.join("a (2).docx"));
        assert_eq!(std::fs::read(dir.join("a.docx")).unwrap(), b"PK1");
        assert!(write_new(&dir, "b.docx", b"<html>").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(target_dir(" X:/y "), PathBuf::from("X:/y"));
    }

    #[test]
    fn every_manual_is_part_of_the_project() {
        for (_, name) in MANUALS {
            assert!(Path::new(env!("CARGO_MANIFEST_DIR")).join("anleitung").join(name).is_file(), "{name}");
        }
    }

    /// Nach dem Veröffentlichen: cargo test --release -- --ignored released_manuals
    #[test]
    #[ignore]
    fn released_manuals_can_be_downloaded() {
        let dir = std::env::temp_dir().join(format!("me10-manual-net-{}", std::process::id()));
        for (_, name) in MANUALS {
            let path = download(name, &dir).unwrap();
            let own = Path::new(env!("CARGO_MANIFEST_DIR")).join("anleitung").join(name);
            assert_eq!(std::fs::read(path).unwrap(), std::fs::read(own).unwrap());
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
