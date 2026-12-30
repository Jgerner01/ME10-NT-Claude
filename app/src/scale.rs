//! Zweck:    Zeichnungsmaßstab 1:N und Blattformat. Texte und Bemaßungen werden in Millimetern
//!           auf dem Papier angegeben; in der Zeichnung (mm, 1:1) sind sie N-mal so groß.
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::geom::*;
use crate::model::*;
use eframe::egui;

pub const SCALES: [f64; 9] = [1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0, 100.0];

pub fn label(n: f64) -> String {
    format!("1:{n}")
}

/// Blattgröße in mm (Breite, Höhe)
pub fn sheet_mm(s: Sheet) -> (f64, f64) {
    let (a, b) = match s.format {
        Format::A4 => (297.0, 210.0),
        Format::A3 => (420.0, 297.0),
        Format::A2 => (594.0, 420.0),
        Format::A1 => (841.0, 594.0),
        Format::A0 => (1189.0, 841.0),
        Format::Custom => (s.custom.0.clamp(50.0, 5000.0), s.custom.1.clamp(50.0, 5000.0)),
    };
    let (long, short) = (f64::max(a, b), f64::min(a, b));
    if s.landscape { (long, short) } else { (short, long) }
}

/// Blatt in Zeichnungskoordinaten
pub fn sheet_rect(doc: &Drawing) -> (V, V) {
    let (w, h) = sheet_mm(doc.sheet);
    (doc.origin, doc.origin + v(w, h) * doc.style.scale)
}

/// MI-Dateien enthalten keinen Maßstab: aus der üblichen Texthöhe schätzen, ohne Texte nach der Blattgröße.
pub fn estimate(doc: &Drawing) -> f64 {
    let mut heights: Vec<f64> = doc.ents.iter().filter_map(|e| match &e.kind { Kind::Text { h, .. } => Some(*h), _ => None }).collect();
    if heights.is_empty() {
        let (w, h) = sheet_mm(doc.sheet);
        let mut d = doc.clone();
        let fits = |d: &Drawing, n: f64| d.extents().is_none_or(|(a, b)| b.x - a.x <= (w - 25.0) * n && b.y - a.y <= (h - 20.0) * n);
        return SCALES.into_iter().find(|n| { d.style.scale = *n; fits(&d, *n) }).unwrap_or(SCALES[SCALES.len() - 1]);
    }
    heights.sort_by(f64::total_cmp);
    let n = (heights[heights.len() / 2] / 3.5).max(1e-6);
    SCALES.into_iter().min_by(|a, b| (a / n).ln().abs().total_cmp(&(b / n).ln().abs())).unwrap_or(1.0)
}

impl Drawing {
    /// Alle Bemaßungen übernehmen Größen und Maßstab der Zeichnung; die Pfeilart bleibt je Maß.
    pub fn apply_dim_sizes(&mut self) {
        let style = self.style.clone();
        for e in &mut self.ents {
            if let Kind::Dim(d) = &mut e.kind {
                d.style = DimStyle { arrow: d.style.arrow, arrow_fill: d.style.arrow_fill, ..style.clone() };
            }
        }
    }

    /// Texte und Schraffurabstände mit dem Faktor vergrößern (nach einem Maßstabswechsel).
    pub fn scale_annotations(&mut self, factor: f64) {
        let frames: Vec<bool> = self.layers.iter().map(|l| l.frame).collect();
        for e in self.ents.iter_mut().filter(|e| !frames.get(e.layer).copied().unwrap_or(false)) {
            match &mut e.kind {
                Kind::Text { h, .. } => *h *= factor,
                Kind::Hatch { dist, .. } => *dist *= factor,
                _ => {}
            }
        }
    }
}

impl App {
    pub fn set_scale(&mut self, n: f64) {
        let old = self.doc.style.scale;
        if n == old {
            return;
        }
        self.push_undo();
        // die Zeichnung behält ihre Lage auf dem Blatt
        let mut origin = self.doc.origin;
        if let Some((a, b)) = self.doc.content().extents() {
            let mid = a.mid(b);
            origin = mid - (mid - origin) * (n / old);
        }
        self.doc.move_sheet(origin, n / old);
        self.doc.style.scale = n;
        self.doc.apply_dim_sizes();
        if self.doc.ents.iter().any(|e| !self.doc.is_frame(e) && matches!(e.kind, Kind::Text { .. } | Kind::Hatch { .. })) {
            self.pending_scale = Some(n / old);
        }
        self.fit_pending = true;
        self.msg = format!("Maßstab {}", label(n));
        if self.doc.has_own_frame() {
            self.offer_frame();
        }
    }

    /// Blatt mittig um die Zeichnung legen
    pub fn center_sheet(&mut self) {
        crate::frame::center(&mut self.doc, &self.prefs);
        self.fit_pending = true;
    }

