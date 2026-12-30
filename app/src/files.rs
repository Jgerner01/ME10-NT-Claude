//! Zweck:    Laden, Speichern (immer DXF), Rückfrage bei ungespeicherter Zeichnung,
//!           zuletzt benutzte Zeichnung und das Fenster „Einstellungen“
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::model::Drawing;
use crate::{dxf, mi, settings};
use eframe::egui;
use std::path::{Path, PathBuf};

/// Was nach der Rückfrage „speichern?“ geschehen soll
#[derive(Clone, Copy, PartialEq)]
pub enum Pending {
    Quit,
    New,
    Open,
}

/// Dateiname mit Endung .dxf; aus `.mi` wird `.dxf`, andere Punkte im Namen bleiben erhalten.
pub fn dxf_path(path: &Path) -> PathBuf {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    match ext.as_deref() {
        Some("dxf") => path.to_path_buf(),
        Some("mi") => path.with_extension("dxf"),
        _ => {
            let mut name = path.as_os_str().to_os_string();
            name.push(".dxf");
            PathBuf::from(name)
        }
    }
}

impl App {
    /// Weicht die Zeichnung vom zuletzt geladenen bzw. gespeicherten DXF-Stand ab?
    pub fn unsaved(&self) -> bool {
        dxf::write_dxf(&self.doc) != self.saved
    }

