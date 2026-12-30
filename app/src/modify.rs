//! "Ändern" commands, modelled on the ME10 MODIFY command (keywords found in the exe:
//! MOVE, COPY, MIRROR, ROTATE, SCALE, STRETCH, OFFSET, TRIM_ONE, TRIM_TWO, CUT_MIDDLE, EXTEND,
//! MULTIPLE, DEL_OLD): choose elements (click or window), then move / copy / ... them; elements that
//! are connected to the changed points follow, so connected lines get longer or shorter.
use crate::app::*;
use crate::geom::*;
use crate::model::*;

pub enum Op {
    Xf { xf: Xf, copy: bool, connect: bool },
    Stretch { lo: V, hi: V, d: V },
}

#[derive(Default)]
pub struct Changes {
    pub replace: Vec<(usize, Ent)>,
    pub add: Vec<Ent>,
}

const EPS: f64 = 1e-6;

impl App {
    fn visible(&self, e: &Ent) -> bool {
        self.doc.layers[e.layer.min(self.doc.layers.len() - 1)].visible
    }

    // ------------------------------------------------------------ prompts

    pub fn modify_prompt(&self) -> String {
        let n = self.pts.len();
        let t = self.tool;
        if t.is_sel_tool() && !self.sel_done {
            return if t == Tool::Stretch {
                "Strecken: Fenster aufziehen – Punkte im Fenster werden verschoben, angeschlossene Linien gedehnt".into()
            } else {
                format!("{}: Elemente anklicken oder Fenster aufziehen (links→rechts = ganz im Fenster, rechts→links = berührt) – {} gewählt, Enter = fertig", t.label(), self.sel.len())
            };
        }
        match t {
            Tool::Move => if n == 0 { "Verschieben: Bezugspunkt wählen".into() } else { "Verschieben: Zielpunkt wählen (oder @dx,dy eintippen)".into() },
            Tool::Copy => if n == 0 { "Kopieren: Bezugspunkt wählen".into() } else { "Kopieren: Zielpunkt wählen (weitere Kopien möglich, Enter/rechte Maustaste = Ende)".into() },
            Tool::Rotate => if n == 0 { "Drehen: Drehpunkt wählen".into() } else { "Drehen: Winkel in Grad eintippen oder Richtung wählen".into() },
            Tool::Mirror => if n == 0 { "Spiegeln: ersten Punkt der Spiegelachse wählen".into() } else { "Spiegeln: zweiten Punkt der Spiegelachse wählen".into() },
            Tool::Scale => match n {
                0 => "Skalieren: Basispunkt wählen".into(),
                1 => "Skalieren: Faktor eintippen oder Bezugspunkt wählen".into(),
                _ => "Skalieren: neuen Punkt wählen".into(),
            },
            Tool::Stretch => if n == 0 { "Strecken: Bezugspunkt wählen".into() } else { "Strecken: Zielpunkt wählen".into() },
            Tool::Offset => if self.picked.is_none() { "Parallel: Linie, Kreis oder Bogen anklicken (Abstand vorher eintippen möglich)".into() } else { "Parallel: Seite bzw. Punkt wählen, durch den die Parallele geht".into() },
            Tool::Trim => if self.boundary.is_none() { "Stutzen: Begrenzung anklicken".into() } else { "Stutzen: Linie an dem Teil anklicken, der wegfällt (Enter = Ende)".into() },
            Tool::Extend => if self.boundary.is_none() { "Verlängern: Begrenzung anklicken".into() } else { "Verlängern: Linie nahe dem Ende anklicken, das verlängert wird (Enter = Ende)".into() },
            Tool::LineH | Tool::LineV => if n == 0 { format!("{}: Startpunkt wählen", t.label()) } else { format!("{}: Länge/Endpunkt wählen", t.label()) },
            Tool::LineNorm => if self.picked.is_none() { "Lotrechte: Linie anklicken".into() } else { "Lotrechte: Punkt wählen, von dem aus das Lot gefällt wird".into() },
            Tool::HatchAuto => "Schraffur: geschlossene Kontur (Polylinie, Rechteck oder Kreis) anklicken".into(),
            Tool::ZoomWin => if n == 0 { "Zoom: erste Fensterecke wählen".into() } else { "Zoom: gegenüberliegende Fensterecke wählen".into() },
            _ => String::new(),
        }
    }