    /// Auswahl in der Statuszeile
    pub fn scale_bar(&mut self, ui: &mut egui::Ui) {
        let mut n = self.doc.style.scale;
        ui.label("Maßstab");
        egui::ComboBox::from_id_salt("scale").width(60.0).selected_text(label(n)).show_ui(ui, |ui| {
            for s in SCALES {
                ui.selectable_value(&mut n, s, label(s));
            }
        });
        self.set_scale(n);
        let mut sheet = self.doc.sheet;
        egui::ComboBox::from_id_salt("paper").width(40.0).selected_text(sheet.format.label()).show_ui(ui, |ui| {
            for f in Format::ALL {
                ui.selectable_value(&mut sheet.format, f, f.label());
            }
        });
        if sheet.format == Format::Custom {
            ui.add(egui::DragValue::new(&mut sheet.custom.0).range(50.0..=5000.0).suffix(" mm"));
            ui.label("x");
            ui.add(egui::DragValue::new(&mut sheet.custom.1).range(50.0..=5000.0).suffix(" mm"));
        }
        egui::ComboBox::from_id_salt("orient").width(50.0).selected_text(if sheet.landscape { "quer" } else { "hoch" }).show_ui(ui, |ui| {
            ui.selectable_value(&mut sheet.landscape, true, "quer");
            ui.selectable_value(&mut sheet.landscape, false, "hoch");
        });
        if sheet != self.doc.sheet {
            self.push_undo();
            self.doc.sheet = sheet;
            self.center_sheet();
            if self.doc.has_own_frame() {
                self.offer_frame();
            }
        }
        let mut block = self.doc.block.unwrap_or(self.prefs.block_on);
        if ui.add_enabled(self.prefs.frame_on, egui::Checkbox::new(&mut block, "Beschriftungsfeld")).changed() {
            self.push_undo();
            self.doc.block = Some(block);
            if self.doc.has_own_frame() {
                self.offer_frame();
            }
        }
        ui.checkbox(&mut self.show_sheet, "Blatt");
        ui.toggle_value(&mut self.move_sheet, "Blatt verschieben").on_hover_text("Ziehen, oder die linke untere Blattecke auf einen Punkt klicken; Rechtsklick beendet");
        if self.move_sheet {
            let mut origin = self.doc.origin;
            ui.label("Ecke X");
            let x = ui.add(egui::DragValue::new(&mut origin.x).max_decimals(3));
            ui.label("Y");
            let y = ui.add(egui::DragValue::new(&mut origin.y).max_decimals(3));
            if x.gained_focus() || x.drag_started() || y.gained_focus() || y.drag_started() {
                self.push_undo();
            }
            if origin != self.doc.origin {
                self.doc.move_sheet(origin, 1.0);
            }
        }
        if ui.button("Blatt zentrieren").clicked() {
            self.push_undo();
            self.center_sheet();
        }
        let red = egui::Color32::from_rgb(220, 110, 100);
        if !crate::frame::inside_frame(&self.doc, &self.prefs) {
            ui.colored_label(red, "außerhalb des Rahmens");
        } else if crate::frame::hits_block(&self.doc, &self.prefs) {
            ui.colored_label(red, "ragt ins Beschriftungsfeld");
        }
    }

    pub fn scale_question(&mut self, ctx: &egui::Context) {
        let Some(factor) = self.pending_scale else { return };
        egui::Modal::new(egui::Id::unique("rescale")).show(ctx, |ui| {
            ui.label("Vorhandene Texte und Schraffuren an den neuen Maßstab anpassen?");
            ui.label("Ja: Sie bleiben auf dem Papier gleich groß.");
            ui.horizontal(|ui| {
                if ui.button("Ja, anpassen").clicked() {
                    self.doc.scale_annotations(factor);
                    self.pending_scale = None;
                }
                if ui.button("Nein, unverändert lassen").clicked() {
                    self.pending_scale = None;
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_follow_the_scale() {
        let mut d = Drawing::default();
        d.style.scale = 20.0;
        let style = DimStyle::default();
        let kind = DimKind::Linear { p1: v(0.0, 0.0), p2: v(2000.0, 0.0), q: v(1000.0, -200.0), angle: 0.0 };
        d.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Dim(Dim { text_at: None, kind, text: None, style }) });
        d.apply_dim_sizes();
        let Kind::Dim(dim) = &d.ents[0].kind else { panic!() };
        assert_eq!(dim.geometry().texts[0].h, 70.0);
        assert_eq!(dim.value(), 2000.0, "der Messwert bleibt");
        let set = crate::settings::Settings::default();
        crate::frame::center(&mut d, &set);
        assert!(crate::frame::inside_frame(&d, &set));
        d.style.scale = 5.0;
        crate::frame::center(&mut d, &set);
        assert!(!crate::frame::inside_frame(&d, &set));
    }

    #[test]
    fn estimates_the_scale_of_imported_drawings() {
        let mut d = Drawing::default();
        d.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Text { p: v(0.0, 0.0), h: 36.0, rot: 0.0, s: "x".into() } });
        assert_eq!(estimate(&d), 10.0);
    }
}
