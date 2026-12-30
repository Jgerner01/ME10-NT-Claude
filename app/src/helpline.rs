//! Zweck:    Hilfslinien und Hilfskreise (Konstruktionsgeometrie wie in ME10). Sie liegen auf eigenem
//!           Layer, lassen sich samt Schnittpunkten fangen und werden nie gedruckt.
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{App, Tool};
use crate::geom::*;
use crate::model::*;
use std::f64::consts::PI;

/// halbe Länge einer Hilfslinie in mm: praktisch unbegrenzt, gezeichnet wird nur der sichtbare Teil
const HALF: f64 = 100_000.0;

impl Tool {
    pub fn is_help(self) -> bool {
        matches!(self, Tool::HelpH | Tool::HelpV | Tool::HelpCross | Tool::HelpAngle | Tool::Help2P | Tool::HelpPar | Tool::HelpCircle)
    }
}

/// Hilfslinie durch `p` in Richtung `angle` (Bogenmaß)
pub fn line(p: V, angle: f64) -> Kind {
    let d = V::from_angle(angle) * HALF;
    Kind::Line { a: p - d, b: p + d }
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

    pub fn help_click(&mut self, p: V) {
        match self.tool {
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
            Tool::HelpH => "Hilfslinie waagerecht: Punkt wählen".into(),
            Tool::HelpV => "Hilfslinie senkrecht: Punkt wählen".into(),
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
