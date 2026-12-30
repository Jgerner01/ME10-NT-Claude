//! Zweck:    Ecken verbinden, abrunden und fasen; Stutzen und Verlängern für Linien, Linienzüge,
//!           Kreise und Bögen
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use crate::app::{App, Tool};
use crate::geom::*;
use crate::helpline::{crossings, segments};
use crate::model::*;
use std::f64::consts::PI;

const EPS: f64 = 1e-6;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    Corner,
    Round(f64),
    Cut(f64),
}

/// Ergebnis einer Ecke: die beiden verbleibenden Linien (vom fernen Ende zur Ecke) und das Zwischenstück
pub struct Joint {
    pub first: (V, V),
    pub second: (V, V),
    pub between: Option<Kind>,
}

/// Zwei Linien zur Ecke verbinden. `ca` und `cb` liegen auf den Teilen, die stehen bleiben.
pub fn join(a: (V, V), ca: V, b: (V, V), cb: V, how: How) -> Result<Joint, String> {
    let (da, db) = ((a.1 - a.0).norm(), (b.1 - b.0).norm());
    let det = da.cross(db);
    if det.abs() < 1e-9 {
        return Err("Die Linien sind parallel und haben keine gemeinsame Ecke".into());
    }
    let p = a.0 + da * ((b.0 - a.0).cross(db) / det);
    let toward = |d: V, c: V| if (c - p).dot(d) >= 0.0 { d } else { -d };
    let (ua, ub) = (toward(da, ca), toward(db, cb));
    let half = ua.dot(ub).clamp(-1.0, 1.0).acos() / 2.0;
    let t = match how {
        How::Corner => 0.0,
        How::Round(r) => r / half.tan(),
        How::Cut(d) => d,
    };
    let far = |s: (V, V), u: V| if (s.0 - p).dot(u) >= (s.1 - p).dot(u) { s.0 } else { s.1 };
    let (fa, fb) = (far(a, ua), far(b, ub));
    if (fa - p).dot(ua) <= t + EPS || (fb - p).dot(ub) <= t + EPS {
        return Err(if how == How::Corner { "Hier bleibt keine Linie übrig".into() } else { "Das Maß ist zu groß für diese Linien".into() });
    }
    let (ta, tb) = (p + ua * t, p + ub * t);
    let between = match how {
        How::Round(r) if r > EPS => {
            let c = p + (ua + ub).norm() * (r / half.sin());
            let (s, e) = ((ta - c).ang(), (tb - c).ang());
            let (a0, a1) = if norm_ang(e - s) <= PI { (s, e) } else { (e, s) };
            Some(Kind::Arc { c, r, a0, a1 })
        }
        How::Cut(d) if d > EPS => Some(Kind::Line { a: ta, b: tb }),
        _ => None,
    };
    Ok(Joint { first: (fa, ta), second: (fb, tb), between })
}

/// Linienzug an der Stelle `i` durch Einzellinien ersetzen; liefert die Nummern der Linien
fn split(ents: &mut Vec<Ent>, i: usize) -> Vec<usize> {
    let old = ents[i].clone();
    let mut idx = vec![];
    for (k, (a, b)) in segments(&old.kind).into_iter().enumerate() {
        let e = Ent { kind: Kind::Line { a, b }, ..old.clone() };
        // die erste Linie nimmt den Platz des Linienzugs ein, damit andere Nummern gültig bleiben
        if k == 0 {
            ents[i] = e;
            idx.push(i);
        } else {
            idx.push(ents.len());
            ents.push(e);
        }
    }
    idx
}