    // ------------------------------------------------------------ selection

    pub fn select_at(&mut self, p: V, tol: f64) {
        if let Some(i) = self.pick(p, tol) {
            if let Some(pos) = self.sel.iter().position(|x| *x == i) {
                self.sel.remove(pos);
            } else {
                self.sel.push(i);
            }
            self.msg = format!("{} Element(e) gewählt", self.sel.len());
        }
    }

    pub fn select_window(&mut self, a: V, b: V) {
        let lo = v(a.x.min(b.x), a.y.min(b.y));
        let hi = v(a.x.max(b.x), a.y.max(b.y));
        let crossing = b.x < a.x || self.tool == Tool::Stretch;
        let mut found = vec![];
        for (i, e) in self.doc.ents.iter().enumerate() {
            if self.visible(e) && !self.doc.is_help(e) && e.in_window(lo, hi, crossing) {
                found.push(i);
            }
        }
        if self.tool == Tool::Stretch {
            self.sel = found;
            self.stretch_win = Some((lo, hi));
            self.sel_done = !self.sel.is_empty();
        } else {
            for i in found {
                if !self.sel.contains(&i) {
                    self.sel.push(i);
                }
            }
        }
        self.msg = if self.tool == Tool::Stretch && self.sel.is_empty() { "Im Fenster liegt nichts".into() } else { self.prompt() };
    }

    pub fn erase_selection(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        self.push_undo();
        let mut idx = self.sel.clone();
        idx.sort_unstable();
        idx.dedup();
        for i in idx.into_iter().rev() {
            if i < self.doc.ents.len() {
                self.doc.ents.remove(i);
            }
        }
        let n = self.sel.len();
        self.sel.clear();
        self.sel_done = false;
        self.msg = format!("{} Element(e) gelöscht", n);
    }

    // ------------------------------------------------------------ the change itself

    fn connected(&self, moved: &[V], f: &dyn Fn(V) -> V, ch: &mut Changes) {
        if moved.is_empty() {
            return;
        }
        for (j, e) in self.doc.ents.iter().enumerate() {
            if self.sel.contains(&j) || !e.connectable() || !self.visible(e) {
                continue;
            }
            let vs = e.vertices();
            let mut e2 = e.clone();
            let mut changed = false;
            for (k, p) in vs.iter().enumerate() {
                if moved.iter().any(|m| m.dist(*p) < EPS) {
                    e2.set_vertex(k, f(*p));
                    changed = true;
                }
            }
            if changed {
                ch.replace.push((j, e2));
            }
        }
    }

    pub fn changes(&self, op: &Op) -> Changes {
        let mut ch = Changes::default();
        match op {
            Op::Xf { xf, copy, connect } => {
                if *copy {
                    for &i in &self.sel {
                        let mut e = self.doc.ents[i].clone();
                        e.transform(*xf);
                        ch.add.push(e);
                    }
                } else {
                    let mut moved = vec![];
                    for &i in &self.sel {
                        let mut e = self.doc.ents[i].clone();
                        moved.extend(e.vertices());
                        e.transform(*xf);
                        ch.replace.push((i, e));
                    }
                    if *connect {
                        let xf = *xf;
                        self.connected(&moved, &move |p| xf.pt(p), &mut ch);
                    }
                }
            }
            Op::Stretch { lo, hi, d } => {
                let inside = |p: V| p.x >= lo.x - EPS && p.x <= hi.x + EPS && p.y >= lo.y - EPS && p.y <= hi.y + EPS;
                let mut moved = vec![];
                for &i in &self.sel {
                    let mut e = self.doc.ents[i].clone();
                    let mut changed = false;
                    for (k, p) in e.vertices().iter().enumerate() {
                        if inside(*p) {
                            e.set_vertex(k, *p + *d);
                            moved.push(*p);
                            changed = true;
                        }
                    }
                    if changed {
                        ch.replace.push((i, e));
                    }
                }
                let dd = *d;
                // elements outside the window that touch a moved point follow as well
                let mut extra = Changes::default();
                self.connected(&moved, &move |p| p + dd, &mut extra);
                ch.replace.extend(extra.replace);
            }
        }
        ch
    }

