//! Zweck:    Rahmen und Beschriftungsfeld als bearbeitbare Elemente auf einen eigenen Layer übernehmen
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::App;
use crate::font::Font;
use crate::frame::{self, Prim};
use crate::geom::*;
use crate::model::*;
use crate::settings::Settings;
use crate::{dxf, versions};
use eframe::egui;

impl Drawing {
    /// Gehört das Element zu einem übernommenen Rahmen?
    pub fn is_frame(&self, e: &Ent) -> bool {
        self.layers.get(e.layer).is_some_and(|l| l.frame)
    }

    pub fn has_own_frame(&self) -> bool {
        self.ents.iter().any(|e| self.is_frame(e))
    }

    /// Die eigentliche Zeichnung ohne übernommene Rahmen
    pub fn content(&self) -> Drawing {
        let ents = self.ents.iter().filter(|e| !self.is_frame(e)).cloned().collect();
        Drawing { ents, layers: self.layers.clone(), style: self.style.clone(), info: self.info.clone(), ..*self }
    }

    /// Setzt die Blattecke neu; übernommene Rahmen wandern mit (`factor` bei Maßstabswechsel).
    pub fn move_sheet(&mut self, origin: V, factor: f64) {
        let old = self.origin;
        self.origin = origin;
        if !old.x.is_finite() || (old == origin && factor == 1.0) {
            return;
        }
        let map = |p: &mut V| *p = origin + (*p - old) * factor;
        let frames: Vec<bool> = self.layers.iter().map(|l| l.frame).collect();
        for e in self.ents.iter_mut().filter(|e| frames.get(e.layer).copied().unwrap_or(false)) {
            match &mut e.kind {
                Kind::Line { a, b } => {
                    map(a);
                    map(b);
                }
                Kind::Circle { c, r } | Kind::Arc { c, r, .. } => {
                    map(c);
                    *r *= factor;
                }
                Kind::Poly { pts, .. } => pts.iter_mut().for_each(&map),
                Kind::Hatch { pts, dist, .. } => {
                    pts.iter_mut().for_each(&map);
                    *dist *= factor;
                }
                Kind::Text { p, h, .. } => {
                    map(p);
                    *h *= factor;
                }
                Kind::Dim(_) => {}
            }
        }
    }

    /// Anzahl der Elemente auf dem Layer dieses Namens
    pub fn count_on(&self, name: &str) -> usize {
        self.ents.iter().filter(|e| self.layers.get(e.layer).is_some_and(|l| l.name.eq_ignore_ascii_case(name))).count()
    }

    /// Erster freie Name der Reihe `name_2`, `name_3`, …
    pub fn free_layer_name(&self, name: &str) -> String {
        (2..).map(|i| format!("{name}_{i}")).find(|n| !self.layers.iter().any(|l| l.name.eq_ignore_ascii_case(n))).unwrap_or_default()
    }

    /// Legt Rahmen und Beschriftungsfeld auf den Layer `name`; dessen bisheriger Inhalt wird ersetzt.
    /// Andere übernommene Rahmen werden ausgeblendet, damit sie sich nicht überdecken.
    pub fn adopt_frame(&mut self, name: &str, set: &Settings, font: &Font, file: Option<&std::path::Path>) {
        let prims = frame::layout(self, set, font, file);
        let layer = self.layer_index(name);
        self.ents.retain(|e| e.layer != layer);
        for (i, l) in self.layers.iter_mut().enumerate() {
            if i == layer {
                (l.frame, l.visible) = (true, true);
            } else if l.frame {
                l.visible = false;
            }
        }
        let (origin, n) = (self.origin, self.style.scale);
        let at = |p: V| origin + p * n;
        for prim in prims {
            let (kind, width) = match prim {
                Prim::Line { a, b, width } => (Kind::Line { a: at(a), b: at(b) }, Some(width)),
                Prim::Text { p, h, s, align } => {
                    // Texte der Zeichnung beginnen immer links
                    let shift = match align {
                        Align::Left => 0.0,
                        Align::Center => 0.5,
                        Align::Right => 1.0,
                    };
                    let p = p - v(font.text_width(&s, h) * shift, 0.0);
                    (Kind::Text { p: at(p), h: h * n, rot: 0.0, s }, None)
                }
            };
            self.ents.push(Ent { layer, color: None, kind, width });
        }
    }
}

impl App {
    /// Die Übernahme anbieten (abschaltbar in den Einstellungen).
    pub fn offer_frame(&mut self) {
        if self.prefs.offer_adopt && self.prefs.frame_on {
            self.adopt_offer = true;
        }
    }

    fn frame_layer_name(&self) -> String {
        let name = dxf::aci_name_ok(self.prefs.frame_layer.trim());
        if name.is_empty() || name == "0" { "Rahmen".into() } else { name }
    }

