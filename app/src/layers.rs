//! Zweck:    Farbwahlfeld für Layer: Klick auf das Farbfeld färbt den Layer samt Inhalt um
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{aci, App, BASIC_COLORS};
use crate::settings;
use eframe::egui::{self, vec2, Color32, Response, Sense, Stroke, Ui};

pub fn color_name(c: u8) -> String {
    BASIC_COLORS.iter().find(|b| b.0 == c).map_or(format!("Farbe {c}"), |b| b.1.to_string())
}

fn swatch(ui: &mut Ui, c: u8, size: f32, current: bool) -> Response {
    let (r, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    ui.painter().rect_filled(r, 0.0, aci(c));
    let edge = if current { Stroke::new(2.0, Color32::from_rgb(255, 160, 40)) } else { Stroke::new(1.0, Color32::from_gray(if resp.hovered() { 255 } else { 70 })) };
    ui.painter().rect_stroke(r, 0.0, edge, egui::StrokeKind::Inside);
    resp
}

/// Farbfeld mit aufklappender Farbtafel; liefert die neu gewählte Farbe
pub fn color_button(ui: &mut Ui, current: u8, size: f32) -> Option<u8> {
    let mut chosen = None;
    let button = swatch(ui, current, size, false).on_hover_text(format!("{} – Klick: Farbe des Layers und seines Inhalts wählen", color_name(current)));
    egui::Popup::menu(&button).show(|ui| {
        let mut row = |ui: &mut Ui, colors: &mut dyn Iterator<Item = u8>, size: f32| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
                for c in colors {
                    if swatch(ui, c, size, c == current).on_hover_text(color_name(c)).clicked() {
                        chosen = Some(c);
                    }
                }
            });
        };
        ui.spacing_mut().item_spacing = vec2(1.0, 1.0);
        ui.strong("Farbe des Layers");
        row(ui, &mut BASIC_COLORS.iter().map(|b| b.0).chain([9]), 26.0);
        ui.add_space(4.0);
        // Farbtafel nach Farbton (Spalten) und Helligkeit (Zeilen)
        for shade in [1, 0, 3, 2, 4, 6, 8] {
            row(ui, &mut (0..24).map(|hue| 10 + hue * 10 + shade), 15.0);
        }
        ui.add_space(4.0);
        row(ui, &mut (250..=255), 15.0);
    });
    chosen
}

impl App {
    /// Layer umfärben; Elemente mit eigener Farbe übernehmen wieder die des Layers.
    pub fn set_layer_color(&mut self, i: usize, color: u8) {
        self.push_undo();
        self.doc.layers[i].color = color;
        let mut count = 0;
        for e in self.doc.ents.iter_mut().filter(|e| e.layer == i) {
            e.color = None;
            count += 1;
        }
        self.keep_help_style(i);
        self.msg = format!("Layer „{}“ mit {count} Element(en): {}", self.doc.layers[i].name, color_name(color));
    }

    /// Farbe und Strichart des Hilfslinien-Layers gelten auch als Vorgabe für neue Zeichnungen.
    pub fn keep_help_style(&mut self, i: usize) {
        let layer = &self.doc.layers[i];
        if !layer.help {
            return;
        }
        let (color, ltype) = (layer.color, layer.ltype.dxf_name().to_string());
        (self.prefs.help_color, self.prefs.help_ltype) = (color, ltype.clone());
        if let Some(file) = &self.prefs_file {
            let _ = settings::update(file, |s| (s.help_color, s.help_ltype) = (color, ltype));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::v;
    use crate::model::*;

    #[test]
    fn a_layer_is_recoloured_with_its_content() {
        let mut a = App::new(None, None);
        let i = a.doc.layer_index("Korpus");
        let ent = |layer, color| Ent { layer, color, width: None, kind: Kind::Line { a: v(0.0, 0.0), b: v(1.0, 0.0) } };
        a.doc.ents = vec![ent(i, Some(1)), ent(i, None), ent(0, Some(1))];
        a.set_layer_color(i, 30);
        assert_eq!((a.doc.layers[i].color, a.doc.ents[0].color, a.doc.ents[2].color), (30, None, Some(1)));
        a.do_undo();
        assert_eq!(a.doc.ents[0].color, Some(1));
    }
}