    pub fn apply(&mut self, op: Op) {
        let ch = self.changes(&op);
        self.push_undo();
        for (i, e) in ch.replace {
            if i < self.doc.ents.len() {
                self.doc.ents[i] = e;
            }
        }
        self.doc.ents.extend(ch.add);
    }

    /// "Waagerecht" / "Senkrecht" option of Bewegen and Dehnen
    pub fn constrain(&self, d: V) -> V {
        match self.axis {
            1 => v(d.x, 0.0),
            2 => v(0.0, d.y),
            _ => d,
        }
    }

    pub fn preview_op(&self) -> Option<Op> {
        if !self.sel_done {
            return None;
        }
        let n = self.pts.len();
        let c = self.cursor;
        match self.tool {
            Tool::Move | Tool::Copy if n == 1 => Some(Op::Xf { xf: Xf::Move(self.constrain(c - self.pts[0])), copy: self.tool == Tool::Copy || self.keep_orig, connect: self.connect }),
            Tool::Mirror if n == 1 && self.mirror_axis != 0 => {
                let dir = if self.mirror_axis == 1 { v(1.0, 0.0) } else { v(0.0, 1.0) };
                Some(Op::Xf { xf: Xf::Mirror(self.pts[0], self.pts[0] + dir), copy: self.keep_orig, connect: false })
            }
            Tool::Rotate if n == 1 => Some(Op::Xf { xf: Xf::Rot(self.pts[0], (c - self.pts[0]).ang()), copy: self.keep_orig, connect: self.connect }),
            Tool::Mirror if n == 1 && c.dist(self.pts[0]) > EPS => Some(Op::Xf { xf: Xf::Mirror(self.pts[0], c), copy: self.keep_orig, connect: false }),
            Tool::Scale if n == 2 => {
                let r = self.pts[1].dist(self.pts[0]);
                if r < EPS {
                    return None;
                }
                Some(Op::Xf { xf: Xf::Scale(self.pts[0], c.dist(self.pts[0]) / r), copy: self.keep_orig, connect: self.connect })
            }
            Tool::Stretch if n == 1 => self.stretch_win.map(|(lo, hi)| Op::Stretch { lo, hi, d: self.constrain(c - self.pts[0]) }),
            _ => None,
        }
    }

    // ------------------------------------------------------------ clicks

