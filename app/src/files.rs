//! Zweck:    Laden, Speichern (immer DXF), Rückfrage bei ungespeicherter Zeichnung,
//!           zuletzt benutzte Zeichnung und das Fenster „Einstellungen“
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::model::{Drawing, Sheet};
use crate::{dxf, mi, scale, settings, versions};
use eframe::egui;
use std::path::{Path, PathBuf};

/// Was nach der Rückfrage „speichern?“ geschehen soll
#[derive(Clone, Copy, PartialEq)]
pub enum Pending {
    Quit,
    New,
    Open,
    /// gesicherten Stand (`App::restore`) öffnen
    Restore,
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
        let mut doc = match if is_mi { mi::read_mi(&bytes) } else { dxf::read_dxf(&bytes) } {
            Ok(d) => d,
            Err(e) => return self.msg = format!("Fehler beim Lesen: {e}"),
        };
        let mut estimated = String::new();
        if is_mi {
            doc.sheet = self.fresh_doc().sheet;
            doc.style = self.fresh_doc().style;
            doc.style.scale = scale::estimate(&doc);
            estimated = format!(", Maßstab {} geschätzt", scale::label(doc.style.scale));
        }
        let n = doc.ents.len();
        self.doc = doc;
        self.undo.clear();
        self.redo.clear();
        self.cancel();
        // eine MI-Zeichnung gibt es noch nicht als DXF: sie gilt als ungespeichert
        self.saved = if is_mi { Vec::new() } else { dxf::write_dxf(&self.doc) };
        self.file = (!is_mi).then(|| path.clone());
        self.source = Some(path.clone());
        if versions::relative(&path, &self.version_root()).is_some() {
            // ein gesicherter Stand bleibt unverändert: Speichern fragt nach einem neuen Namen
            (self.file, self.source) = (None, None);
        }
        self.fit_pending = true;
        self.sel_layer = 0;
        self.msg = format!("{} gelesen: {} Elemente, {} Layer{estimated}", path.display(), n, self.doc.layers.len());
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
        let number = match versions::archive(&target, &bytes, &self.version_folder(&target)) {
            Ok(n) => n,
            Err(e) => {
                let answer = rfd::MessageDialog::new()
                    .set_level(rfd::MessageLevel::Warning)
                    .set_title("Versionssicherung fehlgeschlagen")
                    .set_description(format!("Der bisherige Stand konnte nicht gesichert werden:\n{e}\n\nTrotzdem überschreiben?"))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show();
                if answer != rfd::MessageDialogResult::Yes {
                    self.msg = "Nicht gespeichert".into();
                    return false;
                }
                None
            }
        };
        match std::fs::write(&target, &bytes) {
            Ok(()) => {
                let note = number.map(|n| format!(" (vorheriger Stand: Version {n})")).unwrap_or_default();
                self.msg = format!("Gespeichert als DXF: {}{note}", target.display());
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
        self.doc = self.fresh_doc();
        self.text_h = self.doc.style.text_size;
        self.undo.clear();
        self.redo.clear();
        self.file = None;
        self.source = None;
        self.saved = dxf::write_dxf(&self.doc);
        self.cancel();
        self.msg = "Neue Zeichnung".into();
    }

    /// Leere Zeichnung mit den Vorgaben für Maßstab, Blatt und Größen
    fn fresh_doc(&self) -> Drawing {
        let p = &self.prefs;
        let mut d = Drawing::default();
        d.style.scale = p.default_scale.max(1e-3);
        d.style.text_size = p.text_size.max(0.1);
        d.style.arrow_len = p.arrow_len.max(0.1);
        d.sheet = Sheet { a3: p.default_a3, landscape: p.default_landscape };
        d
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
        if self.shot.is_none() && !cfg!(test) {
            self.prefs_file = settings::path();
        }
        if let Some(f) = &self.prefs_file {
            self.prefs = settings::read(f);
        }
        self.doc = self.fresh_doc();
        self.text_h = self.doc.style.text_size;
        self.saved = dxf::write_dxf(&self.doc);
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
                        Pending::Restore => self.open_version(),
                    }
                }
            }
        }
        self.settings_window(ctx);
        self.versions_window(ctx);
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
            ui.add_space(4.0);
            ui.label("Versionsverzeichnis für ältere Stände:");
            ui.horizontal(|ui| {
                let default = versions::root(&edit.drawing_dir, "").display().to_string();
                ui.add(egui::TextEdit::singleline(&mut edit.version_dir).desired_width(340.0).hint_text(default));
                if ui.button("Auswählen …").clicked() {
                    if let Some(d) = rfd::FileDialog::new().set_directory(&edit.version_dir).pick_folder() {
                        edit.version_dir = d.display().to_string();
                    }
                }
            });
            ui.add_space(4.0);
            ui.separator();
            ui.label("Vorgaben für neue Zeichnungen:");
            egui::Grid::new("defaults").num_columns(2).show(ui, |ui| {
                ui.label("Maßstab");
                egui::ComboBox::from_id_salt("def_scale").selected_text(scale::label(edit.default_scale)).show_ui(ui, |ui| {
                    for s in scale::SCALES {
                        ui.selectable_value(&mut edit.default_scale, s, scale::label(s));
                    }
                });
                ui.end_row();
                ui.label("Blatt");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut edit.default_a3, false, "A4");
                    ui.radio_value(&mut edit.default_a3, true, "A3");
                    ui.separator();
                    ui.radio_value(&mut edit.default_landscape, true, "quer");
                    ui.radio_value(&mut edit.default_landscape, false, "hoch");
                });
                ui.end_row();
                ui.label("Texthöhe (mm auf Papier)");
                ui.add(egui::DragValue::new(&mut edit.text_size).speed(0.1).range(1.0..=20.0));
                ui.end_row();
                ui.label("Pfeillänge (mm auf Papier)");
                ui.add(egui::DragValue::new(&mut edit.arrow_len).speed(0.1).range(1.0..=20.0));
                ui.end_row();
            });
            ui.separator();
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
                    s.version_dir = edit.version_dir.clone();
                    s.load_last = edit.load_last;
                    (s.default_scale, s.default_a3, s.default_landscape) = (edit.default_scale, edit.default_a3, edit.default_landscape);
                    (s.text_size, s.arrow_len) = (edit.text_size, edit.arrow_len);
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

