//! Zweck:    Fenster „Einstellungen“ (alle Vorgaben in Registern), Fenster „Beschriftung“
//!           und das Übernehmen der Vorgaben samt Zeichnungsschrift
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::font::{self, Font};
use crate::model::{ArrowMode, Format, LType, TitleInfo};
use crate::{frame, scale, settings, versions};
use eframe::egui::{self, Color32, DragValue, FontFamily, Ui};
use std::path::Path;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tab {
    General,
    Sheet,
    Block,
    Dim,
}

const RED: Color32 = Color32::from_rgb(200, 90, 90);
/// Name der Zeichnungsschrift in egui
const NORM: &str = "norm";

/// Zahlenfeld als Zeile einer zweispaltigen Tabelle
fn number(ui: &mut Ui, label: &str, value: &mut f64, range: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.add(DragValue::new(value).speed(0.1).range(range));
    ui.end_row();
}

fn text(ui: &mut Ui, label: &str, value: &mut String) {
    ui.label(label);
    ui.add(egui::TextEdit::singleline(value).desired_width(300.0));
    ui.end_row();
}

fn folder(ui: &mut Ui, value: &mut String, hint: String) {
    ui.horizontal(|ui| {
        ui.add(egui::TextEdit::singleline(value).desired_width(340.0).hint_text(hint));
        if ui.button("Auswählen …").clicked() {
            if let Some(d) = rfd::FileDialog::new().set_directory(value.as_str()).pick_folder() {
                *value = d.display().to_string();
            }
        }
    });
}

impl App {
    /// Vorgaben, die auch während der Sitzung gelten, übernehmen.
    fn apply_corner_prefs(&mut self) {
        self.fillet_radius = self.prefs.fillet_radius.max(0.1);
        self.chamfer = self.prefs.chamfer.max(0.1);
        self.array_count = self.prefs.array_count.clamp(2.0, 1000.0) as usize;
    }

    pub fn apply_prefs(&mut self) {
        self.text_h = self.doc.style.text_size;
        self.grid_step = self.prefs.grid_step.max(0.1);
        self.snap_line = self.prefs.line_snap;
        self.connect = self.prefs.connect;
        self.apply_corner_prefs();
        self.hatch_angle = self.prefs.hatch_angle;
        self.hatch_dist = self.prefs.hatch_dist.max(0.1);
        self.load_font();
    }

    fn load_font(&mut self) {
        let name = self.prefs.font_file.trim().to_string();
        if self.font_loaded.as_deref() == Some(&name) {
            return;
        }
        self.font_loaded = Some(name.clone());
        let (loaded, note) = if name.is_empty() {
            (Font::default(), "Standardschrift".to_string())
        } else {
            match font::find(&name).ok_or_else(|| "nicht gefunden".to_string()).and_then(|p| Font::load(&p).map(|f| (f, p))) {
                Ok((f, p)) => (f, format!("geladen: {}", p.display())),
                Err(e) => (Font::default(), format!("{name}: {e}, Standardschrift wird benutzt")),
            }
        };
        self.font = Arc::new(loaded);
        self.font_note = note;
        self.font_install = 2;
    }