    /// returns true when the click was handled here
    pub fn modify_click(&mut self, p: V) -> bool {
        let tol = 8.0 / self.view.s;
        let t = self.tool;
        if t == Tool::None {
            self.select_at(p, tol);
            return true;
        }
        if t.is_sel_tool() {
            if !self.sel_done {
                if t == Tool::Stretch {
                    self.msg = "Strecken: bitte ein Fenster aufziehen (Maustaste gedrückt halten)".into();
                } else {
                    self.select_at(p, tol);
                }
                return true;
            }
            self.pts.push(p);
            let n = self.pts.len();
            match t {
                Tool::Mirror if n == 1 && self.mirror_axis != 0 => {
                    let dir = if self.mirror_axis == 1 { v(1.0, 0.0) } else { v(0.0, 1.0) };
                    self.apply(Op::Xf { xf: Xf::Mirror(self.pts[0], self.pts[0] + dir), copy: self.keep_orig, connect: false });
                    self.cancel();
                }
                Tool::Move | Tool::Copy if n == 2 => {
                    let d = self.constrain(self.pts[1] - self.pts[0]);
                    let copy = t == Tool::Copy || self.keep_orig;
                    self.apply(Op::Xf { xf: Xf::Move(d), copy, connect: self.connect });
                    if copy && self.multiple {
                        self.pts.truncate(1);
                    } else {
                        self.cancel();
                    }
                }
                Tool::Rotate if n == 2 => {
                    let ang = (self.pts[1] - self.pts[0]).ang();
                    self.apply(Op::Xf { xf: Xf::Rot(self.pts[0], ang), copy: self.keep_orig, connect: self.connect });
                    self.cancel();
                }
                Tool::Mirror if n == 2 => {
                    if self.pts[0].dist(self.pts[1]) < EPS {
                        self.pts.pop();
                    } else {
                        self.apply(Op::Xf { xf: Xf::Mirror(self.pts[0], self.pts[1]), copy: self.keep_orig, connect: false });
                        self.cancel();
                    }
                }
                Tool::Scale if n == 3 => {
                    let r = self.pts[1].dist(self.pts[0]);
                    if r < EPS {
                        self.pts.truncate(1);
                    } else {
                        let k = self.pts[2].dist(self.pts[0]) / r;
                        self.apply(Op::Xf { xf: Xf::Scale(self.pts[0], k), copy: self.keep_orig, connect: self.connect });
                        self.cancel();
                    }
                }
                Tool::Stretch if n == 2 => {
                    if let Some((lo, hi)) = self.stretch_win {
                        let d = self.constrain(self.pts[1] - self.pts[0]);
                        self.apply(Op::Stretch { lo, hi, d });
                    }
                    self.cancel();
                }
                Tool::Erase => {}
                _ => {}
            }
            return true;
        }
        match t {
            Tool::Offset => {
                if let Some(i) = self.picked {
                    let e = self.doc.ents[i].clone();
                    let nk = match &e.kind {
                        Kind::Line { a, b } => {
                            let n = (*b - *a).perp().norm();
                            let side = (p - *a).dot(n);
                            let sg = if side >= 0.0 { 1.0 } else { -1.0 };
                            let d = self.offset_dist.unwrap_or(side.abs());
                            Some(Kind::Line { a: *a + n * (sg * d), b: *b + n * (sg * d) })
                        }
                        Kind::Circle { c, r } => {
                            let dd = p.dist(*c);
                            let d = self.offset_dist.unwrap_or((dd - *r).abs());
                            let nr = if dd > *r { *r + d } else { *r - d };
                            if nr > EPS { Some(Kind::Circle { c: *c, r: nr }) } else { None }
                        }
                        Kind::Arc { c, r, a0, a1 } => {
                            let dd = p.dist(*c);
                            let d = self.offset_dist.unwrap_or((dd - *r).abs());
                            let nr = if dd > *r { *r + d } else { *r - d };
                            if nr > EPS { Some(Kind::Arc { c: *c, r: nr, a0: *a0, a1: *a1 }) } else { None }
                        }
                        _ => None,
                    };
                    if let Some(k) = nk {
                        self.push_undo();
                        self.doc.ents.push(Ent { layer: e.layer, color: e.color, kind: k, width: e.width });
                    }
                    self.picked = None;
                } else if let Some(i) = self.pick(p, tol) {
                    if matches!(self.doc.ents[i].kind, Kind::Line { .. } | Kind::Circle { .. } | Kind::Arc { .. }) {
                        self.picked = Some(i);
                    } else {
                        self.msg = "Parallelen gibt es für Linien, Kreise und Bögen".into();
                    }
                }
                true
            }
            Tool::Trim | Tool::Extend => {
                let Some(bi) = self.boundary else {
                    self.boundary = self.pick(p, tol);
                    return true;
                };
                let Some(ti) = self.pick(p, tol) else {
                    self.msg = "Nichts gefunden".into();
                    return true;
                };
                if ti == bi {
                    self.msg = "Die Begrenzung selbst kann nicht bearbeitet werden".into();
                    return true;
                }
                let Kind::Line { a, b } = self.doc.ents[ti].kind.clone() else {
                    self.msg = "Stutzen und Verlängern gehen nur bei Linien".into();
                    return true;
                };
                let len = a.dist(b);
                if len < EPS {
                    return true;
                }
                let dir = (b - a) * (1.0 / len);
                let param = |q: V| (q - a).dot(dir); // distance from a along the line
                let hits: Vec<f64> = line_hits(a, b, &self.doc.ents[bi]).iter().map(|q| param(*q)).collect();
                let tc = param(p).clamp(0.0, len);
                let newk: Option<Vec<Kind>> = if self.tool == Tool::Trim {
                    let before = hits.iter().cloned().filter(|t| *t > EPS && *t < tc).fold(None, |m: Option<f64>, t| Some(m.map_or(t, |x| x.max(t))));
                    let after = hits.iter().cloned().filter(|t| *t < len - EPS && *t > tc).fold(None, |m: Option<f64>, t| Some(m.map_or(t, |x| x.min(t))));
                    match (before, after) {
                        (Some(t0), Some(t1)) => Some(vec![Kind::Line { a, b: a + dir * t0 }, Kind::Line { a: a + dir * t1, b }]),
                        (None, Some(t1)) => Some(vec![Kind::Line { a: a + dir * t1, b }]),
                        (Some(t0), None) => Some(vec![Kind::Line { a, b: a + dir * t0 }]),
                        _ => None,
                    }
                } else if tc >= len / 2.0 {
                    hits.iter().cloned().filter(|t| *t > len + EPS).fold(None, |m: Option<f64>, t| Some(m.map_or(t, |x| x.min(t)))).map(|t| vec![Kind::Line { a, b: a + dir * t }])
                } else {
                    hits.iter().cloned().filter(|t| *t < -EPS).fold(None, |m: Option<f64>, t| Some(m.map_or(t, |x| x.max(t)))).map(|t| vec![Kind::Line { a: a + dir * t, b }])
                };
                match newk {
                    Some(ks) => {
                        self.push_undo();
                        let (layer, color, width) = (self.doc.ents[ti].layer, self.doc.ents[ti].color, self.doc.ents[ti].width);
                        self.doc.ents.remove(ti);
                        // keep the index of the boundary valid
                        let new_bi = if bi > ti { bi - 1 } else { bi };
                        for k in ks {
                            self.doc.ents.push(Ent { layer, color, kind: k, width });
                        }
                        self.boundary = Some(new_bi);
                    }
                    None => self.msg = "Kein Schnittpunkt mit der Begrenzung gefunden".into(),
                }
                true
            }
            Tool::LineNorm => {
                if let Some(i) = self.picked {
                    if let Kind::Line { a, b } = self.doc.ents[i].kind.clone() {
                        let d = (b - a).norm();
                        let foot = a + d * (p - a).dot(d);
                        if foot.dist(p) > EPS {
                            self.add_kinds(vec![Kind::Line { a: p, b: foot }]);
                        }
                    }
                    self.picked = None;
                } else if let Some(i) = self.pick(p, tol) {
                    if matches!(self.doc.ents[i].kind, Kind::Line { .. }) {
                        self.picked = Some(i);
                    } else {
                        self.msg = "Lotrechte gibt es nur zu Linien".into();
                    }
                }
                true
            }
            Tool::HatchAuto => {
                if let Some(i) = self.pick(p, tol) {
                    let pts = match &self.doc.ents[i].kind {
                        Kind::Poly { pts, closed: true } => Some(pts.clone()),
                        Kind::Circle { c, r } => {
                            let mut v = arc_points(*c, *r, 0.0, 0.0, 72);
                            v.pop();
                            Some(v)
                        }
                        _ => None,
                    };
                    match pts {
                        Some(pts) => self.add_kinds(vec![Kind::Hatch { pts, angle: self.hatch_angle.to_radians(), dist: self.hatch_dist * self.doc.style.scale }]),
                        None => self.msg = "Das ist keine geschlossene Kontur (Rechteck, geschlossene Polylinie oder Kreis)".into(),
                    }
                }
                true
            }
            _ => false,
        }
    }

