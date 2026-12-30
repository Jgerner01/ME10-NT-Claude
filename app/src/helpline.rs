//! Zweck:    Hilfslinien und Hilfskreise (Konstruktionsgeometrie wie in ME10). Sie liegen auf eigenem
//!           Layer, lassen sich samt Schnittpunkten fangen und werden nie gedruckt.
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{App, MenuId, Tool};
use crate::geom::*;
use crate::model::*;
use eframe::egui;
use std::f64::consts::PI;

/// halbe Länge einer Hilfslinie in mm: praktisch unbegrenzt, gezeichnet wird nur der sichtbare Teil
const HALF: f64 = 100_000.0;

impl Tool {
    pub fn is_help(self) -> bool {
        matches!(self, Tool::HelpH | Tool::HelpV | Tool::HelpCross | Tool::HelpAngle | Tool::Help2P | Tool::HelpPar | Tool::HelpCircle | Tool::HelpZero)
    }
}

/// Hilfslinie durch `p` in Richtung `angle` (Bogenmaß)
pub fn line(p: V, angle: f64) -> Kind {
    let d = V::from_angle(angle) * HALF;
    Kind::Line { a: p - d, b: p + d }
}

/// Abstände aus dem Eingabefeld: „100“, „-35,5“ oder mehrere wie „100; 350; 600“
pub fn distances(s: &str) -> Option<Vec<f64>> {
    let list: Option<Vec<f64>> = s.split([';', ' ']).map(str::trim).filter(|t| !t.is_empty()).map(|t| t.replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite())).collect();
    list.filter(|l| !l.is_empty())
}

/// Hilfslinie im Abstand `dist` zu `zero`; positiv ist oben, bei senkrechten Linien rechts.
pub fn offset_line(zero: V, angle: f64, dist: f64) -> Kind {
    let n = V::from_angle(angle).perp();
    let n = if n.y < -1e-9 || (n.y.abs() <= 1e-9 && n.x < 0.0) { -n } else { n };
    line(zero + n * dist, angle)
}

/// Parallele zu a-b im Abstand `dist` auf der Seite von `side`; ohne Abstand durch diesen Punkt.
pub fn parallel(a: V, b: V, side: V, dist: Option<f64>) -> Option<Kind> {
    if a.dist(b) < 1e-9 {
        return None;
    }
    let n = (b - a).perp().norm();
    let signed = (side - a).dot(n);
    let offset = dist.map_or(signed, |d| d.copysign(signed));
    Some(line(a.mid(b) + n * offset, (b - a).ang()))
}

/// Abschnitt der Strecke innerhalb des Rechtecks (Liang-Barsky)
pub fn clip(a: V, b: V, lo: V, hi: V) -> Option<(V, V)> {
    let d = b - a;
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, q) in [(-d.x, a.x - lo.x), (d.x, hi.x - a.x), (-d.y, a.y - lo.y), (d.y, hi.y - a.y)] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            t0 = t0.max(r);
        } else {
            t1 = t1.min(r);
        }
    }
    (t0 <= t1).then(|| (a + d * t0, a + d * t1))
}

pub(crate) fn segments(k: &Kind) -> Vec<(V, V)> {
    match k {
        Kind::Line { a, b } => vec![(*a, *b)],
        Kind::Poly { pts, closed } => {
            let n = pts.len();
            (0..n).filter(|i| i + 1 < n || *closed).map(|i| (pts[i], pts[(i + 1) % n])).collect()
        }
        _ => vec![],
    }
}

fn circle(k: &Kind) -> Option<(V, f64)> {
    match k {
        Kind::Circle { c, r } | Kind::Arc { c, r, .. } => Some((*c, *r)),
        _ => None,
    }
}

/// Schnittpunkte zweier Elemente, die auf beiden wirklich liegen
pub fn crossings(e: &Ent, f: &Ent) -> Vec<V> {
    let mut out: Vec<V> = segments(&e.kind).into_iter().flat_map(|(a, b)| line_hits(a, b, f)).collect();
    out.extend(segments(&f.kind).into_iter().flat_map(|(a, b)| line_hits(a, b, e)));
    if let (Some((c, r)), Some((d, s))) = (circle(&e.kind), circle(&f.kind)) {
        let dist = c.dist(d);
        if dist > 1e-9 && dist <= r + s && dist >= (r - s).abs() {
            let along = (r * r - s * s + dist * dist) / (2.0 * dist);
            let u = (d - c) * (1.0 / dist);
            let h = (r * r - along * along).max(0.0).sqrt();
            out.push(c + u * along + u.perp() * h);
            out.push(c + u * along - u.perp() * h);
        }
    }
    out.retain(|p| e.dist_to(*p) < 1e-6 && f.dist_to(*p) < 1e-6);
    out
}

