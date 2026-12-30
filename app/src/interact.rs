//! Zweck:    Bedienung mit der Maus auf der Zeichenfläche: Texte und Maßtexte mit der Maus verschieben, Texte in den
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
    /// Ankerpunkt des Textes beim Aufnehmen
    from: V,
    /// Lage des Ankers gegenüber der Maus, damit der Text beim Aufnehmen nicht springt
    grab: V,
}

fn anchor(kind: &Kind) -> Option<V> {
    match kind {
        Kind::Text { p, .. } => Some(*p),
        Kind::Dim(d) => d.geometry().texts.first().map(|t| t.p),
        _ => None,
    }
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
    /// Text oder Maßtext unter der Maus
    pub fn pick_text(&self, raw: V) -> Option<usize> {
        let tol = 8.0 / self.view.s;
        self.doc
            .ents
            .iter()
            .enumerate()
            .filter(|(_, e)| self.doc.layers.get(e.layer).is_some_and(|l| l.visible))
            .filter_map(|(i, e)| match &e.kind {
                Kind::Text { .. } => Some((i, e.dist_to(raw))),
                Kind::Dim(d) => d.geometry().texts.iter().map(|t| text_dist(raw, t.p, t.h, t.rot, &t.s, t.align)).min_by(f64::total_cmp).map(|d| (i, d)),
                _ => None,
            })
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Text unter der Maus aufnehmen
    pub fn grab_text(&mut self, raw: V) -> bool {
        let Some(index) = self.pick_text(raw) else { return false };
        let kind = self.doc.ents[index].kind.clone();
        let Some(from) = anchor(&kind) else { return false };
        self.held = Some(Held { index, kind, from, grab: from - raw });
        true
    }

    /// Der aufgenommene Text, wie er bei der Mausposition `mouse` läge
    pub fn held_at(&self, mouse: V) -> Option<Kind> {
        let held = self.held.as_ref()?;
        let mut at = mouse + held.grab;
        if self.snap_grid {
            let g = self.grid_step;
            at = v((at.x / g).round() * g, (at.y / g).round() * g);
        }
        if self.ortho {
            let d = at - held.from;
            at = if d.x.abs() >= d.y.abs() { v(at.x, held.from.y) } else { v(held.from.x, at.y) };
        }
        let mut kind = held.kind.clone();
        match &mut kind {
            Kind::Text { p, .. } => *p = at,
            // nahe der automatischen Lage rastet der Maßtext wieder dort ein
            Kind::Dim(d) => d.text_at = (!d.default_text_at().is_some_and(|def| def.dist(at) <= 8.0 / self.view.s)).then_some(at),
            _ => {}
        }
        Some(kind)
    }

    /// Aufgenommenen Text bei der Mausposition `mouse` absetzen
    pub fn drop_held(&mut self, mouse: V) {
        let Some(kind) = self.held_at(mouse) else { return };
        let Some(held) = self.held.take() else { return };
        let changed = self.doc.ents.get(held.index).is_some_and(|e| std::mem::discriminant(&e.kind) == std::mem::discriminant(&kind) && format!("{:?}", e.kind) != format!("{kind:?}"));
        if changed {
            self.push_undo();
            self.doc.ents[held.index].kind = kind;
        }
    }

    /// Klick mit dem Text-Werkzeug: absetzen oder aufnehmen. `false`: neuer Text an dieser Stelle.
    pub fn text_click(&mut self) -> bool {
        if self.held.is_some() {
            self.drop_held(self.raw_cursor);
            return true;
        }
        self.pending_text.is_none() && self.grab_text(self.raw_cursor)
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
        egui::Window::new(title).id(egui::Id::unique("field")).collapsible(false).resizable(false).pivot(egui::Align2::LEFT_BOTTOM).fixed_pos(at - egui::vec2(0.0, 20.0)).show(ctx, |ui| {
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
        a.view.s = 1.0;
        a.raw_cursor = v(20.0, 20.0);
        assert!(a.text_click() && a.held.is_some());
        a.raw_cursor = v(500.0, 300.0);
        assert!(a.text_click() && a.held.is_none());
        // der Text bleibt so an der Maus, wie er angefasst wurde
        assert!(matches!(a.doc.ents[0].kind, Kind::Text { p, .. } if p == v(490.0, 290.0)));
        a.do_undo();
        assert!(matches!(a.doc.ents[0].kind, Kind::Text { p, .. } if p == v(10.0, 10.0)));
    }

    #[test]
    fn a_dimension_text_can_be_dragged_saved_and_snaps_back() {
        let mut a = App::new(None, None);
        a.view.s = 1.0;
        let kind = DimKind::Linear { p1: v(0.0, 0.0), p2: v(200.0, 0.0), q: v(100.0, -40.0), angle: 0.0 };
        let dim = Dim { text_at: None, kind, text: None, style: DimStyle::default() };
        let auto = dim.default_text_at().unwrap();
        a.doc.ents = vec![Ent { width: None, layer: 0, color: None, kind: Kind::Dim(dim) }];
        assert!(a.grab_text(auto));
        a.drop_held(auto + v(150.0, 0.0));
        let read = |d: &Drawing| match &d.ents[0].kind {
            Kind::Dim(d) => (d.text_at, d.geometry().lines.len()),
            _ => panic!("kein Maß"),
        };
        // verschoben, mit verlängerter Maßlinie
        assert_eq!(read(&a.doc), (Some(auto + v(150.0, 0.0)), 4));
        let back = crate::dxf::read_dxf(&crate::dxf::write_dxf(&a.doc)).unwrap();
        assert!(read(&back).0.unwrap().dist(auto + v(150.0, 0.0)) < 1e-6);
        assert!(a.grab_text(auto + v(150.0, 0.0)));
        a.drop_held(auto + v(2.0, 1.0));
        assert_eq!(read(&a.doc), (None, 3));
    }
}