    pub fn modify_number(&mut self, x: f64) -> bool {
        let n = self.pts.len();
        match self.tool {
            Tool::Scale if self.sel_done && n == 1 && x > 0.0 => {
                self.apply(Op::Xf { xf: Xf::Scale(self.pts[0], x), copy: self.keep_orig, connect: self.connect });
                self.cancel();
                true
            }
            Tool::Rotate if self.sel_done && n == 1 => {
                self.apply(Op::Xf { xf: Xf::Rot(self.pts[0], x.to_radians()), copy: self.keep_orig, connect: self.connect });
                self.cancel();
                true
            }
            Tool::Offset if x > 0.0 => {
                self.offset_dist = Some(x);
                self.msg = format!("Parallel-Abstand {} – Element anklicken, dann Seite wählen", x);
                true
            }
            Tool::Move | Tool::Copy | Tool::Stretch if self.sel_done && n == 1 => {
                let dir = (self.cursor - self.pts[0]).norm();
                let p = self.pts[0] + dir * x;
                self.modify_click(p)
            }
            _ => false,
        }
    }

    /// Enter / right mouse button; returns true when handled
    pub fn modify_finish(&mut self) -> bool {
        let t = self.tool;
        if t.is_sel_tool() {
            if !self.sel_done && t != Tool::Stretch && !self.sel.is_empty() {
                if t == Tool::Erase {
                    self.erase_selection();
                } else {
                    self.sel_done = true;
                    self.pts.clear();
                }
            } else {
                self.cancel();
            }
            return true;
        }
        if matches!(t, Tool::Offset | Tool::Trim | Tool::Extend) {
            self.cancel();
            return true;
        }
        if t == Tool::None && !self.sel.is_empty() {
            self.sel.clear();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(a: V, b: V) -> Ent {
        Ent { layer: 0, color: None, width: None, kind: Kind::Line { a, b } }
    }

    fn app4() -> App {
        let mut a = App::new(None, None);
        // rectangle from four lines
        a.doc.ents.push(line(v(0.0, 0.0), v(100.0, 0.0)));
        a.doc.ents.push(line(v(100.0, 0.0), v(100.0, 50.0)));
        a.doc.ents.push(line(v(100.0, 50.0), v(0.0, 50.0)));
        a.doc.ents.push(line(v(0.0, 50.0), v(0.0, 0.0)));
        a
    }

    #[test]
    fn move_selected_edge_stretches_connected_lines() {
        let mut a = app4();
        a.tool = Tool::Move;
        a.sel = vec![1];
        a.sel_done = true;
        a.apply(Op::Xf { xf: Xf::Move(v(20.0, 0.0)), copy: false, connect: true });
        let Kind::Line { a: p, b: q } = a.doc.ents[0].kind.clone() else { panic!() };
        assert_eq!((p, q), (v(0.0, 0.0), v(120.0, 0.0)), "bottom line got longer");
        let Kind::Line { a: p, b: q } = a.doc.ents[2].kind.clone() else { panic!() };
        assert_eq!((p, q), (v(120.0, 50.0), v(0.0, 50.0)), "top line got longer");
    }

    #[test]
    fn window_stretch_and_copy() {
        let mut a = app4();
        a.tool = Tool::Stretch;
        a.select_window(v(90.0, -10.0), v(110.0, 60.0));
        assert!(a.sel_done);
        let (lo, hi) = a.stretch_win.unwrap();
        a.apply(Op::Stretch { lo, hi, d: v(-30.0, 0.0) });
        let Kind::Line { b: q, .. } = a.doc.ents[0].kind.clone() else { panic!() };
        assert_eq!(q, v(70.0, 0.0));
        // copy keeps the original
        a.sel = vec![3];
        let n = a.doc.ents.len();
        a.apply(Op::Xf { xf: Xf::Move(v(5.0, 5.0)), copy: true, connect: true });
        assert_eq!(a.doc.ents.len(), n + 1);
    }
}