impl App {
    fn version_root(&self) -> PathBuf {
        versions::root(&self.prefs.drawing_dir, &self.prefs.version_dir)
    }

    fn version_folder(&self, file: &Path) -> PathBuf {
        versions::folder(file, &self.prefs.drawing_dir, &self.version_root())
    }

    pub fn open_versions(&mut self) {
        let Some(file) = &self.file else {
            return self.msg = "Versionen gibt es erst für eine als DXF gespeicherte Zeichnung".into();
        };
        let mut list = versions::list(&self.version_folder(file), file);
        list.reverse();
        self.version_list = Some(list);
    }

    /// Lädt den gewählten Stand als ungespeicherte Fassung der aktuellen Zeichnung.
    fn open_version(&mut self) {
        let Some(path) = self.restore.take() else { return };
        match std::fs::read(&path).map_err(|e| e.to_string()).and_then(|b| dxf::read_dxf(&b)) {
            Ok(doc) => {
                self.doc = doc;
                self.undo.clear();
                self.redo.clear();
                self.cancel();
                self.saved = Vec::new();
                self.fit_pending = true;
                self.sel_layer = 0;
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.msg = format!("{name} geöffnet. Speichern ersetzt die Zeichnung und sichert den jetzigen Stand.");
            }
            Err(e) => self.msg = format!("Version nicht lesbar: {e}"),
        }
    }

    fn versions_window(&mut self, ctx: &egui::Context) {
        let Some(list) = self.version_list.take() else { return };
        let (mut open, mut chosen) = (true, None);
        egui::Window::new("Versionen").open(&mut open).collapsible(false).show(ctx, |ui| {
            if let Some(f) = &self.file {
                ui.label(f.display().to_string());
                ui.small(self.version_folder(f).display().to_string());
            }
            ui.separator();
            if list.is_empty() {
                ui.label("Noch keine älteren Stände vorhanden.");
            }
            egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                egui::Grid::new("versions").num_columns(4).striped(true).show(ui, |ui| {
                    for (number, path) in &list {
                        let meta = std::fs::metadata(path).ok();
                        let date = meta.as_ref().and_then(|m| m.modified().ok()).map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%d.%m.%Y %H:%M").to_string());
                        ui.label(format!("{number}"));
                        ui.label(date.unwrap_or_default());
                        ui.label(format!("{:.1} kB", meta.map_or(0, |m| m.len()) as f64 / 1000.0));
                        if ui.button("Öffnen").clicked() {
                            chosen = Some(path.clone());
                        }
                        ui.end_row();
                    }
                });
            });
        });
        if let Some(path) = chosen {
            self.restore = Some(path);
            if self.unsaved() {
                self.pending = Some(Pending::Restore);
            } else {
                self.open_version();
            }
        } else if open {
            self.version_list = Some(list);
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
    fn saving_keeps_the_previous_state() {
        let dir = std::env::temp_dir().join(format!("me10-restore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut a = App::new(None, None);
        a.prefs.version_dir = dir.join("v").display().to_string();
        let file = dir.join("Plan.dxf");
        a.doc.layer_index("alt");
        assert!(a.save_to(file.clone()));
        a.doc.layer_index("neu");
        assert!(a.save_to(file.clone()));
        a.open_versions();
        let list = a.version_list.clone().unwrap();
        assert_eq!(list.len(), 1);
        a.restore = Some(list[0].1.clone());
        a.open_version();
        assert!(a.doc.layers.iter().any(|l| l.name == "alt") && !a.doc.layers.iter().any(|l| l.name == "neu"));
        assert!(a.unsaved());
        assert!(a.save());
        assert_eq!(versions::list(&a.version_folder(&file), &file).len(), 2);
        a.load(list[0].1.clone());
        assert!(a.file.is_none(), "ein gesicherter Stand wird nie direkt überschrieben");
        let _ = std::fs::remove_dir_all(dir);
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