fn nearest(kind: &Kind, p: V) -> Option<usize> {
    segments(kind).iter().enumerate().map(|(k, (a, b))| (k, seg_dist(p, *a, *b))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// Ecke zwischen den Elementen `i` (angeklickt bei `ci`) und `j` (bei `cj`) herstellen
pub fn join_ents(doc: &Drawing, i: usize, ci: V, j: usize, cj: V, how: How) -> Result<Vec<Ent>, String> {
    let mut ents = doc.ents.clone();
    let (Some(ki), Some(kj)) = (nearest(&ents[i].kind, ci), nearest(&ents[j].kind, cj)) else { return Err("Ecken gibt es nur zwischen geraden Linien und Rechteckseiten".into()) };
    let (li, lj, pi, pj);
    if i == j {
        let Kind::Poly { pts, closed } = ents[i].kind.clone() else { return Err("Bitte zwei verschiedene Linien anklicken".into()) };
        let n = pts.len();
        let next = |k: usize| if closed { (k + 1) % n } else { k + 1 };
        let corner = if next(ki) == kj {
            kj
        } else if next(kj) == ki {
            ki
        } else {
            return Err("Bitte zwei benachbarte Seiten anklicken".into());
        };
        let prev = pts[(corner + n - 1) % n];
        let after = pts[(corner + 1) % n];
        match how {
            How::Corner => return Err("Diese Seiten bilden schon eine Ecke".into()),
            How::Cut(_) => {
                // die Fase passt in den Linienzug: aus einem Eckpunkt werden zwei
                let joint = join((prev, pts[corner]), prev, (pts[corner], after), after, how)?;
                let mut pts = pts;
                pts.splice(corner..=corner, [joint.first.1, joint.second.1]);
                ents[i].kind = Kind::Poly { pts, closed };
                return Ok(ents);
            }
            How::Round(_) => {
                let idx = split(&mut ents, i);
                let before = if ki == corner { kj } else { ki };
                (li, lj, pi, pj) = (idx[before], idx[corner], prev, after);
            }
        }
    } else {
        li = if matches!(ents[i].kind, Kind::Poly { .. }) { split(&mut ents, i)[ki] } else { i };
        lj = if matches!(ents[j].kind, Kind::Poly { .. }) { split(&mut ents, j)[kj] } else { j };
        (pi, pj) = (ci, cj);
    }
    let (Kind::Line { a, b }, Kind::Line { a: c, b: d }) = (ents[li].kind.clone(), ents[lj].kind.clone()) else { return Err("Ecken gibt es nur zwischen geraden Linien und Rechteckseiten".into()) };
    let joint = join((a, b), pi, (c, d), pj, how)?;
    ents[li].kind = Kind::Line { a: joint.first.0, b: joint.first.1 };
    ents[lj].kind = Kind::Line { a: joint.second.0, b: joint.second.1 };
    if let Some(kind) = joint.between {
        let e = Ent { kind, ..ents[li].clone() };
        ents.push(e);
    }
    Ok(ents)
}

/// Element als Weg mit Längenmaß: Stelle eines Punktes und Teilstücke
struct Path<'a> {
    kind: &'a Kind,
    total: f64,
    closed: bool,
}

impl<'a> Path<'a> {
    fn new(kind: &'a Kind) -> Option<Self> {
        let (total, closed) = match kind {
            Kind::Line { a, b } => (a.dist(*b), false),
            Kind::Circle { r, .. } => (2.0 * PI * r, true),
            Kind::Arc { r, a0, a1, .. } => (norm_ang(a1 - a0) * r, false),
            Kind::Poly { closed, .. } => (segments(kind).iter().map(|(a, b)| a.dist(*b)).sum(), *closed),
            _ => return None,
        };
        (total > EPS).then_some(Path { kind, total, closed })
    }

    fn at(&self, p: V) -> f64 {
        match self.kind {
            Kind::Circle { c, r } => norm_ang((p - *c).ang()) * r,
            Kind::Arc { c, r, a0, a1 } => {
                let (x, sweep) = (norm_ang((p - *c).ang() - a0), norm_ang(a1 - a0));
                // außerhalb des Bogens: das nähere Ende
                if x <= sweep { x * r } else if x - sweep < 2.0 * PI - x { self.total } else { 0.0 }
            }
            _ => {
                let mut start = 0.0;
                let mut best = (f64::MAX, 0.0);
                for (a, b) in segments(self.kind) {
                    let len = a.dist(b);
                    let d = seg_dist(p, a, b);
                    if d < best.0 && len > 0.0 {
                        best = (d, start + (p - a).dot((b - a).norm()).clamp(0.0, len));
                    }
                    start += len;
                }
                best.1
            }
        }
    }

    /// Teilstück von `t0` bis `t1`; bei geschlossenen Wegen darf `t1` über den Anfang hinausgehen
    fn part(&self, t0: f64, t1: f64) -> Kind {
        match self.kind {
            Kind::Circle { c, r } => Kind::Arc { c: *c, r: *r, a0: norm_ang(t0 / r), a1: norm_ang(t1 / r) },
            Kind::Arc { c, r, a0, .. } => Kind::Arc { c: *c, r: *r, a0: norm_ang(a0 + t0 / r), a1: norm_ang(a0 + t1 / r) },
            _ => {
                let segs = segments(self.kind);
                let mut pts: Vec<V> = vec![];
                let mut start = 0.0;
                for (a, b) in segs.iter().chain(if self.closed { &segs[..] } else { &[] }) {
                    let len = a.dist(*b);
                    let (lo, hi) = (t0.max(start), t1.min(start + len));
                    if hi - lo > 1e-9 {
                        let u = (*b - *a).norm();
                        if pts.is_empty() {
                            pts.push(*a + u * (lo - start));
                        }
                        pts.push(if hi >= start + len { *b } else { *a + u * (hi - start) });
                    }
                    start += len;
                }
                if matches!(self.kind, Kind::Line { .. }) { Kind::Line { a: pts[0], b: pts[pts.len() - 1] } } else { Kind::Poly { pts, closed: false } }
            }
        }
    }
}

/// Den angeklickten Teil bis zu den nächsten Schnittpunkten mit der Begrenzung entfernen
pub fn trim(e: &Ent, bound: &Ent, click: V) -> Option<Vec<Kind>> {
    let path = Path::new(&e.kind)?;
    let tc = path.at(click);
    let mut hits: Vec<f64> = crossings(e, bound).into_iter().map(|p| path.at(p)).collect();
    hits.sort_by(f64::total_cmp);
    hits.dedup_by(|a, b| (*a - *b).abs() < EPS);
    if path.closed {
        if hits.len() > 1 && path.total - hits[hits.len() - 1] + hits[0] < EPS {
            hits.pop();
        }
        if hits.len() < 2 {
            return None;
        }
        let after = hits.iter().copied().find(|t| *t > tc).unwrap_or(hits[0]);
        let before = hits.iter().rev().copied().find(|t| *t <= tc).unwrap_or(hits[hits.len() - 1]);
        let end = if before > after { before } else { before + path.total };
        return Some(vec![path.part(after, end)]);
    }
    hits.retain(|t| *t > EPS && *t < path.total - EPS);
    let before = hits.iter().rev().copied().find(|t| *t <= tc);
    let after = hits.iter().copied().find(|t| *t > tc);
    let parts: Vec<Kind> = before.map(|t| path.part(0.0, t)).into_iter().chain(after.map(|t| path.part(t, path.total))).collect();
    (!parts.is_empty()).then_some(parts)
}

/// Das Ende, das dem Klick näher liegt, bis zur Begrenzung verlängern
pub fn extend(e: &Ent, bound: &Ent, click: V) -> Option<Kind> {
    let path = Path::new(&e.kind).filter(|p| !p.closed)?;
    let at_end = path.at(click) >= path.total / 2.0;
    // nächster Treffer jenseits von `tip` in der Richtung von `from` nach `tip`
    let reach = |from: V, tip: V| {
        let u = (tip - from).norm();
        line_hits(from, tip, bound).into_iter().map(|p| (p - tip).dot(u)).filter(|t| *t > EPS).min_by(f64::total_cmp).map(|t| tip + u * t)
    };
    match &e.kind {
        Kind::Line { a, b } if at_end => reach(*a, *b).map(|b| Kind::Line { a: *a, b }),
        Kind::Line { a, b } => reach(*b, *a).map(|a| Kind::Line { a, b: *b }),
        Kind::Poly { pts, .. } => {
            let mut pts = pts.clone();
            let n = pts.len();
            if at_end {
                pts[n - 1] = reach(pts[n - 2], pts[n - 1])?;
            } else {
                pts[0] = reach(pts[1], pts[0])?;
            }
            Some(Kind::Poly { pts, closed: false })
        }
        Kind::Arc { c, r, a0, a1 } => {
            let full = Ent { kind: Kind::Circle { c: *c, r: *r }, ..e.clone() };
            let free = 2.0 * PI - norm_ang(a1 - a0);
            let step = crossings(&full, bound).into_iter().map(|p| (p - *c).ang()).map(|x| if at_end { norm_ang(x - a1) } else { norm_ang(a0 - x) }).filter(|d| d * r > EPS && *d < free - 1e-9).min_by(f64::total_cmp)?;
            Some(if at_end { Kind::Arc { c: *c, r: *r, a0: *a0, a1: a1 + step } } else { Kind::Arc { c: *c, r: *r, a0: a0 - step, a1: *a1 } })
        }
        _ => None,
    }
}

impl App {
    /// Maß der Ecke für das gewählte Werkzeug
    pub fn corner_how(&self) -> How {
        match self.tool {
            Tool::Fillet => How::Round(self.fillet_radius),
            Tool::Chamfer => How::Cut(self.chamfer),
            _ => How::Corner,
        }
    }

    /// Klick mit Ecke, Rundung oder Fase. Es zählt die Mausposition ohne Fang: Ein gefangener Eckpunkt
    /// verriete nicht, welche Seite stehen bleiben soll.
    pub fn corner_click(&mut self, raw: V, tol: f64) {
        let Some(i) = self.pick(raw, tol) else { return };
        if !matches!(self.doc.ents[i].kind, Kind::Line { .. } | Kind::Poly { .. }) {
            self.note = Some("Ecken gibt es nur zwischen geraden Linien und Rechteckseiten".into());
            return;
        }
        let Some(first) = self.picked.take() else {
            self.picked = Some(i);
            self.pick_at = raw;
            return;
        };
        match join_ents(&self.doc, first, self.pick_at, i, raw, self.corner_how()) {
            Ok(ents) => {
                self.push_undo();
                self.doc.ents = ents;
            }
            Err(text) => self.note = Some(text),
        }
    }

    /// Stutzen und Verlängern: erst die Begrenzung, dann beliebig viele Elemente
    pub fn trim_click(&mut self, raw: V, tol: f64) {
        let Some(bi) = self.boundary else {
            self.boundary = self.pick(raw, tol);
            return;
        };
        let Some(ti) = self.pick(raw, tol) else {
            self.note = Some("Nichts gefunden".into());
            return;
        };
        if ti == bi {
            self.note = Some("Die Begrenzung selbst kann nicht bearbeitet werden".into());
            return;
        }
        let (e, bound) = (self.doc.ents[ti].clone(), &self.doc.ents[bi]);
        let Some(path) = Path::new(&e.kind) else {
            self.note = Some("Das geht nur bei Linien, Linienzügen, Kreisen und Bögen".into());
            return;
        };
        let new = if self.tool == Tool::Trim {
            trim(&e, bound, raw)
        } else if path.closed {
            self.note = Some("Geschlossene Elemente haben kein Ende zum Verlängern".into());
            return;
        } else {
            extend(&e, bound, raw).map(|k| vec![k])
        };
        let Some(new) = new else {
            self.note = Some(if self.tool == Tool::Trim && path.closed { "Zum Stutzen braucht es zwei Schnittpunkte mit der Begrenzung".into() } else { "Kein Schnittpunkt mit der Begrenzung gefunden".into() });
            return;
        };
        self.push_undo();
        // das erste Teilstück bleibt an seinem Platz, so bleibt die Nummer der Begrenzung gültig
        for (n, kind) in new.into_iter().enumerate() {
            if n == 0 {
                self.doc.ents[ti].kind = kind;
            } else {
                self.doc.ents.push(Ent { kind, ..e.clone() });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ent(kind: Kind) -> Ent {
        Ent { layer: 0, color: None, width: None, kind }
    }
    fn line(a: V, b: V) -> Ent {
        ent(Kind::Line { a, b })
    }
    fn rect() -> Ent {
        ent(Kind::Poly { pts: vec![v(0.0, 0.0), v(100.0, 0.0), v(100.0, 50.0), v(0.0, 50.0)], closed: true })
    }
    fn near(a: V, b: V) -> bool {
        a.dist(b) < 1e-6
    }

    #[test]
    fn lines_are_joined_rounded_and_chamfered() {
        // zu kurze und überstehende Linie werden zur Ecke
        let j = join((v(0.0, 0.0), v(80.0, 0.0)), v(10.0, 0.0), (v(100.0, -20.0), v(100.0, 60.0)), v(100.0, 40.0), How::Corner).unwrap();
        assert!(near(j.first.1, v(100.0, 0.0)) && near(j.second.0, v(100.0, 60.0)) && near(j.second.1, v(100.0, 0.0)));
        let j = join((v(0.0, 0.0), v(100.0, 0.0)), v(10.0, 0.0), (v(100.0, 0.0), v(100.0, 60.0)), v(100.0, 40.0), How::Round(10.0)).unwrap();
        assert!(near(j.first.1, v(90.0, 0.0)) && near(j.second.1, v(100.0, 10.0)));
        let Some(Kind::Arc { c, r, a0, a1 }) = j.between else { panic!() };
        assert!(near(c, v(90.0, 10.0)) && r == 10.0 && (norm_ang(a1 - a0) - PI / 2.0).abs() < 1e-9);
        assert!(join((v(0.0, 0.0), v(100.0, 0.0)), v(10.0, 0.0), (v(100.0, 0.0), v(100.0, 60.0)), v(100.0, 40.0), How::Cut(70.0)).is_err());
    }

    #[test]
    fn every_corner_of_a_rectangle_can_be_changed() {
        let mut d = App::new(None, None).doc;
        d.ents = vec![rect(), line(v(0.0, 200.0), v(9.0, 200.0))];
        let mids = [v(50.0, 0.0), v(100.0, 25.0), v(50.0, 50.0), v(0.0, 25.0)];
        for k in 0..4 {
            for (p, q) in [(mids[k], mids[(k + 1) % 4]), (mids[(k + 1) % 4], mids[k])] {
                let cut = join_ents(&d, 0, p, 0, q, How::Cut(5.0)).unwrap();
                assert!(cut.len() == 2 && cut[0].vertices().len() == 5);
                let round = join_ents(&d, 0, p, 0, q, How::Round(10.0)).unwrap();
                // vier Linien, ein Bogen; die fremde Linie bleibt an ihrem Platz
                assert!(round.len() == 6 && near(round[1].vertices()[1], v(9.0, 200.0)));
                let length: f64 = round.iter().filter_map(|e| match e.kind { Kind::Line { a, b } => Some(a.dist(b)), _ => None }).sum();
                assert!((length - (300.0 - 20.0 + 9.0)).abs() < 1e-6);
                let Kind::Arc { c, .. } = round[5].kind else { panic!() };
                assert!(c.x > 5.0 && c.x < 95.0 && c.y > 5.0 && c.y < 45.0);
            }
        }
        assert!(join_ents(&d, 0, mids[0], 0, mids[2], How::Cut(5.0)).is_err());
    }

    fn one(k: Option<Vec<Kind>>) -> Kind {
        let k = k.unwrap();
        assert_eq!(k.len(), 1);
        k[0].clone()
    }

    #[test]
    fn rectangles_circles_and_arcs_are_trimmed() {
        let cut = line(v(50.0, -100.0), v(50.0, 100.0));
        // rechte Hälfte des Rechtecks fällt weg
        let Kind::Poly { pts, closed: false } = one(trim(&rect(), &cut, v(100.0, 25.0))) else { panic!() };
        assert!(pts.len() == 4 && near(pts[0], v(50.0, 50.0)) && near(pts[3], v(50.0, 0.0)));
        // die Seite über dem Anfangspunkt hinweg
        let Kind::Poly { pts, .. } = one(trim(&rect(), &cut, v(0.0, 25.0))) else { panic!() };
        assert!(pts.len() == 4 && near(pts[1], v(100.0, 0.0)));
        let circle = ent(Kind::Circle { c: v(50.0, 0.0), r: 10.0 });
        let Kind::Arc { a0, a1, .. } = one(trim(&circle, &cut, v(60.0, 0.0))) else { panic!() };
        assert!((a0 - PI / 2.0).abs() < 1e-9 && (a1 - 1.5 * PI).abs() < 1e-9);
        let arc = ent(Kind::Arc { c: v(50.0, 0.0), r: 10.0, a0: 0.0, a1: PI });
        assert_eq!(trim(&arc, &cut, v(59.0, 3.0)).unwrap().len(), 1);
        assert_eq!(trim(&line(v(0.0, 0.0), v(100.0, 0.0)), &circle, v(50.0, 0.0)).unwrap().len(), 2);
        assert!(trim(&rect(), &line(v(-5.0, 200.0), v(5.0, 200.0)), v(0.0, 25.0)).is_none());
    }

    #[test]
    fn open_ends_are_extended() {
        let to = line(v(50.0, -100.0), v(50.0, 100.0));
        let Some(Kind::Line { a, b }) = extend(&line(v(0.0, 0.0), v(20.0, 0.0)), &to, v(19.0, 0.0)) else { panic!() };
        assert!(near(a, v(0.0, 0.0)) && near(b, v(50.0, 0.0)));
        let poly = ent(Kind::Poly { pts: vec![v(0.0, 30.0), v(0.0, 0.0), v(20.0, 0.0)], closed: false });
        let Some(Kind::Poly { pts, .. }) = extend(&poly, &to, v(20.0, 0.0)) else { panic!() };
        assert!(near(pts[2], v(50.0, 0.0)));
        let arc = ent(Kind::Arc { c: v(50.0, 0.0), r: 10.0, a0: 0.0, a1: PI / 4.0 });
        let Some(Kind::Arc { a0, a1, .. }) = extend(&arc, &to, v(57.0, 7.0)) else { panic!() };
        assert!(a0 == 0.0 && (a1 - PI / 2.0).abs() < 1e-9);
    }
}
