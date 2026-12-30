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
    /// Kopien im Abstand `d`; `count` zählt das Original mit
    Array { d: V, count: usize },
}

#[derive(Default)]
pub struct Changes {
    pub replace: Vec<(usize, Ent)>,
    pub add: Vec<Ent>,
}

const EPS: f64 = 1e-6;
/// Toleranz, mit der ein Linienende als an einer Kante anliegend gilt (gerundete Fremddaten)
const TOUCH: f64 = 1e-4;

/// Maßstabsfaktor: „2“, „0,5“, „1:2“, „2:1“, „1/2“ oder „150%“
pub fn parse_factor(s: &str) -> Option<f64> {
    let num = |t: &str| t.trim().replace(',', ".").parse::<f64>().ok();
    let s = s.trim();
    let k = if let Some(p) = s.strip_suffix('%') {
        num(p)? / 100.0
    } else if let Some((a, b)) = s.split_once(':').or_else(|| s.split_once('/')) {
        num(a)? / num(b)?
    } else {
        num(s)?
    };
    (k.is_finite() && k > 0.0).then_some(k)
}

/// Bewegte Kante: alte und neue Lage
struct Edge {
    a: V,
    b: V,
    na: V,
    nb: V,
}

/// Ein Linienende `p`, das mitten auf einer bewegten Kante anliegt, wandert in seiner eigenen Richtung
/// bis zur neuen Lage der Kante: Die Linie wird länger oder kürzer, ihre Richtung bleibt.
fn slide(p: V, dirs: &[V], edges: &[Edge]) -> Option<V> {
    for e in edges.iter().filter(|e| seg_dist(p, e.a, e.b) < TOUCH) {
        let along = e.nb - e.na;
        for d in dirs.iter().filter(|d| d.len() > EPS).map(|d| d.norm()) {
            let det = d.cross(along);
            if det.abs() < 1e-6 * along.len() {
                continue;
            }
            let on_edge = (e.na - p).cross(d) / det;
            if (-EPS..=1.0 + EPS).contains(&on_edge) {
                return Some(p + d * ((e.na - p).cross(along) / det));
            }
        }
    }
    None
}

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
        let text = match t {
            Tool::Move => if n == 0 { "Verschieben: Bezugspunkt wählen".into() } else { "Verschieben: Zielpunkt wählen (oder @dx,dy eintippen)".into() },
            Tool::Copy => if n == 0 { "Kopieren: Bezugspunkt wählen".into() } else { "Kopieren: Zielpunkt wählen (weitere Kopien möglich, Enter/rechte Maustaste = Ende)".into() },
            Tool::Rotate => if n == 0 { "Drehen: Drehpunkt wählen".into() } else { "Drehen: Winkel in Grad eintippen oder Richtung wählen".into() },
            Tool::Mirror => if n == 0 { "Spiegeln: ersten Punkt der Spiegelachse wählen".into() } else { "Spiegeln: zweiten Punkt der Spiegelachse wählen".into() },
            Tool::Scale => match n {
                0 => "Maßstab: Nullpunkt wählen (dieser Punkt bleibt fest, auch x;y eintippbar)".into(),
                1 => "Maßstab: Faktor eintippen (2 / 0,5 / 1:2 / 150%) oder Bezugspunkt wählen".into(),
                _ => "Maßstab: neue Lage des Bezugspunkts wählen".into(),
            },
            Tool::Stretch => if n == 0 { "Strecken: Bezugspunkt wählen".into() } else { "Strecken: Zielpunkt wählen".into() },
            Tool::Offset => if self.picked.is_none() { "Parallel: Linie, Kreis oder Bogen anklicken (Abstand vorher eintippen möglich)".into() } else { "Parallel: Seite bzw. Punkt wählen, durch den die Parallele geht".into() },
            Tool::Trim => if self.boundary.is_none() { "Stutzen: Begrenzung anklicken".into() } else { "Stutzen: Linie, Rechteck, Kreis oder Bogen an dem Teil anklicken, der wegfällt (Enter = Ende)".into() },
            Tool::Extend => if self.boundary.is_none() { "Verlängern: Begrenzung anklicken".into() } else { "Verlängern: Linie oder Bogen nahe dem Ende anklicken, das verlängert wird (Enter = Ende)".into() },
            t if t.is_corner() => {
                let what = match self.corner_how() {
                    crate::corner::How::Corner => "Ecke".to_string(),
                    crate::corner::How::Round(r) => format!("Rundung R{r} (anderen Radius eintippen)"),
                    crate::corner::How::Cut(d) => format!("Fase {d} mm (anderes Maß eintippen)"),
                };
                if self.picked.is_none() { format!("{what}: erste Linie an dem Teil anklicken, der bleibt") } else { format!("{what}: zweite Linie anklicken") }
            }
            Tool::Array => match (n, self.array_total) {
                (0, _) => format!("Reihe mit {} Stück: Bezugspunkt wählen", self.array_count),
                (_, false) => format!("Reihe mit {} Stück: Lage des zweiten Elements wählen oder Abstand eintippen", self.array_count),
                (_, true) => format!("Reihe mit {} Stück: Lage des letzten Elements wählen oder Gesamtlänge eintippen", self.array_count),
            },
            Tool::LineH | Tool::LineV => if n == 0 { format!("{}: Startpunkt wählen", t.label()) } else { format!("{}: Länge/Endpunkt wählen", t.label()) },
            Tool::LineNorm => if self.picked.is_none() { "Lotrechte: Linie anklicken".into() } else { "Lotrechte: Punkt wählen, von dem aus das Lot gefällt wird".into() },
            Tool::HatchAuto => "Schraffur: geschlossene Kontur (Polylinie, Rechteck oder Kreis) anklicken".into(),
            Tool::ZoomWin => if n == 0 { "Zoom: erste Fensterecke wählen".into() } else { "Zoom: gegenüberliegende Fensterecke wählen".into() },
            _ => String::new(),
        };
        // eingeschaltete Optionen anzeigen, damit sie nicht unbemerkt weiterwirken
        let mut notes = vec![];
        if matches!(t, Tool::Move | Tool::Copy | Tool::Stretch | Tool::Array) && self.axis != 0 {
            notes.push(if self.axis == 1 { "nur waagerecht" } else { "nur senkrecht" });
        }
        if matches!(t, Tool::Move | Tool::Rotate | Tool::Mirror | Tool::Scale) && self.keep_orig {
            notes.push("Original bleibt");
        }
        if notes.is_empty() { text } else { format!("{text} [{}]", notes.join(", ")) }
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

    /// Alles Sichtbare außer Hilfslinien wählen
    pub fn select_all(&mut self) {
        if !(self.tool == Tool::None || (self.tool.is_sel_tool() && self.tool != Tool::Stretch && !self.sel_done)) {
            self.set_tool(Tool::None);
        }
        self.sel = (0..self.doc.ents.len()).filter(|i| self.visible(&self.doc.ents[*i]) && !self.doc.is_help(&self.doc.ents[*i])).collect();
        self.msg = self.prompt();
    }

    /// Mitte der gewählten Elemente (Maße zählen nur, wenn nichts anderes gewählt ist)
    pub fn sel_center(&self) -> Option<V> {
        let bounds = |dims: bool| {
            let pts: Vec<V> = self.sel.iter().filter_map(|i| self.doc.ents.get(*i)).filter(|e| dims || !matches!(e.kind, Kind::Dim(_))).flat_map(|e| e.outline()).flatten().collect();
            let first = *pts.first()?;
            let (lo, hi) = pts.iter().fold((first, first), |(lo, hi), p| (v(lo.x.min(p.x), lo.y.min(p.y)), v(hi.x.max(p.x), hi.y.max(p.y))));
            Some(lo.mid(hi))
        };
        bounds(false).or_else(|| bounds(true))
    }

    /// Option „Mitte“: Drehpunkt bzw. Nullpunkt ist die Mitte der Auswahl
    pub fn auto_base(&mut self) {
        if self.base_center && self.sel_done && self.pts.is_empty() && matches!(self.tool, Tool::Rotate | Tool::Scale) {
            self.pts.extend(self.sel_center());
        }
    }

    /// Gewählte Elemente auf den aktuellen Layer legen
    pub fn selection_to_layer(&mut self) {
        if self.sel.is_empty() {
            self.msg = "Zuerst Elemente wählen (AUSWAHL), dann AUF LAYER".into();
            return;
        }
        self.push_undo();
        let layer = self.doc.cur_layer;
        for &i in &self.sel {
            if let Some(e) = self.doc.ents.get_mut(i) {
                e.layer = layer;
            }
        }
        self.msg = format!("{} Element(e) auf Layer „{}“ gelegt", self.sel.len(), self.doc.layers[layer].name);
    }

    /// Gewählte Rechtecke und Polylinien in einzelne Linien auflösen
    pub fn explode_selection(&mut self) {
        let mut idx: Vec<usize> = self.sel.iter().copied().filter(|i| self.doc.ents.get(*i).is_some_and(|e| matches!(e.kind, Kind::Poly { .. }))).collect();
        if idx.is_empty() {
            self.msg = "Zuerst Rechtecke oder Polylinien wählen (AUSWAHL), dann AUFLÖSEN".into();
            return;
        }
        self.push_undo();
        idx.sort_unstable();
        idx.dedup();
        let mut lines = vec![];
        for &i in idx.iter().rev() {
            let e = self.doc.ents.remove(i);
            lines.extend(crate::helpline::segments(&e.kind).into_iter().map(|(a, b)| Ent { kind: Kind::Line { a, b }, ..e.clone() }));
        }
        self.cancel();
        self.tool = Tool::None;
        self.msg = format!("{} Element(e) in {} Linien aufgelöst", idx.len(), lines.len());
        self.doc.ents.extend(lines);
    }

    /// Liegt `p` auf einem gewählten Element?
    pub fn on_selection(&self, p: V, tol: f64) -> bool {
        self.sel.iter().filter_map(|i| self.doc.ents.get(*i)).any(|e| e.dist_to(p) <= tol)
    }

    /// Auswahl mit gedrückter Maustaste verschieben: aufnehmen
    pub fn grab_selection(&mut self, press: V) {
        self.compute_cursor(press);
        self.tool = Tool::Move;
        self.sel_done = true;
        self.pts = vec![self.cursor];
        self.drag_sel = true;
    }

    /// Auswahl absetzen; sie bleibt für weitere Schritte gewählt
    pub fn drop_selection(&mut self) {
        let sel = self.sel.clone();
        if self.pts.len() == 1 && self.constrain(self.cursor - self.pts[0]).len() > EPS {
            self.modify_click(self.cursor);
        }
        self.cancel();
        self.tool = Tool::None;
        self.sel = sel;
        self.msg = self.prompt();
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

    /// Nicht gewählte Elemente nachführen: Punkte, die mit einem bewegten Punkt zusammenfallen, gehen mit;
    /// Enden, die mitten auf einer bewegten Kante anliegen, werden verlängert oder verkürzt.
    /// Maße, deren Messpunkte alle mitgehen, wandern als Ganzes samt Maßlinie (`xf`).
    fn connected(&self, moved: &[(V, V)], edges: &[Edge], xf: Xf, ch: &mut Changes) {
        if moved.is_empty() {
            return;
        }
        let find = |list: &[(V, V)], p: V| list.iter().find(|m| m.0.dist(p) < EPS).map(|m| m.1);
        let mut follow: Vec<(V, V)> = vec![];
        // erst Linien und Linienzüge, danach Maße und Schraffuren, die an deren Punkten hängen
        for second in [false, true] {
            for (j, e) in self.doc.ents.iter().enumerate() {
                let dependent = matches!(e.kind, Kind::Dim(_) | Kind::Hatch { .. });
                if dependent != second || !e.connectable() || self.sel.contains(&j) || !self.visible(e) || self.doc.is_help(e) {
                    continue;
                }
                let vs = e.vertices();
                let n = vs.len();
                let mut e2 = e.clone();
                let mut changed = false;
                for (k, p) in vs.iter().enumerate() {
                    let dirs: Vec<V> = match &e.kind {
                        Kind::Line { .. } => vec![vs[1 - k] - *p],
                        Kind::Poly { closed, .. } => {
                            let prev = (k > 0 || *closed).then(|| vs[(k + n - 1) % n] - *p);
                            let next = (k + 1 < n || *closed).then(|| vs[(k + 1) % n] - *p);
                            prev.into_iter().chain(next).collect()
                        }
                        Kind::Dim(Dim { kind: DimKind::Linear { angle, .. }, .. }) if k < 2 => vec![V::from_angle(*angle)],
                        _ => vec![],
                    };
                    let to = find(moved, *p).or_else(|| if second { find(&follow, *p) } else { None }).or_else(|| {
                        let to = slide(*p, &dirs, edges)?;
                        if !second {
                            follow.push((*p, to));
                        }
                        Some(to)
                    });
                    if let Some(to) = to.filter(|to| to.dist(*p) > 1e-9) {
                        e2.set_vertex(k, to);
                        changed = true;
                    }
                }
                if let (true, Kind::Dim(d)) = (changed, &e.kind) {
                    let count = d.defining_points().len() - 1; // ohne die Lage der Maßlinie
                    let (old, new) = (&vs[..count], e2.vertices());
                    let shift = new[0] - old[0];
                    let goes = |p: V| find(moved, p).is_some() || edges.iter().any(|e| seg_dist(p, e.a, e.b) < TOUCH);
                    // Winkelmaß: Scheitel und ein Schenkel gehen mit, der andere Punkt hängt an nichts Stehendem
                    let held = |p: V| self.doc.ents.iter().enumerate().any(|(i, o)| i != j && !self.sel.contains(&i) && !matches!(o.kind, Kind::Dim(_) | Kind::Hatch { .. }) && o.vertices().iter().any(|q| q.dist(p) < EPS));
                    let angle = matches!(d.kind, DimKind::Angle { .. }) && goes(old[0]) && (goes(old[1]) || goes(old[2])) && old[1..].iter().all(|p| goes(*p) || !held(*p));
                    let whole = if angle || old.iter().all(|p| find(moved, *p).is_some()) {
                        Some(xf)
                    } else {
                        (shift.len() > EPS && old.iter().zip(&new).all(|(p, q)| (*q - *p).dist(shift) < EPS)).then_some(Xf::Move(shift))
                    };
                    if let Some(xf) = whole {
                        e2 = e.clone();
                        e2.transform(xf);
                    }
                }
                if changed {
                    ch.replace.push((j, e2));
                }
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
                    let mut edges = vec![];
                    for &i in &self.sel {
                        let mut e = self.doc.ents[i].clone();
                        if !self.doc.is_help(&e) {
                            moved.extend(e.vertices().into_iter().map(|p| (p, xf.pt(p))));
                            edges.extend(crate::helpline::segments(&e.kind).into_iter().filter(|(a, b)| a.dist(*b) > EPS).map(|(a, b)| Edge { a, b, na: xf.pt(a), nb: xf.pt(b) }));
                        }
                        e.transform(*xf);
                        ch.replace.push((i, e));
                    }
                    if *connect {
                        self.connected(&moved, &edges, *xf, &mut ch);
                    }
                }
            }
            Op::Array { d, count } => {
                for n in 1..*count {
                    for &i in &self.sel {
                        let mut e = self.doc.ents[i].clone();
                        e.transform(Xf::Move(*d * n as f64));
                        ch.add.push(e);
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
                            moved.push((*p, *p + *d));
                            changed = true;
                        }
                    }
                    if changed {
                        ch.replace.push((i, e));
                    }
                }
                // elements outside the window that touch a moved point follow as well
                let mut extra = Changes::default();
                self.connected(&moved, &[], Xf::Move(*d), &mut extra);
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

    /// Reihe vom Bezugspunkt zum Punkt `p`
    fn array_op(&self, p: V) -> Op {
        let d = self.constrain(p - self.pts[0]);
        let count = self.array_count.max(2);
        Op::Array { d: if self.array_total { d * (1.0 / (count - 1) as f64) } else { d }, count }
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
            Tool::Array if n == 1 => Some(self.array_op(c)),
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
                Tool::Array if n == 2 => {
                    if self.constrain(p - self.pts[0]).len() < EPS {
                        self.pts.pop();
                    } else {
                        self.apply(self.array_op(p));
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
                self.trim_click(self.raw_cursor, tol);
                true
            }
            t if t.is_corner() => {
                self.corner_click(self.raw_cursor, tol);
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
            Tool::Fillet if x > 0.0 => {
                self.fillet_radius = x;
                true
            }
            Tool::Chamfer if x > 0.0 => {
                self.chamfer = x;
                true
            }
            Tool::Offset if x > 0.0 => {
                self.offset_dist = Some(x);
                self.msg = format!("Parallel-Abstand {} – Element anklicken, dann Seite wählen", x);
                true
            }
            Tool::Move | Tool::Copy | Tool::Stretch | Tool::Array if self.sel_done && n == 1 => {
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
                    self.auto_base();
                }
            } else {
                self.cancel();
            }
            return true;
        }
        if matches!(t, Tool::Offset | Tool::Trim | Tool::Extend) || t.is_corner() {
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
    fn lines_touching_a_moved_edge_get_longer_in_their_own_direction() {
        let mut a = App::new(None, None);
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| Ent { layer: 0, color: None, width: None, kind: Kind::Poly { pts: vec![v(x0, y0), v(x1, y0), v(x1, y1), v(x0, y1)], closed: true } };
        // Seitenwand, anliegender Boden als Rechteck, eine anliegende Linie und das Maß des Bodens
        a.doc.ents = vec![rect(500.0, 0.0, 519.0, 700.0), rect(0.0, 300.0, 500.0, 319.0), line(v(0.0, 100.0), v(500.0, 100.0))];
        let kind = DimKind::Linear { p1: v(0.0, 300.0), p2: v(500.0, 300.0), q: v(0.0, 250.0), angle: 0.0 };
        a.doc.ents.push(Ent { layer: 0, color: None, width: None, kind: Kind::Dim(Dim { kind, text: None, style: DimStyle::default(), text_at: None }) });
        a.sel = vec![0];
        a.apply(Op::Xf { xf: Xf::Move(v(80.0, 20.0)), copy: false, connect: true });
        assert_eq!(a.doc.ents[1].vertices(), vec![v(0.0, 300.0), v(580.0, 300.0), v(580.0, 319.0), v(0.0, 319.0)]);
        assert_eq!(a.doc.ents[2].vertices(), vec![v(0.0, 100.0), v(580.0, 100.0)]);
        let Kind::Dim(d) = &a.doc.ents[3].kind else { panic!() };
        assert_eq!(d.value(), 580.0);
        // sind beide Messpunkte dabei, geht das ganze Maß samt Maßlinie mit
        a.sel = vec![1];
        a.apply(Op::Xf { xf: Xf::Move(v(0.0, 40.0)), copy: false, connect: true });
        assert_eq!(a.doc.ents[3].vertices(), vec![v(0.0, 340.0), v(580.0, 340.0), v(0.0, 290.0)]);
        a.sel = vec![0];
        // ohne „Anschluss“ bleibt der Rest stehen
        a.apply(Op::Xf { xf: Xf::Move(v(-80.0, 0.0)), copy: false, connect: false });
        assert_eq!(a.doc.ents[2].vertices()[1], v(580.0, 100.0));
    }

    #[test]
    fn selection_is_scaled_about_a_chosen_origin() {
        let mut a = app4();
        a.select_all();
        a.set_tool(Tool::Scale);
        a.exec_cmd("100;0");
        a.exec_cmd("1:2");
        assert_eq!(a.doc.ents[0].vertices(), vec![v(50.0, 0.0), v(100.0, 0.0)]);
        // Dezimalkomma ist hier eine Zahl, kein Punkt; Nullpunkt = Mitte der Auswahl
        a.select_all();
        a.base_center = true;
        a.set_tool(Tool::Scale);
        a.exec_cmd("0,5");
        assert_eq!(a.doc.ents[0].vertices(), vec![v(62.5, 6.25), v(87.5, 6.25)]);
        assert_eq!((parse_factor("150%"), parse_factor("2:1"), parse_factor("1:0"), parse_factor("0")), (Some(1.5), Some(2.0), None, None));
    }

    #[test]
    fn selection_is_dragged_exploded_and_put_on_a_layer() {
        let mut a = App::new(None, None);
        a.view.s = 1.0;
        a.snap_obj = false;
        a.doc.ents = vec![Ent { layer: 0, color: None, width: None, kind: Kind::Poly { pts: vec![v(0.0, 0.0), v(100.0, 0.0), v(100.0, 50.0), v(0.0, 50.0)], closed: true } }, line(v(300.0, 0.0), v(300.0, 50.0))];
        a.sel = vec![0, 1];
        assert!(a.on_selection(v(50.0, 1.0), 8.0));
        a.grab_selection(v(50.0, 0.0));
        a.compute_cursor(v(60.0, 5.0));
        a.drop_selection();
        assert_eq!((a.tool, a.sel.len(), a.doc.ents[1].vertices()[0]), (Tool::None, 2, v(310.0, 5.0)));
        a.doc.cur_layer = a.doc.layer_index("Korpus");
        a.selection_to_layer();
        a.explode_selection();
        assert_eq!(a.doc.ents.len(), 5);
        assert!(a.doc.ents.iter().all(|e| matches!(e.kind, Kind::Line { .. }) && e.layer == a.doc.cur_layer));
    }

    #[test]
    fn every_menu_cell_does_something_once() {
        use crate::menu::{main_menu, sub_menu, Act, Row, Style};
        for id in [MenuId::Erstell, MenuId::Bemassen, MenuId::Schraffur, MenuId::Text, MenuId::Datei, MenuId::Aendern, MenuId::Hilf] {
            let mut cells = main_menu();
            for row in sub_menu(id).1.into_iter().chain(crate::menu::window_menu()) {
                if let Row::Two(a, b) = row {
                    cells.extend([a, b]);
                }
            }
            cells.retain(|c| c.style != Style::Empty);
            for (i, c) in cells.iter().enumerate() {
                assert!(c.act != Act::None, "{} ist nicht belegt", c.label);
                assert!(c.act == Act::Center || cells[..i].iter().all(|d| d.act != c.act), "{} ist doppelt", c.label);
            }
        }
    }

    #[test]
    fn an_angle_dimension_moves_with_its_corner() {
        let mut a = app4();
        let kind = DimKind::Angle { vtx: v(0.0, 0.0), p1: v(40.0, 0.0), p2: v(30.0, 30.0), q: v(30.0, 8.0) };
        a.doc.ents.push(Ent { layer: 0, color: None, width: None, kind: Kind::Dim(Dim { kind, text: None, style: DimStyle::default(), text_at: None }) });
        a.sel = vec![0, 1, 2, 3];
        a.apply(Op::Xf { xf: Xf::Move(v(10.0, 5.0)), copy: false, connect: true });
        assert_eq!(a.doc.ents[4].vertices(), vec![v(10.0, 5.0), v(50.0, 5.0), v(40.0, 35.0), v(40.0, 13.0)]);
    }

    #[test]
    fn a_row_of_holes_by_pitch_and_by_total_length() {
        let mut a = App::new(None, None);
        let hole = Ent { layer: 0, color: None, width: None, kind: Kind::Circle { c: v(37.0, 64.0), r: 2.5 } };
        for (total, typed) in [(false, "32"), (true, "128")] {
            a.doc.ents = vec![hole.clone()];
            a.array_total = total;
            a.sel = vec![0];
            a.set_tool(Tool::Array);
            a.exec_cmd("37;64");
            a.cursor = v(37.0, 500.0);
            a.exec_cmd(typed);
            assert_eq!(a.doc.ents.len(), 5);
            assert!(a.doc.ents[4].vertices()[0].dist(v(37.0, 192.0)) < 1e-9);
        }
        a.do_undo();
        assert_eq!(a.doc.ents.len(), 1);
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
