//! Zweck:    Zeichnungsmaßstab 1:N und Blattformat. Texte und Bemaßungen werden in Millimetern
//!           auf dem Papier angegeben; in der Zeichnung (mm, 1:1) sind sie N-mal so groß.
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::geom::*;
use crate::model::*;
use eframe::egui;

pub const SCALES: [f64; 9] = [1.0, 2.0, 5.0, 10.0, 15.0, 20.0, 25.0, 50.0, 100.0];
/// freier Rand auf dem Blatt in mm
pub const MARGIN: f64 = 5.0;

pub fn label(n: f64) -> String {
    format!("1:{n}")
}

/// Blattgröße in mm (Breite, Höhe)
pub fn sheet_mm(s: Sheet) -> (f64, f64) {
    let (long, short) = if s.a3 { (420.0, 297.0) } else { (297.0, 210.0) };
    if s.landscape { (long, short) } else { (short, long) }
}

/// Blattrahmen in Zeichnungskoordinaten: mittig um die Zeichnung, bei leerer Zeichnung ab dem Nullpunkt.
pub fn sheet_rect(doc: &Drawing) -> (V, V) {
    let (w, h) = sheet_mm(doc.sheet);
    let size = v(w, h) * doc.style.scale;
    let centre = doc.extents().map_or(size * 0.5, |(a, b)| a.mid(b));
    (centre - size * 0.5, centre + size * 0.5)
}

/// Passt die Zeichnung innerhalb des Randes auf das Blatt?
pub fn fits(doc: &Drawing) -> bool {
    let (w, h) = sheet_mm(doc.sheet);
    let n = doc.style.scale;
    doc.extents().is_none_or(|(a, b)| b.x - a.x <= (w - 2.0 * MARGIN) * n && b.y - a.y <= (h - 2.0 * MARGIN) * n)
}

/// MI-Dateien enthalten keinen Maßstab: aus der üblichen Texthöhe schätzen, ohne Texte nach der Blattgröße.
pub fn estimate(doc: &Drawing) -> f64 {
    let mut heights: Vec<f64> = doc.ents.iter().filter_map(|e| match &e.kind { Kind::Text { h, .. } => Some(*h), _ => None }).collect();
    if heights.is_empty() {
        let mut d = doc.clone();
        return SCALES.into_iter().find(|n| { d.style.scale = *n; fits(&d) }).unwrap_or(SCALES[SCALES.len() - 1]);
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
        for e in &mut self.ents {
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
        self.doc.style.scale = n;
        self.doc.apply_dim_sizes();
        if self.doc.ents.iter().any(|e| matches!(e.kind, Kind::Text { .. } | Kind::Hatch { .. })) {
            self.pending_scale = Some(n / old);
        }
        self.fit_pending = true;
        self.msg = format!("Maßstab {}", label(n));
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
        egui::ComboBox::from_id_salt("paper").width(40.0).selected_text(if sheet.a3 { "A3" } else { "A4" }).show_ui(ui, |ui| {
            ui.selectable_value(&mut sheet.a3, false, "A4");
            ui.selectable_value(&mut sheet.a3, true, "A3");
        });
        egui::ComboBox::from_id_salt("orient").width(50.0).selected_text(if sheet.landscape { "quer" } else { "hoch" }).show_ui(ui, |ui| {
            ui.selectable_value(&mut sheet.landscape, true, "quer");
            ui.selectable_value(&mut sheet.landscape, false, "hoch");
        });
        if sheet != self.doc.sheet {
            self.push_undo();
            self.doc.sheet = sheet;
            self.fit_pending = true;
        }
        ui.checkbox(&mut self.show_sheet, "Blatt");
        if !fits(&self.doc) {
            ui.colored_label(egui::Color32::from_rgb(220, 110, 100), "passt nicht aufs Blatt");
        }
    }

    pub fn scale_question(&mut self, ctx: &egui::Context) {
        let Some(factor) = self.pending_scale else { return };
        egui::Modal::new(egui::Id::new("rescale")).show(ctx, |ui| {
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
        d.ents.push(Ent { layer: 0, color: None, kind: Kind::Dim(Dim { kind, text: None, style }) });
        d.apply_dim_sizes();
        let Kind::Dim(dim) = &d.ents[0].kind else { panic!() };
        assert_eq!(dim.geometry().texts[0].h, 70.0);
        assert_eq!(dim.value(), 2000.0, "der Messwert bleibt");
        assert!(!fits(&{ let mut x = d.clone(); x.style.scale = 5.0; x }));
        assert!(fits(&d));
    }

    #[test]
    fn estimates_the_scale_of_imported_drawings() {
        let mut d = Drawing::default();
        d.ents.push(Ent { layer: 0, color: None, kind: Kind::Text { p: v(0.0, 0.0), h: 36.0, rot: 0.0, s: "x".into() } });
        assert_eq!(estimate(&d), 10.0);
    }
}