    /// Schrift in die Oberfläche einsetzen; sie ist erst im folgenden Bild verfügbar.
    pub fn install_font(&mut self, ctx: &egui::Context) {
        match self.font_install {
            2 => {
                let mut fonts = egui::FontDefinitions::default();
                if let Some(data) = &self.font.data {
                    fonts.font_data.insert(NORM.into(), Arc::new(egui::FontData::from_owned(data.clone())));
                    let mut family = vec![NORM.to_string()];
                    family.extend(fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
                    fonts.families.insert(FontFamily::Name(NORM.into()), family);
                }
                self.font_family = FontFamily::Proportional;
                ctx.set_fonts(fonts);
                self.font_install = 1;
                ctx.request_repaint();
            }
            1 => {
                if self.font.data.is_some() {
                    self.font_family = FontFamily::Name(NORM.into());
                }
                self.font_install = 0;
                ctx.request_repaint();
            }
            _ => {}
        }
    }

    pub fn open_settings(&mut self, tab: Tab) {
        if let Some(f) = &self.prefs_file {
            self.prefs = settings::read(f);
        }
        self.prefs_edit = Some(self.prefs.clone());
        self.settings_tab = tab;
    }

    pub fn settings_window(&mut self, ctx: &egui::Context) {
        let Some(mut edit) = self.prefs_edit.take() else { return };
        let (mut ok, mut cancel, mut open) = (false, false, true);
        egui::Window::new("Einstellungen").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (tab, name) in [(Tab::General, "Allgemein"), (Tab::Sheet, "Blatt und Rahmen"), (Tab::Block, "Beschriftungsfeld"), (Tab::Dim, "Bemaßung und Text")] {
                    ui.selectable_value(&mut self.settings_tab, tab, name);
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height((ctx.content_rect().height() - 200.0).max(200.0)).show(ui, |ui| match self.settings_tab {
                Tab::General => {
                    ui.label("Standardverzeichnis für Zeichnungen:");
                    folder(ui, &mut edit.drawing_dir, String::new());
                    if !edit.drawing_dir.trim().is_empty() && !Path::new(edit.drawing_dir.trim()).is_dir() {
                        ui.colored_label(RED, "Dieser Ordner ist nicht vorhanden.");
                    }
                    ui.add_space(4.0);
                    ui.label("Versionsverzeichnis für ältere Stände:");
                    let default = versions::root(&edit.drawing_dir, "").display().to_string();
                    folder(ui, &mut edit.version_dir, default);
                    ui.add_space(4.0);
                    ui.label("Ordner für heruntergeladene Anleitungen:");
                    folder(ui, &mut edit.manual_dir, "Download-Ordner".into());
                    ui.add_space(4.0);
                    ui.checkbox(&mut edit.load_last, "Zuletzt benutzte Zeichnung beim Start laden");
                    egui::Grid::new("general").num_columns(2).show(ui, |ui| number(ui, "Rasterweite (mm in der Zeichnung)", &mut edit.grid_step, 0.1..=1000.0));
                    ui.separator();
                    ui.strong("Ändern");
                    ui.checkbox(&mut edit.connect, "Anschluss: anliegende Linien und Maße mitziehen");
                    egui::Grid::new("modify").num_columns(2).show(ui, |ui| {
                        number(ui, "Rundung: Radius (mm)", &mut edit.fillet_radius, 0.1..=10000.0);
                        number(ui, "Fase (mm)", &mut edit.chamfer, 0.1..=10000.0);
                        number(ui, "Reihe: Anzahl", &mut edit.array_count, 2.0..=1000.0);
                    });
                    ui.separator();
                    ui.strong("Fang");
                    ui.checkbox(&mut edit.line_snap, "Linienfang: Punkte auf Linien und Rechteckseiten fangen");
                    egui::Grid::new("snap").num_columns(2).show(ui, |ui| number(ui, "Fangbereich (Bildpunkte)", &mut edit.snap_radius, 2.0..=50.0));
                    ui.separator();
                    ui.strong("Hilfslinien");
                    egui::Grid::new("help").num_columns(2).show(ui, |ui| {
                        text(ui, "Layer", &mut edit.help_layer);
                        ui.label("Farbe");
                        let color = crate::app::BASIC_COLORS.iter().find(|c| c.0 == edit.help_color).map_or("Farbe", |c| c.1);
                        egui::ComboBox::from_id_salt("help_color").selected_text(color).show_ui(ui, |ui| {
                            for (n, s) in crate::app::BASIC_COLORS {
                                ui.selectable_value(&mut edit.help_color, n, s);
                            }
                        });
                        ui.end_row();
                        ui.label("Strichart");
                        egui::ComboBox::from_id_salt("help_ltype").selected_text(LType::from_dxf(&edit.help_ltype).label()).show_ui(ui, |ui| {
                            for lt in LType::ALL {
                                ui.selectable_value(&mut edit.help_ltype, lt.dxf_name().to_string(), lt.label());
                            }
                        });
                        ui.end_row();
                        number(ui, "Linienstärke (Bildpunkte)", &mut edit.help_width, 0.5..=6.0);
                        number(ui, "Strichlänge (klein = fein)", &mut edit.help_dash, 0.5..=6.0);
                    });
                }
                Tab::Sheet => {
                    ui.strong("Neue Zeichnungen");
                    egui::Grid::new("sheet_new").num_columns(2).show(ui, |ui| {
                        ui.label("Maßstab");
                        egui::ComboBox::from_id_salt("def_scale").selected_text(scale::label(edit.default_scale)).show_ui(ui, |ui| {
                            for s in scale::SCALES {
                                ui.selectable_value(&mut edit.default_scale, s, scale::label(s));
                            }
                        });
                        ui.end_row();
                        ui.label("Blattformat");
                        ui.horizontal(|ui| {
                            for f in Format::ALL {
                                ui.radio_value(&mut edit.default_format, f, f.label());
                            }
                        });
                        ui.end_row();
                        ui.label("Ausrichtung");
                        ui.horizontal(|ui| {
                            ui.radio_value(&mut edit.default_landscape, true, "quer");
                            ui.radio_value(&mut edit.default_landscape, false, "hoch");
                        });
                        ui.end_row();
                        number(ui, "Freies Format: Seite 1 (mm)", &mut edit.custom_w, 50.0..=5000.0);
                        number(ui, "Freies Format: Seite 2 (mm)", &mut edit.custom_h, 50.0..=5000.0);
                    });
                    ui.separator();
                    ui.strong("Zeichnungsrahmen (alle Zeichnungen)");
                    ui.checkbox(&mut edit.frame_on, "Rahmen und Beschriftungsfeld zeigen und ausgeben");
                    egui::Grid::new("frame").num_columns(2).show(ui, |ui| {
                        number(ui, "Abstand links (mm)", &mut edit.margin_left, 0.0..=100.0);
                        number(ui, "Abstand rechts (mm)", &mut edit.margin_right, 0.0..=100.0);
                        number(ui, "Abstand oben (mm)", &mut edit.margin_top, 0.0..=100.0);
                        number(ui, "Abstand unten (mm)", &mut edit.margin_bottom, 0.0..=100.0);
                        number(ui, "Strichstärke Rahmen (mm)", &mut edit.frame_width, 0.05..=3.0);
                        number(ui, "Druck: breite Linien (mm)", &mut edit.line_wide, 0.05..=3.0);
                        number(ui, "Druck: schmale Linien (mm)", &mut edit.line_thin, 0.05..=3.0);
                    });
                }
                Tab::Block => {
                    ui.checkbox(&mut edit.block_on, "Beschriftungsfeld (Vorgabe für Zeichnungen)");
                    ui.checkbox(&mut edit.offer_adopt, "Übernahme in einen Layer anbieten");
                    egui::Grid::new("block_text").num_columns(2).show(ui, |ui| {
                        text(ui, "Firma", &mut edit.company);
                        text(ui, "Ersteller (Vorgabe)", &mut edit.author);
                        text(ui, "Copyright-Zeile", &mut edit.copyright);
                        text(ui, "Name der Kundendatei", &mut edit.customer_file);
                        text(ui, "Layer für übernommenen Rahmen", &mut edit.frame_layer);
                        text(ui, "Schriftdatei (TTF)", &mut edit.font_file);
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Schrift auswählen …").clicked() {
                            if let Some(f) = rfd::FileDialog::new().add_filter("TrueType-Schrift (*.ttf)", &["ttf"]).pick_file() {
                                edit.font_file = f.display().to_string();
                            }
                        }
                        ui.small(&self.font_note);
                    });
                    ui.small("{jahr} und {firma} werden in der Copyright-Zeile ersetzt. Die Schrift gilt für alle Zeichnungstexte.");
                    ui.separator();
                    egui::Grid::new("block_size").num_columns(2).show(ui, |ui| {
                        number(ui, "Breite (mm)", &mut edit.block_width, 100.0..=400.0);
                        number(ui, "Zeilenhöhe (mm)", &mut edit.row_height, 7.0..=30.0);
                        number(ui, "Abstand der Zeilen unter dem Rahmen (mm)", &mut edit.foot_gap, 0.0..=5.0);
                        number(ui, "Strichstärke innen (mm)", &mut edit.block_line, 0.05..=2.0);
                        number(ui, "Schrifthöhe Überschriften (mm)", &mut edit.label_h, 1.0..=5.0);
                        number(ui, "Schrifthöhe Angaben (mm)", &mut edit.value_h, 1.5..=10.0);
                        number(ui, "Schrifthöhe Zeichnungsname (mm)", &mut edit.name_h, 2.0..=14.0);
                        number(ui, "Schrifthöhe Copyright (mm)", &mut edit.copyright_h, 1.0..=8.0);
                        number(ui, "Schriftgröße Verzeichnis (pt)", &mut edit.path_pt, 4.0..=20.0);
                    });
                }
                Tab::Dim => {
                    ui.strong("Aktuelle Zeichnung (wirkt sofort)");
                    let st = &mut self.doc.style;
                    egui::Grid::new("dim_doc").num_columns(2).show(ui, |ui| {
                        number(ui, "DIM_TEXT_SIZE (Texthöhe, mm auf Papier)", &mut st.text_size, 0.1..=100.0);
                        number(ui, "Pfeillänge (mm auf Papier)", &mut st.arrow_len, 0.1..=50.0);
                        number(ui, "DIM_EXTENSION_LENGTH", &mut st.ext_len, 0.0..=50.0);
                        number(ui, "DIM_OFFSET_POINT", &mut st.offset_point, 0.0..=50.0);
                        number(ui, "DIM_TEXT_GAP", &mut st.text_gap, 0.0..=50.0);
                        number(ui, "DIM_OFFSET_LINE (Maßlinienabstand)", &mut st.offset_line, 0.0..=100.0);
                        ui.label("Nachkommastellen");
                        ui.add(DragValue::new(&mut st.decimals).range(0..=6));
                        ui.end_row();
                        ui.label("ARROW_TYPE");
                        let selected = match st.arrow {
                            ArrowMode::Auto => "Automatisch",
                            ArrowMode::Inside => "Innen",
                            ArrowMode::Outside => "Außen",
                        };
                        egui::ComboBox::from_id_salt("arr").selected_text(selected).show_ui(ui, |ui| {
                            ui.selectable_value(&mut st.arrow, ArrowMode::Auto, "Automatisch");
                            ui.selectable_value(&mut st.arrow, ArrowMode::Inside, "Innen");
                            ui.selectable_value(&mut st.arrow, ArrowMode::Outside, "Außen");
                        });
                        ui.end_row();
                        ui.label("ARROW_FILL");
                        ui.checkbox(&mut st.arrow_fill, "gefüllt");
                        ui.end_row();
                        text(ui, "Maßtext (leer = automatisch, <> = Messwert)", &mut self.dim_text);
                        number(ui, "Texthöhe Text (mm auf Papier)", &mut self.text_h, 0.1..=500.0);
                        number(ui, "Schraffurwinkel (Grad)", &mut self.hatch_angle, -180.0..=180.0);
                        number(ui, "Schraffurabstand (mm auf Papier)", &mut self.hatch_dist, 0.1..=100.0);
                    });
                    if ui.button("Als Vorgabe übernehmen").clicked() {
                        (edit.text_size, edit.arrow_len, edit.ext_len, edit.offset_point) = (st.text_size, st.arrow_len, st.ext_len, st.offset_point);
                        (edit.text_gap, edit.offset_line, edit.decimals) = (st.text_gap, st.offset_line, st.decimals);
                        (edit.hatch_angle, edit.hatch_dist) = (self.hatch_angle, self.hatch_dist);
                    }
                    ui.separator();
                    ui.strong("Vorgaben für neue Zeichnungen");
                    egui::Grid::new("dim_new").num_columns(2).show(ui, |ui| {
                        number(ui, "Texthöhe (mm auf Papier)", &mut edit.text_size, 0.5..=50.0);
                        number(ui, "Pfeillänge", &mut edit.arrow_len, 0.5..=50.0);
                        number(ui, "Überstand Maßhilfslinie", &mut edit.ext_len, 0.0..=50.0);
                        number(ui, "Abstand zum Messpunkt", &mut edit.offset_point, 0.0..=50.0);
                        number(ui, "Abstand Text zur Maßlinie", &mut edit.text_gap, 0.0..=50.0);
                        number(ui, "Maßlinienabstand", &mut edit.offset_line, 0.0..=100.0);
                        ui.label("Nachkommastellen");
                        ui.add(DragValue::new(&mut edit.decimals).range(0..=6));
                        ui.end_row();
                        number(ui, "Schraffurwinkel (Grad)", &mut edit.hatch_angle, -180.0..=180.0);
                        number(ui, "Schraffurabstand", &mut edit.hatch_dist, 0.1..=100.0);
                        text(ui, "Texthöhen für das Mausrad (mm)", &mut edit.text_sizes);
                    });
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ok = ui.button("Speichern").clicked();
                cancel = ui.button("Abbrechen").clicked();
            });
        });
        if ok {
            // Sitzungswerte nur ersetzen, wenn die zugehörige Vorgabe geändert wurde
            if edit.grid_step != self.prefs.grid_step {
                self.grid_step = edit.grid_step;
            }
            if (edit.hatch_angle, edit.hatch_dist) != (self.prefs.hatch_angle, self.prefs.hatch_dist) {
                (self.hatch_angle, self.hatch_dist) = (edit.hatch_angle, edit.hatch_dist);
            }
            if edit.connect != self.prefs.connect {
                self.connect = edit.connect;
            }
            if edit.line_snap != self.prefs.line_snap {
                self.snap_line = edit.line_snap;
            }
            let corner = (edit.fillet_radius, edit.chamfer, edit.array_count) != (self.prefs.fillet_radius, self.prefs.chamfer, self.prefs.array_count);
            self.prefs = edit.clone();
            if corner {
                self.apply_corner_prefs();
            }
            self.restyle_help();
            self.load_font();
            if let Some(file) = &self.prefs_file {
                let result = settings::update(file, |s| {
                    let last = s.last_file.take();
                    *s = edit.clone();
                    s.last_file = last;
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

    /// Fenster „Beschriftung“ mit den Angaben der aktuellen Zeichnung
    pub fn open_title(&mut self) {
        let mut info = self.doc.info.clone();
        if info.ersteller.is_empty() {
            info.ersteller = self.prefs.author.clone();
        }
        self.title_edit = Some(info);
    }

    pub fn title_window(&mut self, ctx: &egui::Context) {
        let Some(mut info) = self.title_edit.take() else { return };
        let (mut ok, mut cancel, mut open) = (false, false, true);
        let drawing = self.file.clone().or_else(|| self.source.clone());
        let found = drawing.as_deref().and_then(|d| frame::find_customer_file(d, &self.prefs));
        egui::Window::new("Beschriftung").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("title").num_columns(2).show(ui, |ui| {
                let TitleInfo { benennung, ersteller, kunde, strasse, ort, auftrag, .. } = &mut info;
                text(ui, "Benennung", benennung);
                text(ui, "Ersteller", ersteller);
                text(ui, "Kunde", kunde);
                text(ui, "Straße", strasse);
                text(ui, "Ort", ort);
                text(ui, "Auftrag", auftrag);
            });
            ui.separator();
            match &found {
                Some(f) => ui.small(format!("Kundendatei: {}", f.display())),
                None if drawing.is_some() => ui.small("Noch keine Kundendatei vorhanden."),
                None => ui.small("Die Kundendatei gibt es erst für eine gespeicherte Zeichnung."),
            };
            ui.horizontal(|ui| {
                if ui.add_enabled(found.is_some(), egui::Button::new("Aus Kundendatei lesen")).clicked() {
                    if let Some(c) = found.as_deref().and_then(frame::read_customer) {
                        (info.kunde, info.strasse, info.ort, info.auftrag) = (c.name, c.strasse, c.ort, c.auftrag);
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ok = ui.button("Übernehmen").clicked();
                cancel = ui.button("Abbrechen").clicked();
            });
        });
        if ok {
            let changed = info != self.doc.info;
            self.apply_info(info);
            if changed && (self.file.is_some() || self.doc.has_own_frame()) {
                self.offer_frame();
            }
        } else if open && !cancel {
            self.title_edit = Some(info);
        }
    }

    /// Angaben in die Zeichnung übernehmen; geänderte Kundendaten gehen zugleich in die Kundendatei.
    pub fn apply_info(&mut self, info: TitleInfo) {
        if info == self.doc.info {
            return;
        }
        let customer = |i: &TitleInfo| [i.kunde.clone(), i.strasse.clone(), i.ort.clone(), i.auftrag.clone()];
        let changed = customer(&info) != customer(&self.doc.info);
        self.push_undo();
        self.doc.info = info;
        if changed {
            self.write_customer();
        }
    }

    /// Schreibt die Kundendatei: die vorhandene, sonst eine neue im Ordner der Zeichnung.
    pub fn write_customer(&mut self) {
        let Some(drawing) = self.file.clone().or_else(|| self.source.clone()) else { return };
        let name = self.prefs.customer_file.trim();
        let new = drawing.parent().filter(|_| !name.is_empty()).filter(|dir| *dir != Path::new(self.prefs.drawing_dir.trim()));
        let Some(path) = frame::find_customer_file(&drawing, &self.prefs).or_else(|| new.map(|d| d.join(name))) else { return };
        let old = std::fs::read(&path).map(|b| crate::dxf::decode_text(&b)).unwrap_or_default();
        let i = &self.doc.info;
        let c = frame::Customer { name: i.kunde.clone(), strasse: i.strasse.clone(), ort: i.ort.clone(), auftrag: i.auftrag.clone() };
        self.msg = match std::fs::write(&path, c.text(&old)) {
            Ok(()) => format!("Kundendatei gespeichert: {}", path.display()),
            Err(e) => format!("Kundendatei nicht gespeichert: {e}"),
        };
    }
}
