//! Zweck:    Laden, Speichern (immer DXF), Rückfrage bei ungespeicherter Zeichnung,
//!           zuletzt benutzte Zeichnung und Versionen
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::model::{Drawing, Sheet, TitleInfo};
use crate::{dxf, frame, mi, scale, settings, versions};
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
        self.place(&mut doc);
        self.doc = doc;
        self.restyle_help();
        (self.title_edit, self.title_asked, self.adopt_offer, self.field_edit) = (None, false, false, None);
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
        self.fill_customer(&path);
        self.remember(&path);
    }

    /// Blattlage für Zeichnungen ohne gespeicherte Angabe
    fn place(&self, doc: &mut Drawing) {
        if !doc.origin.x.is_finite() || !doc.origin.y.is_finite() {
            frame::center(doc, &self.prefs);
        }
    }

    /// Datum und Version für das Beschriftungsfeld, bevor nach `target` gespeichert wird
    fn stamp(&mut self, target: &Path) {
        let changed = self.unsaved() || self.file.as_deref() != Some(target) || !target.exists();
        let last = versions::list(&self.version_folder(target), target).last().map_or(0, |v| v.0);
        let info = &mut self.doc.info;
        if info.created.is_empty() {
            info.created = frame::today();
            if info.ersteller.is_empty() {
                info.ersteller = self.prefs.author.clone();
            }
        }
        if changed {
            info.changed = frame::today();
            // der bisherige Stand erhält beim Sichern die nächste Nummer, der neue die übernächste
            info.version = last + if target.exists() { 2 } else { 1 };
        }
    }

    /// Kundenangaben aus der Kundendatei übernehmen, solange die Zeichnung keine hat.
    fn fill_customer(&mut self, drawing: &Path) {
        let TitleInfo { kunde, strasse, ort, auftrag, .. } = &self.doc.info;
        if ![kunde, strasse, ort, auftrag].iter().all(|s| s.is_empty()) {
            return;
        }
        if let Some(c) = frame::find_customer_file(drawing, &self.prefs).and_then(|f| frame::read_customer(&f)) {
            let clean = self.saved == dxf::write_dxf(&self.doc);
            let i = &mut self.doc.info;
            (i.kunde, i.strasse, i.ort, i.auftrag) = (c.name, c.strasse, c.ort, c.auftrag);
            // das Ergänzen beim Öffnen allein verlangt kein Speichern
            if clean {
                self.saved = dxf::write_dxf(&self.doc);
            }
        }
    }

    /// Einmal nach den Kundenangaben fragen, wenn es keine Kundendatei gibt.
    fn ask_customer(&mut self, drawing: &Path) {
        if self.prefs.frame_on && self.prefs.block_on && !self.title_asked && self.doc.info.kunde.is_empty() && frame::find_customer_file(drawing, &self.prefs).is_none() && !cfg!(test) && self.pending.is_none() {
            self.title_asked = true;
            self.open_title();
        }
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
        let before = self.doc.info.clone();
        self.stamp(&target);
        let prims = frame::auto_layout(&self.doc, &self.prefs, &self.font, Some(&target));
        let font = if self.font.data.is_some() { self.prefs.font_file.as_str() } else { "" };
        let bytes = dxf::write_dxf_with(&self.doc, &prims, font);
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
                    self.doc.info = before;
                    self.msg = "Nicht gespeichert".into();
                    return false;
                }
                None
            }
        };
        let new_file = !target.exists();
        match std::fs::write(&target, &bytes) {
            Ok(()) => {
                let note = number.map(|n| format!(" (vorheriger Stand: Version {n})")).unwrap_or_default();
                self.msg = format!("Gespeichert als DXF: {}{note}", target.display());
                self.saved = dxf::write_dxf(&self.doc);
                self.file = Some(target.clone());
                self.source = Some(target.clone());
                self.remember(&target);
                if !self.doc.info.kunde.is_empty() && frame::find_customer_file(&target, &self.prefs).is_none() {
                    self.write_customer();
                }
                self.ask_customer(&target);
                if new_file && !self.doc.has_own_frame() && !cfg!(test) {
                    self.offer_frame();
                }
                true
            }
            Err(e) => {
                self.doc.info = before;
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
        self.apply_prefs();
        self.undo.clear();
        self.redo.clear();
        self.file = None;
        self.source = None;
        (self.title_edit, self.title_asked, self.adopt_offer, self.field_edit) = (None, false, false, None);
        self.saved = dxf::write_dxf(&self.doc);
        self.cancel();
        self.msg = "Neue Zeichnung".into();
    }

    /// Leere Zeichnung mit den Vorgaben für Maßstab, Blatt und Größen
    pub fn fresh_doc(&self) -> Drawing {
        let p = &self.prefs;
        let mut d = Drawing::default();
        d.style.scale = p.default_scale.max(1e-3);
        d.style.text_size = p.text_size.max(0.1);
        d.style.arrow_len = p.arrow_len.max(0.1);
        (d.style.ext_len, d.style.offset_point, d.style.text_gap, d.style.offset_line, d.style.decimals) = (p.ext_len, p.offset_point, p.text_gap, p.offset_line, p.decimals.min(6));
        d.sheet = Sheet { format: p.default_format, landscape: p.default_landscape, custom: (p.custom_w, p.custom_h) };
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
        self.apply_prefs();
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
            egui::Modal::new(egui::Id::unique("unsaved")).show(ctx, |ui| {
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
        self.title_window(ctx);
        self.adopt_window(ctx);
        self.field_window(ctx);
        self.props_window(ctx);
        self.versions_window(ctx);
    }
}

impl App {
    pub fn version_root(&self) -> PathBuf {
        versions::root(&self.prefs.drawing_dir, &self.prefs.version_dir)
    }

    pub fn version_folder(&self, file: &Path) -> PathBuf {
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
            Ok(mut doc) => {
                self.place(&mut doc);
                self.doc = doc;
                self.restyle_help();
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