impl Drawing {
    pub fn is_help(&self, e: &Ent) -> bool {
        self.layers.get(e.layer).is_some_and(|l| l.help)
    }
}

impl App {
    /// Layer für Hilfslinien; wird mit Farbe und Strichart aus den Einstellungen angelegt.
    fn help_layer(&mut self) -> usize {
        let wanted = crate::dxf::aci_name_ok(self.prefs.help_layer.trim());
        let mut name = if wanted.is_empty() || wanted == "0" { "Hilfslinien".to_string() } else { wanted };
        if let Some(i) = self.doc.layers.iter().position(|l| l.help && l.name.eq_ignore_ascii_case(&name)).or_else(|| self.doc.layers.iter().position(|l| l.help)) {
            self.doc.layers[i].visible = true;
            return i;
        }
        // ein gleichnamiger Layer mit Zeichnungsinhalt darf nicht unsichtbar für den Druck werden
        if self.doc.count_on(&name) > 0 {
            name = self.doc.free_layer_name(&name);
        }
        let i = self.doc.layer_index(&name);
        let layer = &mut self.doc.layers[i];
        (layer.help, layer.visible, layer.color, layer.ltype) = (true, true, self.prefs.help_color, LType::from_dxf(&self.prefs.help_ltype));
        i
    }

    /// Was ein Klick an der Stelle `p` erzeugen würde
    pub fn help_kinds(&self, p: V) -> Vec<Kind> {
        match self.tool {
            Tool::HelpH => vec![line(p, 0.0)],
            Tool::HelpV => vec![line(p, PI / 2.0)],
            Tool::HelpCross => vec![line(p, 0.0), line(p, PI / 2.0)],
            Tool::HelpAngle => vec![line(p, self.help_angle.to_radians())],
            Tool::Help2P => match self.pts.first() {
                Some(a) if a.dist(p) > 1e-9 => vec![line(*a, (p - *a).ang())],
                _ => vec![],
            },
            Tool::HelpPar => match self.pts[..] {
                [a, b] => {
                    // bei festem Abstand zählt nur die Seite: hat der Linienfang den Punkt auf die Kante gezogen, gilt die Maus selbst
                    let on_edge = self.offset_dist.is_some() && (b - a).perp().dot(p - a).abs() < 1e-6 * a.dist(b);
                    parallel(a, b, if on_edge { self.raw_cursor } else { p }, self.offset_dist).into_iter().collect()
                }
                _ => vec![],
            },
            Tool::HelpCircle => match self.pts.first() {
                Some(c) if c.dist(p) > 1e-9 => vec![Kind::Circle { c: *c, r: c.dist(p) }],
                _ => vec![],
            },
            _ => vec![],
        }
    }

    pub fn add_help(&mut self, kinds: Vec<Kind>) {
        if kinds.is_empty() {
            return;
        }
        self.push_undo();
        let layer = self.help_layer();
        for kind in kinds {
            self.doc.ents.push(Ent { layer, color: None, width: None, kind });
        }
    }

    /// Nullpunkt setzen: auf die Linie unter der Maus oder frei auf den Punkt `p`
    fn set_zero(&mut self, p: V) {
        let (tol, raw) = (8.0 / self.view.s, self.raw_cursor);
        let edge = self.doc.ents.iter().filter(|e| self.doc.layers.get(e.layer).is_some_and(|l| l.visible)).flat_map(|e| segments(&e.kind)).filter(|(a, b)| a.dist(*b) > 1e-9 && seg_dist(p, *a, *b) <= tol).min_by(|s, t| seg_dist(raw, s.0, s.1).total_cmp(&seg_dist(raw, t.0, t.1)));
        // ohne gefangenen Punkt auf die Linie ziehen; eingetippte Punkte bleiben, wie sie sind
        let free = self.snap_mark.is_none() && p == self.cursor;
        let mut at = p;
        let mut dir = None;
        if let Some((a, b)) = edge {
            let u = (b - a).norm();
            let foot = a + u * (p - a).dot(u).clamp(0.0, a.dist(b));
            if free || foot.dist(p) < 1e-6 {
                (at, dir) = (foot, Some(u.ang()));
            }
        }
        self.push_undo();
        (self.doc.zero, self.doc.zero_dir) = (at, dir);
    }

