//! Zweck:    Bedienung mit der Maus auf der Zeichenfläche: Text an der Maus verschieben und in den
//!           genormten Höhen skalieren, Eingabe direkt in die Felder des Beschriftungsfeldes
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{App, Tool};
use crate::frame::{self, Field};
use crate::geom::*;
use crate::model::*;
use eframe::egui;

/// Ein an der Maus hängender Text; die Zeichnung ändert sich erst beim Absetzen.
pub struct Held {
    pub index: usize,
    pub kind: Kind,
}

/// Nächste Schrifthöhe der Reihe in Richtung des Mausrads (mm auf dem Papier)
pub fn step_height(sizes: &str, current: f64, up: bool) -> f64 {
    let mut list: Vec<f64> = sizes.split([';', ' ']).filter_map(|s| s.trim().replace(',', ".").parse().ok()).filter(|h| *h > 0.0).collect();
    list.sort_by(f64::total_cmp);
    let tol = current * 0.01;
    let next = if up { list.iter().find(|h| **h > current + tol) } else { list.iter().rev().find(|h| **h < current - tol) };
    next.copied().unwrap_or(current)
}

impl App {
    /// Klick mit dem Text-Werkzeug: absetzen oder aufnehmen. `false`: neuer Text an dieser Stelle.
    pub fn text_click(&mut self, p: V) -> bool {
        if let Some(mut held) = self.held.take() {
            if matches!(self.doc.ents.get(held.index).map(|e| &e.kind), Some(Kind::Text { .. })) {
                if let Kind::Text { p: at, .. } = &mut held.kind {
                    *at = p;
                }
                self.push_undo();
                self.doc.ents[held.index].kind = held.kind;
            }
            return true;
        }
        if self.pending_text.is_some() {
            return false;
        }
        let tol = 8.0 / self.view.s;
        let raw = self.raw_cursor;
        let hit = self.doc.ents.iter().enumerate().filter(|(_, e)| matches!(e.kind, Kind::Text { .. }) && self.doc.layers.get(e.layer).is_some_and(|l| l.visible)).map(|(i, e)| (i, e.dist_to(raw))).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((index, _)) = hit else { return false };
        self.held = Some(Held { index, kind: self.doc.ents[index].kind.clone() });
        true
    }

    /// Mausrad, solange ein Text an der Maus hängt
    pub fn scale_held(&mut self, ui: &egui::Ui) {
        for event in ui.input(|i| i.events.clone()) {
            if let egui::Event::MouseWheel { unit, delta, .. } = event {
                // Touchpads liefern Punkte: erst ab einer Rasterung weiterschalten
                self.wheel += if unit == egui::MouseWheelUnit::Point { delta.y / 50.0 } else { delta.y };
            }
        }
        let n = self.doc.style.scale;
        while self.wheel.abs() >= 1.0 {
            let up = self.wheel > 0.0;
            self.wheel -= self.wheel.signum();
            if let Some(Held { kind: Kind::Text { h, .. }, .. }) = &mut self.held {
                *h = step_height(&self.prefs.text_sizes, *h / n, up) * n;
                self.msg = self.prompt();
            }
        }
    }

    /// Feld des Beschriftungsfeldes unter dem Zeichnungspunkt, als Rechteck in Zeichnungskoordinaten
    pub fn field_at(&self, p: V) -> Option<(Field, V, V)> {
        if !self.show_sheet || self.tool != Tool::None {
            return None;
        }
        let n = self.doc.style.scale;
        frame::fields(&self.doc, &self.prefs)
            .into_iter()
            .map(|(f, a, b)| (f, self.doc.origin + a * n, self.doc.origin + b * n))
            .find(|(_, a, b)| p.x >= a.x && p.x <= b.x && p.y >= a.y && p.y <= b.y)
    }

    pub fn open_field(&mut self, field: Field, at: egui::Pos2) {
        let mut info = self.doc.info.clone();
        if info.ersteller.is_empty() {
            info.ersteller = self.prefs.author.clone();
        }
        self.field_edit = Some((field, info, at, true));
    }

    pub fn field_window(&mut self, ctx: &egui::Context) {
        let Some((field, mut info, at, first)) = self.field_edit.take() else { return };
        let (mut ok, mut cancel) = (false, false);
        let title = match field {
            Field::Customer => "Kunde",
            Field::Title => "Benennung",
            Field::Author => "Ersteller",
        };
        // über dem angeklickten Feld, damit es sichtbar bleibt
        egui::Window::new(title).id(egui::Id::new("field")).collapsible(false).resizable(false).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(at - egui::vec2(0.0, 20.0)).show(ctx, |ui| {
            egui::Grid::new("field_grid").num_columns(2).show(ui, |ui| {
                let mut row = |ui: &mut egui::Ui, label: &str, value: &mut String, focus: bool| {
                    ui.label(label);
                    let r = ui.add(egui::TextEdit::singleline(value).desired_width(260.0));
                    if focus && first {
                        r.request_focus();
                    }
                    ok |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    ui.end_row();
                };
                match field {
                    Field::Customer => {
                        row(ui, "Name", &mut info.kunde, true);
                        row(ui, "Straße", &mut info.strasse, false);
                        row(ui, "Ort", &mut info.ort, false);
                        row(ui, "Auftrag", &mut info.auftrag, false);
                    }
                    Field::Title => row(ui, "Benennung", &mut info.benennung, true),
                    Field::Author => row(ui, "Ersteller", &mut info.ersteller, true),
                }
            });
            ui.horizontal(|ui| {
                ok |= ui.button("Übernehmen").clicked();
                cancel = ui.button("Abbrechen").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if ok {
            self.apply_info(info);
            if self.doc.has_own_frame() {
                self.offer_frame();
            }
        } else if !cancel {
            self.field_edit = Some((field, info, at, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_through_the_standard_heights() {
        let sizes = "1,8; 2.5; 3.5; 5; 7; 10";
        assert_eq!(step_height(sizes, 3.5, true), 5.0);
        assert_eq!(step_height(sizes, 3.5, false), 2.5);
        assert_eq!(step_height(sizes, 4.0, true), 5.0);
        assert_eq!(step_height(sizes, 10.0, true), 10.0);
        assert_eq!(step_height(sizes, 2.5, false), 1.8);
    }

    #[test]
    fn a_text_is_picked_up_and_put_down() {
        let mut a = App::new(None, None);
        a.doc.ents.push(Ent { width: None, layer: 0, color: None, kind: Kind::Text { p: v(10.0, 10.0), h: 35.0, rot: 0.0, s: "Seite".into() } });
        a.tool = Tool::Text;
        a.raw_cursor = v(20.0, 20.0);
        assert!(a.text_click(v(20.0, 20.0)) && a.held.is_some());
        assert!(a.text_click(v(500.0, 300.0)) && a.held.is_none());
        assert!(matches!(a.doc.ents[0].kind, Kind::Text { p, .. } if p == v(500.0, 300.0)));
        a.do_undo();
        assert!(matches!(a.doc.ents[0].kind, Kind::Text { p, .. } if p == v(10.0, 10.0)));
    }
}