    pub fn load(&mut self, path: PathBuf) {
        let path = std::path::absolute(&path).unwrap_or(path);
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => return self.msg = format!("Datei nicht lesbar: {}: {e}", path.display()),
        };
        let is_mi = mi::looks_like_mi(&bytes);
        let doc = match if is_mi { mi::read_mi(&bytes) } else { dxf::read_dxf(&bytes) } {
            Ok(d) => d,
            Err(e) => return self.msg = format!("Fehler beim Lesen: {e}"),
        };
        let n = doc.ents.len();
        self.doc = doc;
        self.undo.clear();
        self.redo.clear();
        self.cancel();
        // eine MI-Zeichnung gibt es noch nicht als DXF: sie gilt als ungespeichert
        self.saved = if is_mi { Vec::new() } else { dxf::write_dxf(&self.doc) };
        self.file = (!is_mi).then(|| path.clone());
        self.source = Some(path.clone());
        self.fit_pending = true;
        self.sel_layer = 0;
        self.msg = format!("{} gelesen: {} Elemente, {} Layer", path.display(), n, self.doc.layers.len());
        self.remember(&path);
    }

    pub fn save_to(&mut self, path: PathBuf) -> bool {
        let target = dxf_path(&path);
        // der Windows-Dialog hat nur beim gewählten Namen nach dem Überschreiben gefragt
        if target != path && target.exists() {
            let answer = rfd::MessageDialog::new()
                .set_title("Speichern")
                .set_description(format!("{} ist bereits vorhanden. Überschreiben?", target.display()))
                .set_buttons(rfd::MessageButtons::YesNo)
                .show();
            if answer != rfd::MessageDialogResult::Yes {
                return false;
            }
        }
        let bytes = dxf::write_dxf(&self.doc);
        match std::fs::write(&target, &bytes) {
            Ok(()) => {
                self.msg = format!("Gespeichert als DXF: {}", target.display());
                self.saved = bytes;
                self.file = Some(target.clone());
                self.source = Some(target.clone());
                self.remember(&target);
                true
            }
            Err(e) => {
                self.msg = format!("Speichern fehlgeschlagen: {e}");
                false
            }
        }
    }

    /// Speichert unter dem bisherigen Namen oder fragt nach einem. `false`: nicht gespeichert.
    pub fn save(&mut self) -> bool {
        match self.file.clone() {
            Some(f) => self.save_to(f),
            None => self.save_as(),
        }
    }

    pub fn save_as(&mut self) -> bool {
        let name = self.source.as_deref().map(dxf_path).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
        let mut dlg = rfd::FileDialog::new()
            .set_title("Speichern unter (DXF)")
            .set_file_name(name.unwrap_or_else(|| "zeichnung.dxf".into()))
            .add_filter("DXF-Zeichnung (*.dxf)", &["dxf"]);
        if let Some(dir) = self.start_dir(self.file.as_deref()) {
            dlg = dlg.set_directory(dir);
        }
        match dlg.save_file() {
            Some(p) => self.save_to(p),
            None => false,
        }
    }

    /// Startordner der Dateidialoge: Ordner der angegebenen Datei, sonst Standardverzeichnis, sonst letzte Datei.
    fn start_dir(&self, file: Option<&Path>) -> Option<PathBuf> {
        let standard = Some(PathBuf::from(self.prefs.drawing_dir.trim())).filter(|d| d.is_dir());
        let parent = |p: &Path| p.parent().map(Path::to_path_buf);
        file.and_then(parent).or(standard).or_else(|| self.source.as_deref().and_then(parent))
    }

    pub fn open_dialog(&mut self) {
        if self.unsaved() {
            return self.pending = Some(Pending::Open);
        }
        self.pick_and_load();
    }

    fn pick_and_load(&mut self) {
        // ME10-Dateien haben meist keine Endung: "" ergibt das Windows-Muster "*."
        let mut dlg = rfd::FileDialog::new()
            .set_title("Öffnen")
            .add_filter("Zeichnungen (ME10 ohne Endung, MI, DXF)", &["", "mi", "dxf"])
            .add_filter("ME10-Modell (ohne Endung, *.mi)", &["", "mi"])
            .add_filter("DXF-Zeichnung (*.dxf)", &["dxf"])
            .add_filter("Alle Dateien", &["*"]);
        if let Some(dir) = self.start_dir(None) {
            dlg = dlg.set_directory(dir);
        }
        if let Some(p) = dlg.pick_file() {
            self.load(p);
        }
    }

    pub fn new_doc(&mut self) {
        if self.unsaved() {
            return self.pending = Some(Pending::New);
        }
        self.clear_doc();
    }

    fn clear_doc(&mut self) {
        self.doc = Drawing::default();
        self.undo.clear();
        self.redo.clear();
        self.file = None;
        self.source = None;
        self.saved = dxf::write_dxf(&self.doc);
        self.cancel();
        self.msg = "Neue Zeichnung".into();
    }

    fn remember(&mut self, path: &Path) {
        self.prefs.last_file = Some(path.to_path_buf());
        // Prüfläufe (--screenshot) und Tests ändern keine Vorgaben
        if let Some(file) = self.prefs_file.clone() {
            if let Err(e) = settings::update(&file, |s| s.last_file = Some(path.to_path_buf())) {
                self.msg = format!("Einstellungen nicht gespeichert: {e}");
            }
        }
    }

    /// Beim Programmstart: Vorgaben lesen und die genannte oder zuletzt benutzte Zeichnung laden.
    pub fn start(&mut self, open: Option<PathBuf>) {
        self.saved = dxf::write_dxf(&self.doc);
        if self.shot.is_none() && !cfg!(test) {
            self.prefs_file = settings::path();
        }
        if let Some(f) = &self.prefs_file {
            self.prefs = settings::read(f);
        }
        let last = self.prefs.last_file.clone().filter(|_| self.prefs.load_last);
        if let Some(p) = open.or(last) {
            self.load(p);
        }
    }

    /// Rückfrage beim Beenden, Neu und Öffnen sowie das Einstellungsfenster; in jedem Frame aufrufen.
    pub fn file_windows(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested()) && self.shot.is_none() && !self.quit_confirmed && self.unsaved() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.pending = Some(Pending::Quit);
        }
        if let Some(what) = self.pending {
            let mut answer = None;
            egui::Modal::new(egui::Id::new("unsaved")).show(ctx, |ui| {
                ui.label("Die aktuelle Zeichnung ist noch nicht (als DXF) gespeichert.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button("Speichern").clicked() {
                        answer = Some(Some(true));
                    }
                    if ui.button("Verwerfen").clicked() {
                        answer = Some(Some(false));
                    }
                    if ui.button("Abbrechen").clicked() {
                        answer = Some(None);
                    }
                });
            });
            if let Some(answer) = answer {
                self.pending = None;
                let proceed = match answer {
                    Some(true) => self.save(),
                    Some(false) => true,
                    None => false,
                };
                if proceed {
                    match what {
                        Pending::Quit => {
                            self.quit_confirmed = true;
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        Pending::New => self.clear_doc(),
                        Pending::Open => self.pick_and_load(),
                    }
                }
            }
        }
        self.settings_window(ctx);
    }

    pub fn open_settings(&mut self) {
        if let Some(f) = &self.prefs_file {
            self.prefs = settings::read(f);
        }
        self.prefs_edit = Some(self.prefs.clone());
    }

    fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.prefs_edit.take() else { return };
        let (mut ok, mut cancel, mut open) = (false, false, true);
        egui::Window::new("Einstellungen").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label("Standardverzeichnis für Zeichnungen:");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut edit.drawing_dir).desired_width(340.0));
                if ui.button("Auswählen …").clicked() {
                    if let Some(d) = rfd::FileDialog::new().set_directory(&edit.drawing_dir).pick_folder() {
                        edit.drawing_dir = d.display().to_string();
                    }
                }
            });
            if !edit.drawing_dir.trim().is_empty() && !Path::new(edit.drawing_dir.trim()).is_dir() {
                ui.colored_label(egui::Color32::from_rgb(200, 90, 90), "Dieser Ordner ist nicht vorhanden.");
            }
            ui.checkbox(&mut edit.load_last, "Zuletzt benutzte Zeichnung beim Start laden");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ok = ui.button("Speichern").clicked();
                cancel = ui.button("Abbrechen").clicked();
            });
        });
        if ok {
            self.prefs = edit.clone();
            if let Some(file) = &self.prefs_file {
                let result = settings::update(file, |s| {
                    s.drawing_dir = edit.drawing_dir.clone();
                    s.load_last = edit.load_last;
                });
                self.msg = match result {
                    Ok(_) => "Einstellungen gespeichert".into(),
                    Err(e) => format!("Einstellungen nicht gespeichert: {e}"),
                };
            }
        } else if open && !cancel {
            self.prefs_edit = Some(edit);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn always_saves_as_dxf() {
        for (input, expected) in [("a", "a.dxf"), ("a.DXF", "a.DXF"), ("a.mi", "a.dxf"), ("plan.v2", "plan.v2.dxf")] {
            assert_eq!(dxf_path(Path::new(input)), PathBuf::from(expected), "{input}");
        }
    }

    #[test]
    fn detects_unsaved_changes() {
        let mut a = App::new(None, None);
        assert!(!a.unsaved());
        a.doc.layers[0].name = "neu".into();
        assert!(a.unsaved());
        let file = std::env::temp_dir().join(format!("me10-save-{}", std::process::id()));
        assert!(a.save_to(file.clone()));
        assert!(!a.unsaved());
        a.load(dxf_path(&file));
        assert!(!a.unsaved(), "frisch geladen");
        let _ = std::fs::remove_file(dxf_path(&file));
    }
}
