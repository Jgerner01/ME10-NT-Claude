//! Zweck:    Fenster „Eigenschaften“: Layer, Farbe, Text und Maße der gewählten Elemente ändern
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{App, BASIC_COLORS};
use crate::model::*;
use eframe::egui::{self, DragValue, Ui};

/// Gemeinsame Werte der Auswahl. `None`: kommt nicht vor oder ist verschieden; dann bleibt es unverändert.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Values {
    pub layer: Option<usize>,
    pub color: Option<Option<u8>>,
    pub text: Option<String>,
    /// Schrifthöhe in mm auf dem Papier
    pub height: Option<f64>,
    pub angle: Option<f64>,
    pub dim_text: Option<String>,
    pub arrow: Option<ArrowMode>,
    pub radius: Option<f64>,
    pub hatch_angle: Option<f64>,
    pub hatch_dist: Option<f64>,
}

/// Welche Felder angezeigt werden
#[derive(Clone, Copy, Default)]
struct Has {
    text: bool,
    dim: bool,
    round: bool,
    hatch: bool,
}

pub struct Props {
    old: Values,
    new: Values,
    has: Has,
    count: usize,
}

fn common<T: PartialEq>(mut it: impl Iterator<Item = T>) -> Option<T> {
    let first = it.next()?;
    it.all(|x| x == first).then_some(first)
}

fn round(x: f64) -> f64 {
    (x * 1e6).round() / 1e6
}

pub fn read(doc: &Drawing, sel: &[usize]) -> Values {
    let n = doc.style.scale;
    let ents = || sel.iter().filter_map(|i| doc.ents.get(*i));
    let texts = || ents().filter_map(|e| if let Kind::Text { h, rot, s, .. } = &e.kind { Some((*h, *rot, s.clone())) } else { None });
    let dims = || ents().filter_map(|e| if let Kind::Dim(d) = &e.kind { Some(d) } else { None });
    let hatches = || ents().filter_map(|e| if let Kind::Hatch { angle, dist, .. } = &e.kind { Some((*angle, *dist)) } else { None });
    Values {
        layer: common(ents().map(|e| e.layer)),
        color: common(ents().map(|e| e.color)),
        text: common(texts().map(|t| t.2)),
        height: common(texts().map(|t| round(t.0 / n))),
        angle: common(texts().map(|t| round(t.1.to_degrees()))),
        dim_text: common(dims().map(|d| d.text.clone().unwrap_or_default())),
        arrow: common(dims().map(|d| d.style.arrow)),
        radius: common(ents().filter_map(|e| if let Kind::Circle { r, .. } | Kind::Arc { r, .. } = &e.kind { Some(*r) } else { None })),
        hatch_angle: common(hatches().map(|h| round(h.0.to_degrees()))),
        hatch_dist: common(hatches().map(|h| round(h.1 / n))),
    }
}

/// Nur die geänderten Werte in die Elemente schreiben
pub fn write(doc: &mut Drawing, sel: &[usize], old: &Values, new: &Values) {
    fn changed<T: PartialEq + Clone>(old: &Option<T>, new: &Option<T>) -> Option<T> {
        if old == new { None } else { new.clone() }
    }
    let n = doc.style.scale;
    let layers = doc.layers.len();
    for &i in sel {
        let Some(e) = doc.ents.get_mut(i) else { continue };
        if let Some(x) = changed(&old.layer, &new.layer).filter(|l| *l < layers) {
            e.layer = x;
        }
        if let Some(x) = changed(&old.color, &new.color) {
            e.color = x;
        }
        match &mut e.kind {
            Kind::Text { h, rot, s, .. } => {
                if let Some(x) = changed(&old.text, &new.text).filter(|x| !x.trim().is_empty()) {
                    *s = x;
                }
                if let Some(x) = changed(&old.height, &new.height).filter(|x| *x > 0.0) {
                    *h = x * n;
                }
                if let Some(x) = changed(&old.angle, &new.angle) {
                    *rot = x.to_radians();
                }
            }
            Kind::Dim(d) => {
                if let Some(x) = changed(&old.dim_text, &new.dim_text) {
                    d.text = (!x.trim().is_empty() && x.trim() != "<>").then_some(x);
                }
                if let Some(x) = changed(&old.arrow, &new.arrow) {
                    d.style.arrow = x;
                }
            }
            Kind::Circle { r, .. } | Kind::Arc { r, .. } => {
                if let Some(x) = changed(&old.radius, &new.radius).filter(|x| *x > 0.0) {
                    *r = x;
                }
            }
            Kind::Hatch { angle, dist, .. } => {
                if let Some(x) = changed(&old.hatch_angle, &new.hatch_angle) {
                    *angle = x.to_radians();
                }
                if let Some(x) = changed(&old.hatch_dist, &new.hatch_dist).filter(|x| *x > 0.0) {
                    *dist = x * n;
                }
            }
            _ => {}
        }
    }
}

/// Zahlenfeld; bei verschiedenen Werten erst nach Knopfdruck bearbeitbar
fn number(ui: &mut Ui, label: &str, value: &mut Option<f64>, start: f64, min: f64) {
    ui.label(label);
    match value {
        Some(x) => {
            ui.add(DragValue::new(x).speed(0.1).range(min..=100_000.0));
        }
        None => {
            if ui.button("verschieden – vereinheitlichen").clicked() {
                *value = Some(start);
            }
        }
    }
    ui.end_row();
}

fn line(ui: &mut Ui, label: &str, value: &mut Option<String>, hint: &str) {
    ui.label(label);
    match value {
        Some(s) => {
            ui.add(egui::TextEdit::multiline(s).desired_rows(1).desired_width(240.0).hint_text(hint));
        }
        None => {
            if ui.button("verschieden – vereinheitlichen").clicked() {
                *value = Some(String::new());
            }
        }
    }
    ui.end_row();
}