    pub fn reset_zero(&mut self) {
        self.push_undo();
        (self.doc.zero, self.doc.zero_dir) = (v(0.0, 0.0), None);
        self.msg = "Nullpunkt liegt wieder auf 0 / 0".into();
    }

    /// Hilfslinien nach dem Eingabefeld: Abstand zum Nullpunkt in der Richtung des gewählten Werkzeugs
    pub fn help_at(&mut self, input: &str) -> bool {
        let Some(list) = distances(input) else {
            self.msg = "Bitte einen Abstand in mm eingeben, mehrere mit Semikolon trennen (100; 350)".into();
            return false;
        };
        let zero = self.doc.zero;
        let at = |angle: f64| list.iter().map(|d| offset_line(zero, angle, *d)).collect::<Vec<_>>();
        let kinds = match (self.tool, self.doc.zero_dir) {
            (Tool::HelpH, _) => at(0.0),
            (Tool::HelpV, _) => at(PI / 2.0),
            (Tool::HelpAngle, _) => at(self.help_angle.to_radians()),
            (Tool::HelpCross, _) => match list[..] {
                [x, y] => vec![offset_line(zero, 0.0, y), offset_line(zero, PI / 2.0, x)],
                _ => {
                    self.msg = "Für das Kreuz zwei Abstände eingeben: waagerecht; senkrecht".into();
                    return false;
                }
            },
            (Tool::HelpCircle, _) => list.iter().filter(|r| **r > 0.0).map(|r| Kind::Circle { c: zero, r: *r }).collect(),
            // sonst parallel zu der Linie, auf der der Nullpunkt liegt
            (_, Some(dir)) => at(dir),
            _ => {
                self.msg = "Erst Waagerecht, Senkrecht oder Winkel wählen oder den Nullpunkt auf eine Linie setzen".into();
                return false;
            }
        };
        let count = kinds.len();
        self.add_help(kinds);
        self.pts.clear();
        self.msg = format!("{count} Hilfselement(e) gesetzt, Abstand zum Nullpunkt: {}", input.trim());
        true
    }