    fn adopt(&mut self, name: &str) {
        self.push_undo();
        if let Some(file) = self.file.clone() {
            // das Feld zeigt den Stand, den das nächste Speichern erzeugt
            let last = versions::list(&self.version_folder(&file), &file).last().map_or(0, |v| v.0);
            self.doc.info.changed = frame::today();
            self.doc.info.version = last + if file.exists() { 2 } else { 1 };
        }
        let cur = self.doc.cur_layer;
        self.doc.adopt_frame(name, &self.prefs, &self.font, self.file.as_deref());
        self.doc.cur_layer = cur;
        self.cancel();
        self.msg = format!("Rahmen und Beschriftungsfeld liegen auf Layer „{name}“ und gehören jetzt zur Zeichnung. Bitte speichern.");
    }

    pub fn adopt_window(&mut self, ctx: &egui::Context) {
        // erst nach den anderen Rückfragen
        if !self.adopt_offer || self.title_edit.is_some() || self.pending_scale.is_some() || self.pending.is_some() {
            return;
        }
        let name = self.frame_layer_name();
        let count = self.doc.count_on(&name);
        let (mut target, mut close) = (None, false);
        egui::Modal::new(egui::Id::unique("adopt")).show(ctx, |ui| {
            ui.set_max_width(460.0);
            ui.strong("Rahmen mit Beschriftungsfeld wurde erzeugt.");
            ui.label(format!("Als bearbeitbare Elemente auf den Layer „{name}“ übernehmen? Er ersetzt dann den automatischen Rahmen."));
            ui.label("Datum, Maßstab, Version und Kundendaten darin ändern sich danach nicht mehr von selbst; eine erneute Übernahme bringt sie auf den neuen Stand.");
            if self.file.is_none() {
                ui.colored_label(egui::Color32::from_rgb(220, 110, 100), "Die Zeichnung ist noch nicht gespeichert: Zeichnungsname und Verzeichnis fehlen noch.");
            }
            if count > 0 {
                ui.add_space(4.0);
                ui.label(format!("Auf dem Layer „{name}“ befinden sich bereits {count} Elemente."));
                ui.label("„Neuer Layer“ behält sie; ein früher übernommener Rahmen wird ausgeblendet.");
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if count == 0 {
                    if ui.button("Übernehmen").clicked() {
                        target = Some(name.clone());
                    }
                    close = ui.button("Nicht übernehmen").clicked();
                } else {
                    if ui.button("Überschreiben").clicked() {
                        target = Some(name.clone());
                    }
                    if ui.button("Neuer Layer").clicked() {
                        target = Some(self.doc.free_layer_name(&name));
                    }
                    close = ui.button("Abbrechen").clicked();
                }
            });
        });
        if let Some(target) = target {
            self.adopt_offer = false;
            self.adopt(&target);
        } else if close || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.adopt_offer = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adopted_frame_is_part_of_the_drawing() {
        let set = Settings::default();
        let font = Font::default();
        let mut d = Drawing::default();
        d.ents.push(Ent { layer: 0, color: None, width: None, kind: Kind::Line { a: v(0.0, 0.0), b: v(50.0, 20.0) } });
        d.adopt_frame("Rahmen", &set, &font, None);
        let n = d.count_on("Rahmen");
        assert!(n > 10 && d.has_own_frame());
        assert!(frame::auto_layout(&d, &set, &font, None).is_empty(), "nicht doppelt");
        assert_eq!(d.content().ents.len(), 1);
        assert!(!frame::hits_block(&d, &set), "der Rahmen selbst zählt nicht");
        // überschreiben verdoppelt nichts
        d.adopt_frame("Rahmen", &set, &font, None);
        assert_eq!(d.count_on("Rahmen"), n);
        let name = d.free_layer_name("Rahmen");
        d.adopt_frame(&name, &set, &font, None);
        assert_eq!((name.as_str(), d.count_on("Rahmen"), d.count_on("Rahmen_2")), ("Rahmen_2", n, n));
        let old = d.layer_index("Rahmen");
        assert!(!d.layers[old].visible);
        // Speichern und Laden behält Layer, Kennzeichen und Strichbreiten
        let back = dxf::read_dxf(&dxf::write_dxf(&d)).unwrap();
        assert_eq!(dxf::write_dxf(&back), dxf::write_dxf(&d));
        assert!(back.has_own_frame() && back.ents.iter().any(|e| e.width == Some(0.7)));
        // der Rahmen wandert mit dem Blatt, die Zeichnung bleibt
        let first = |d: &Drawing| match d.ents[1].kind {
            Kind::Line { a, .. } => a,
            _ => panic!(),
        };
        let before = first(&d);
        d.move_sheet(d.origin + v(10.0, 5.0), 1.0);
        assert!(first(&d).dist(before + v(10.0, 5.0)) < 1e-9);
        assert!(matches!(d.ents[0].kind, Kind::Line { a, .. } if a == v(0.0, 0.0)));
    }
}