impl App {
    pub fn open_props(&mut self) {
        if self.sel.is_empty() {
            self.msg = "Zuerst Elemente wählen (AUSWAHL), dann EIGENSCH".into();
            return;
        }
        let old = read(&self.doc, &self.sel);
        let mut has = Has::default();
        for e in self.sel.iter().filter_map(|i| self.doc.ents.get(*i)) {
            match e.kind {
                Kind::Text { .. } => has.text = true,
                Kind::Dim(_) => has.dim = true,
                Kind::Circle { .. } | Kind::Arc { .. } => has.round = true,
                Kind::Hatch { .. } => has.hatch = true,
                _ => {}
            }
        }
        self.props = Some(Props { new: old.clone(), old, has, count: self.sel.len() });
    }

    pub fn props_window(&mut self, ctx: &egui::Context) {
        let Some(mut p) = self.props.take() else { return };
        let (mut ok, mut cancel) = (false, false);
        egui::Modal::new(egui::Id::unique("props")).show(ctx, |ui| {
            ui.strong(format!("Eigenschaften von {} Element(en)", p.count));
            ui.add_space(4.0);
            egui::Grid::new("props_grid").num_columns(2).show(ui, |ui| {
                let new = &mut p.new;
                ui.label("Layer");
                let name = new.layer.and_then(|l| self.doc.layers.get(l)).map_or("verschieden", |l| l.name.as_str());
                egui::ComboBox::from_id_salt("props_layer").selected_text(name).show_ui(ui, |ui| {
                    for (i, l) in self.doc.layers.iter().enumerate() {
                        ui.selectable_value(&mut new.layer, Some(i), &l.name);
                    }
                });
                ui.end_row();
                ui.label("Farbe");
                let name = match new.color {
                    None => "verschieden".to_string(),
                    Some(None) => "wie Layer".into(),
                    Some(Some(c)) => BASIC_COLORS.iter().find(|b| b.0 == c).map_or(format!("Farbe {c}"), |b| b.1.into()),
                };
                egui::ComboBox::from_id_salt("props_color").selected_text(name).show_ui(ui, |ui| {
                    ui.selectable_value(&mut new.color, Some(None), "wie Layer");
                    for (c, name) in BASIC_COLORS {
                        ui.selectable_value(&mut new.color, Some(Some(c)), name);
                    }
                });
                ui.end_row();
                if p.has.text {
                    line(ui, "Text", &mut new.text, "");
                    number(ui, "Schrifthöhe (mm auf dem Papier)", &mut new.height, self.text_h, 0.1);
                    number(ui, "Textwinkel (°)", &mut new.angle, 0.0, -360.0);
                }
                if p.has.dim {
                    line(ui, "Maßtext (<> = Messwert)", &mut new.dim_text, "leer = Messwert");
                    ui.label("Maßpfeile");
                    let modes = [(ArrowMode::Auto, "automatisch"), (ArrowMode::Inside, "innen"), (ArrowMode::Outside, "außen")];
                    let name = new.arrow.and_then(|a| modes.iter().find(|m| m.0 == a)).map_or("verschieden", |m| m.1);
                    egui::ComboBox::from_id_salt("props_arrow").selected_text(name).show_ui(ui, |ui| {
                        for (mode, name) in modes {
                            ui.selectable_value(&mut new.arrow, Some(mode), name);
                        }
                    });
                    ui.end_row();
                }
                if p.has.round {
                    number(ui, "Radius (mm)", &mut new.radius, 10.0, 0.001);
                }
                if p.has.hatch {
                    number(ui, "Schraffurwinkel (°)", &mut new.hatch_angle, self.hatch_angle, -360.0);
                    number(ui, "Schraffurabstand (mm auf dem Papier)", &mut new.hatch_dist, self.hatch_dist, 0.1);
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ok = ui.button("Übernehmen").clicked();
                cancel = ui.button("Abbrechen").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
            });
        });
        if ok {
            if p.old != p.new {
                self.push_undo();
                write(&mut self.doc, &self.sel, &p.old, &p.new);
            }
            self.msg = self.prompt();
        } else if !cancel {
            self.props = Some(p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::v;

    #[test]
    fn only_changed_values_are_written() {
        let mut d = App::new(None, None).doc;
        d.style.scale = 10.0;
        let text = |s: &str, h: f64| Ent { layer: 0, color: Some(1), width: None, kind: Kind::Text { p: v(0.0, 0.0), h, rot: 0.0, s: s.into() } };
        d.ents = vec![text("Boden", 35.0), text("Seite", 50.0), Ent { layer: 0, color: None, width: None, kind: Kind::Circle { c: v(0.0, 0.0), r: 4.0 } }];
        let sel = [0, 1, 2];
        let old = read(&d, &sel);
        assert_eq!((old.text.clone(), old.height, old.color, old.radius, old.angle), (None, None, None, Some(4.0), Some(0.0)));
        let new = Values { height: Some(7.0), color: Some(Some(3)), radius: Some(2.5), ..old.clone() };
        write(&mut d, &sel, &old, &new);
        assert!(d.ents.iter().all(|e| e.color == Some(3)));
        // Texte bleiben verschieden, die Höhe gilt auf dem Papier
        assert!(matches!(&d.ents[1].kind, Kind::Text { h, s, .. } if *h == 70.0 && s == "Seite"));
        assert!(matches!(d.ents[2].kind, Kind::Circle { r, .. } if r == 2.5));
    }
}