    /// Bereich unter dem Hilfslinien-Menü: Nullpunkt und Eingabefeld für den Abstand
    pub fn help_panel(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        let zero = self.doc.zero;
        ui.label(format!("Nullpunkt  {:.2} / {:.2}", zero.x, zero.y));
        let d = self.cursor - zero;
        ui.label(format!("Maus dazu  {:.2} / {:.2}", d.x, d.y));
        ui.add_space(3.0);
        let kind = match (self.tool, self.doc.zero_dir) {
            (Tool::HelpH, _) => "waagerecht, + oben",
            (Tool::HelpV, _) => "senkrecht, + rechts",
            (Tool::HelpCross, _) => "Kreuz: x; y",
            (Tool::HelpAngle, _) => "unter Winkel",
            (Tool::HelpCircle, _) => "Kreis: Radius",
            (_, Some(_)) => "parallel zur Nulllinie",
            _ => "Richtung wählen",
        };
        ui.label(format!("Abstand ({kind})"));
        ui.horizontal(|ui| {
            let r = ui.add(egui::TextEdit::singleline(&mut self.help_dist).desired_width(110.0).hint_text("mm, z. B. 100; 350"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Setzen").clicked() || enter {
                let input = self.help_dist.clone();
                if self.help_at(&input) {
                    self.help_dist.clear();
                }
                r.request_focus();
            }
        });
    }

    /// Marke am Nullpunkt, solange mit Hilfslinien gearbeitet wird
    pub fn draw_zero(&self, painter: &egui::Painter, rect: egui::Rect) {
        if self.menu != MenuId::Hilf && !self.tool.is_help() {
            return;
        }
        let col = egui::Color32::from_rgb(80, 220, 255);
        let c = self.view.w2s(rect, self.doc.zero);
        let stroke = egui::Stroke::new(1.5, col);
        painter.circle_stroke(c, 6.0, stroke);
        let u = V::from_angle(self.doc.zero_dir.unwrap_or(0.0));
        let u = egui::vec2(u.x as f32, -u.y as f32);
        painter.line_segment([c - u * 16.0, c + u * 16.0], stroke);
        painter.line_segment([c - u.rot90() * 10.0, c + u.rot90() * 10.0], stroke);
        painter.text(c + egui::vec2(9.0, -9.0), egui::Align2::LEFT_BOTTOM, "0", egui::FontId::proportional(14.0), col);
    }

    pub fn help_click(&mut self, p: V) {
        match self.tool {
            Tool::HelpZero => self.set_zero(p),
            Tool::HelpPar if self.pts.len() < 2 => {
                // Bezugskante wählen: Linie oder eine Seite eines Linienzugs
                let raw = self.raw_cursor;
                let tol = 8.0 / self.view.s;
                let edge = self.doc.ents.iter().filter(|e| self.doc.layers.get(e.layer).is_some_and(|l| l.visible)).flat_map(|e| segments(&e.kind)).map(|(a, b)| ((a, b), seg_dist(raw, a, b))).filter(|(_, d)| *d <= tol).min_by(|a, b| a.1.total_cmp(&b.1));
                match edge {
                    Some(((a, b), _)) => self.pts = vec![a, b],
                    None => self.msg = "Bitte eine Linie anklicken".into(),
                }
            }
            Tool::HelpPar => {
                let kinds = self.help_kinds(p);
                self.add_help(kinds);
                self.pts.clear();
            }
            Tool::Help2P | Tool::HelpCircle if self.pts.is_empty() => self.pts.push(p),
            _ => {
                let kinds = self.help_kinds(p);
                self.add_help(kinds);
                self.pts.clear();
            }
        }
    }

    /// Eingetippte Zahl: Winkel, Abstand oder Radius
    pub fn help_number(&mut self, x: f64) -> bool {
        match self.tool {
            Tool::HelpAngle => self.help_angle = x,
            Tool::HelpPar if x > 0.0 => self.offset_dist = Some(x),
            Tool::HelpCircle if x > 0.0 && !self.pts.is_empty() => {
                let c = self.pts[0];
                self.add_help(vec![Kind::Circle { c, r: x }]);
                self.pts.clear();
            }
            _ => return false,
        }
        true
    }

    pub fn help_prompt(&self) -> String {
        match self.tool {
            Tool::HelpZero => "Nullpunkt: Linie, Hilfslinie oder Punkt anklicken".into(),
            Tool::HelpH => "Hilfslinie waagerecht: Punkt wählen oder Abstand zum Nullpunkt eintippen".into(),
            Tool::HelpV => "Hilfslinie senkrecht: Punkt wählen oder Abstand zum Nullpunkt eintippen".into(),
            Tool::HelpCross => "Hilfslinienkreuz: Punkt wählen".into(),
            Tool::HelpAngle => format!("Hilfslinie unter {}°: Punkt wählen (anderen Winkel eintippen)", self.help_angle),
            Tool::Help2P => if self.pts.is_empty() { "Hilfslinie: ersten Punkt wählen".into() } else { "Hilfslinie: zweiten Punkt wählen".into() },
            Tool::HelpPar => match (self.pts.len(), self.offset_dist) {
                (0 | 1, d) => format!("Hilfsparallele: Linie anklicken{}", d.map_or(" (Abstand vorher eintippen möglich)".into(), |d| format!(" (Abstand {d} mm)"))),
                (_, Some(d)) => format!("Hilfsparallele: Seite wählen (Abstand {d} mm)"),
                _ => "Hilfsparallele: Punkt wählen, durch den sie geht, oder Abstand eintippen".into(),
            },
            Tool::HelpCircle => if self.pts.is_empty() { "Hilfskreis: Mittelpunkt".into() } else { "Hilfskreis: Punkt auf dem Kreis oder Radius eintippen".into() },
            _ => String::new(),
        }
    }

    pub fn clear_help(&mut self) {
        let count = self.doc.ents.iter().filter(|e| self.doc.is_help(e)).count();
        if count > 0 {
            self.push_undo();
            let help: Vec<bool> = self.doc.layers.iter().map(|l| l.help).collect();
            self.doc.ents.retain(|e| !help.get(e.layer).copied().unwrap_or(false));
            self.cancel();
        }
        self.msg = format!("{count} Hilfselement(e) gelöscht");
    }

    /// Geänderte Darstellung auch auf vorhandene Hilfslayer anwenden
    pub fn restyle_help(&mut self) {
        let (color, ltype) = (self.prefs.help_color, LType::from_dxf(&self.prefs.help_ltype));
        for layer in self.doc.layers.iter_mut().filter(|l| l.help) {
            (layer.color, layer.ltype) = (color, ltype);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(kind: Kind) -> Ent {
        Ent { layer: 0, color: None, width: None, kind }
    }

    #[test]
    fn help_lines_are_constructed_snapped_and_never_printed() {
        let mut a = App::new(None, None);
        a.tool = Tool::HelpCross;
        a.help_click(v(10.0, 20.0));
        assert_eq!(a.doc.ents.len(), 2);
        assert!(a.doc.ents.iter().all(|e| a.doc.is_help(e)));
        assert_eq!(a.doc.extents(), None, "zählt nicht zur Zeichnung");
        assert!(crossings(&a.doc.ents[0], &a.doc.ents[1]).iter().any(|p| p.dist(v(10.0, 20.0)) < 1e-6));

        let text = |d: &Drawing| crate::print::pdf(d, &Default::default(), &Default::default(), None).len();
        let empty = Drawing { ents: vec![], ..a.doc.clone() };
        assert_eq!(text(&a.doc), text(&empty));

        let back = crate::dxf::read_dxf(&crate::dxf::write_dxf(&a.doc)).unwrap();
        assert!(back.ents.iter().all(|e| back.is_help(e)) && back.ents.len() == 2);

        a.clear_help();
        assert!(a.doc.ents.is_empty());
        a.do_undo();
        assert_eq!(a.doc.ents.len(), 2);
    }

    #[test]
    fn distances_refer_to_a_zero_point_on_any_line() {
        let mut a = App::new(None, None);
        a.view.s = 1.0;
        a.doc.ents = vec![ent(Kind::Line { a: v(0.0, 40.0), b: v(500.0, 40.0) })];
        a.tool = Tool::HelpZero;
        (a.snap_line, a.raw_cursor) = (false, v(200.0, 43.0));
        a.compute_cursor(v(200.0, 43.0));
        a.help_click(a.cursor);
        assert!(a.doc.zero.dist(v(200.0, 40.0)) < 1e-9);
        let on = |a: &App, p: V| a.doc.ents.last().unwrap().dist_to(p) < 1e-6;
        // parallel zur Nulllinie, auch mehrere auf einmal
        assert!(a.help_at("100; 350,5") && a.doc.ents.len() == 3 && on(&a, v(7.0, 390.5)));
        a.tool = Tool::HelpV;
        a.exec_cmd("-50");
        assert!(on(&a, v(150.0, 9.0)));
        a.tool = Tool::HelpCross;
        assert!(!a.help_at("5") && a.help_at("10; 20") && on(&a, v(210.0, 0.0)));
        // Nullpunkt auf eine Hilfslinie; er bleibt in der DXF erhalten
        a.tool = Tool::HelpZero;
        a.snap_line = true;
        a.raw_cursor = v(100.0, 392.0);
        a.compute_cursor(v(100.0, 392.0));
        a.help_click(a.cursor);
        assert!((a.doc.zero.y - 390.5).abs() < 1e-6);
        let back = crate::dxf::read_dxf(&crate::dxf::write_dxf(&a.doc)).unwrap();
        assert!(back.zero.dist(a.doc.zero) < 1e-6 && back.zero_dir.is_some());
        assert!(distances("abc").is_none());
    }

    #[test]
    fn parallels_keep_side_and_distance() {
        let y = |k: Option<Kind>| match k {
            Some(Kind::Line { a, .. }) => a.y,
            _ => panic!(),
        };
        assert_eq!(y(parallel(v(0.0, 0.0), v(100.0, 0.0), v(5.0, -3.0), Some(19.0))), -19.0);
        assert_eq!(y(parallel(v(0.0, 0.0), v(100.0, 0.0), v(5.0, 7.0), None)), 7.0);
        let circle = ent(Kind::Circle { c: v(0.0, 0.0), r: 5.0 });
        let other = ent(Kind::Circle { c: v(8.0, 0.0), r: 5.0 });
        assert!(crossings(&circle, &other).iter().any(|p| p.dist(v(4.0, 3.0)) < 1e-6));
        let (a, b) = clip(v(-1e5, 2.0), v(1e5, 2.0), v(0.0, 0.0), v(10.0, 10.0)).unwrap();
        assert!(a.dist(v(0.0, 2.0)) < 1e-6 && b.dist(v(10.0, 2.0)) < 1e-6);
    }
}
