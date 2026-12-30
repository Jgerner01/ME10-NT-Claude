use crate::app::*;
use crate::geom::*;
use crate::model::*;
use eframe::egui::{self, pos2, vec2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke};
use crate::frame::{self, Prim};
use eframe::egui::FontFamily;
use std::f64::consts::PI;

impl App {
    fn dash_world(&self, pts: &[V], closed: bool, pat: &[f64]) -> Vec<[V; 2]> {
        let mut out = vec![];
        let n = pts.len();
        let total_segs = if closed { n } else { n.saturating_sub(1) };
        let mut idx = 0usize;
        let mut remain = pat[0];
        let mut on = true;
        for i in 0..total_segs {
            let a = pts[i];
            let b = pts[(i + 1) % n];
            let len = a.dist(b);
            if len < 1e-12 {
                continue;
            }
            let dir = (b - a) * (1.0 / len);
            let mut pos = 0.0;
            while pos < len {
                let step = remain.min(len - pos);
                if on {
                    out.push([a + dir * pos, a + dir * (pos + step)]);
                }
                pos += step;
                remain -= step;
                if remain <= 1e-12 {
                    idx = (idx + 1) % pat.len();
                    on = idx % 2 == 0;
                    remain = pat[idx];
                }
                if out.len() > 30000 {
                    return out;
                }
            }
        }
        out
    }

    pub fn draw_path(&self, painter: &egui::Painter, rect: Rect, pts: &[V], closed: bool, lt: LType, color: Color32, width: f32) {
        if pts.len() < 2 {
            return;
        }
        let pat: Vec<f64> = lt.pattern().iter().map(|x| x * self.doc.style.scale).collect();
        let solid = pat.is_empty() || pat.iter().cloned().fold(f64::MAX, f64::min) * self.view.s < 1.2;
        let stroke = Stroke::new(width, color);
        if solid {
            let mut sp: Vec<Pos2> = pts.iter().map(|p| self.view.w2s(rect, *p)).collect();
            if closed {
                sp.push(sp[0]);
            }
            painter.add(Shape::line(sp, stroke));
        } else {
            for s in self.dash_world(pts, closed, &pat) {
                painter.line_segment([self.view.w2s(rect, s[0]), self.view.w2s(rect, s[1])], stroke);
            }
        }
    }

    /// Hilfslinien: Strichmuster in Bildschirmpunkten, damit es bei jeder Vergrößerung gleich aussieht.
    fn draw_help(&self, painter: &egui::Painter, rect: Rect, e: &Ent, color: Color32, width: f32) {
        let lt = self.ent_color(e).1;
        let factor = self.prefs.help_dash.clamp(0.5, 6.0);
        let pat: Vec<f64> = lt.pattern().iter().enumerate().map(|(i, x)| if i % 2 == 0 { (x * factor).max(width as f64) } else { x * factor } / self.view.s).collect();
        let (pts, closed) = match &e.kind {
            Kind::Line { a, b } => {
                let (lo, hi) = (self.view.s2w(rect, rect.left_bottom()), self.view.s2w(rect, rect.right_top()));
                let Some((mut from, to)) = crate::helpline::clip(*a, *b, lo, hi) else { return };
                if !pat.is_empty() {
                    // Muster am Linienanfang ausrichten, sonst wandert es beim Verschieben der Ansicht
                    let dir = (*b - *a).norm();
                    from = from - dir * (from - *a).dot(dir).rem_euclid(pat.iter().sum());
                }
                (vec![from, to], false)
            }
            Kind::Circle { c, r } => {
                let mut p = self.arc_path(*c, *r, 0.0, 0.0);
                p.pop();
                (p, true)
            }
            _ => return self.draw_ent(painter, rect, e, color, lt, width),
        };
        let stroke = Stroke::new(width, color);
        if pat.is_empty() {
            self.draw_path(painter, rect, &pts, closed, LType::Solid, color, width);
        } else {
            for s in self.dash_world(&pts, closed, &pat) {
                painter.line_segment([self.view.w2s(rect, s[0]), self.view.w2s(rect, s[1])], stroke);
            }
        }
    }

    fn arc_path(&self, c: V, r: f64, a0: f64, a1: f64) -> Vec<V> {
        let sweep = {
            let s = norm_ang(a1 - a0);
            if s < 1e-12 { 2.0 * PI } else { s }
        };
        let px = (r * self.view.s).max(1.0);
        let n = ((px.sqrt() * sweep * 1.6) as usize).clamp(8, 400);
        arc_points(c, r, a0, a1, n)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_text(&self, painter: &egui::Painter, rect: Rect, p: V, h: f64, rot: f64, s: &str, align: Align, color: Color32) {
        let cap = if self.font_family == FontFamily::Proportional { 0.72 } else { self.font.cap };
        let px = (h * self.view.s / cap) as f32;
        if !(3.5..=700.0).contains(&px) {
            if px < 3.5 {
                let a = self.view.w2s(rect, p);
                let b = self.view.w2s(rect, p + V::from_angle(rot) * (h * 0.6 * s.chars().count() as f64));
                painter.line_segment([a, b], Stroke::new(1.0, color.gamma_multiply(0.6)));
            }
            return;
        }
        for (i, line) in s.split('\n').enumerate() {
            let pl = p - V::from_angle(rot + PI / 2.0) * (1.5 * h * i as f64);
            let galley = painter.layout_no_wrap(line.to_string(), FontId::new(px, self.font_family.clone()), color);
            let size = galley.size();
            let ax = match align {
                Align::Left => 0.0,
                Align::Center => size.x / 2.0,
                Align::Right => size.x,
            };
            let ay = size.y * if self.font_family == FontFamily::Proportional { 0.80 } else { self.font.ascent as f32 / (self.font.ascent - self.font.descent).max(1) as f32 };
            let ang = -rot as f32;
            let (sn, cs) = ang.sin_cos();
            let off = vec2(ax * cs - ay * sn, ax * sn + ay * cs);
            let sp = self.view.w2s(rect, pl) - off;
            painter.add(egui::epaint::TextShape::new(sp, galley, color).with_angle(ang));
        }
    }

    /// Blattkante, Rahmen und Beschriftungsfeld
    fn draw_sheet(&self, painter: &egui::Painter, rect: Rect) {
        let (a, b) = crate::scale::sheet_rect(&self.doc);
        let sheet = Rect::from_two_pos(self.view.w2s(rect, a), self.view.w2s(rect, b));
        painter.rect_stroke(sheet, 0.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Middle);
        let n = self.doc.style.scale;
        let at = |p: V| self.doc.origin + p * n;
        let color = Color32::from_gray(185);
        for prim in frame::auto_layout(&self.doc, &self.prefs, &self.font, self.file.as_deref()) {
            match prim {
                Prim::Line { a, b, width } => {
                    let px = ((width * n * self.view.s) as f32).max(1.0);
                    painter.line_segment([self.view.w2s(rect, at(a)), self.view.w2s(rect, at(b))], Stroke::new(px, color));
                }
                Prim::Text { p, h, s, align } => self.draw_text(painter, rect, at(p), h * n, 0.0, &s, align, color),
            }
        }
    }

    /// „Blatt verschieben“: Rahmen mit der linken Maustaste ziehen, die Zeichnung bleibt liegen.
    fn drag_sheet(&mut self, ui: &egui::Ui, resp: &egui::Response) {
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            self.push_undo();
        }
        if resp.dragged_by(egui::PointerButton::Primary) {
            let d = resp.drag_delta();
            let origin = self.doc.origin + v(d.x as f64 / self.view.s, -(d.y as f64) / self.view.s);
            self.doc.move_sheet(origin, 1.0);
        }
        if resp.clicked_by(egui::PointerButton::Primary) {
            // linke untere Blattecke auf den (gefangenen) Punkt setzen
            self.push_undo();
            self.doc.move_sheet(self.cursor, 1.0);
        }
        if resp.clicked_by(egui::PointerButton::Secondary) || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.move_sheet = false;
        }
    }

    pub fn draw_ent(&self, painter: &egui::Painter, rect: Rect, e: &Ent, color: Color32, lt: LType, width: f32) {
        match &e.kind {
            Kind::Line { a, b } => {
                let (lo, hi) = (self.view.s2w(rect, rect.left_bottom()), self.view.s2w(rect, rect.right_top()));
                if let Some((a, b)) = crate::helpline::clip(*a, *b, lo, hi) {
                    self.draw_path(painter, rect, &[a, b], false, lt, color, width);
                }
            }
            Kind::Circle { c, r } => {
                let pts = self.arc_path(*c, *r, 0.0, 0.0);
                self.draw_path(painter, rect, &pts[..pts.len() - 1], true, lt, color, width);
            }
            Kind::Arc { c, r, a0, a1 } => {
                let pts = self.arc_path(*c, *r, *a0, *a1);
                self.draw_path(painter, rect, &pts, false, lt, color, width);
            }
            Kind::Poly { pts, closed } => self.draw_path(painter, rect, pts, *closed, lt, color, width),
            Kind::Text { p, h, rot, s } => self.draw_text(painter, rect, *p, *h, *rot, s, Align::Left, color),
            Kind::Hatch { pts, angle, dist } => {
                for (a, b) in hatch_lines(pts, *angle, *dist) {
                    painter.line_segment([self.view.w2s(rect, a), self.view.w2s(rect, b)], Stroke::new(width.min(1.0), color));
                }
                self.draw_path(painter, rect, pts, true, LType::Solid, color.gamma_multiply(0.6), width.min(1.0));
            }
            Kind::Dim(d) => {
                let g = d.geometry();
                for (a, b) in &g.lines {
                    self.draw_path(painter, rect, &[*a, *b], false, LType::Solid, color, width);
                }
                for (c, r, a0, a1) in &g.arcs {
                    let pts = self.arc_path(*c, *r, *a0, *a1);
                    self.draw_path(painter, rect, &pts, false, LType::Solid, color, width);
                }
                for t in &g.arrows {
                    let sp: Vec<Pos2> = t.iter().map(|p| self.view.w2s(rect, *p)).collect();
                    if g.filled {
                        painter.add(Shape::convex_polygon(sp, color, Stroke::new(0.5, color)));
                    } else {
                        painter.add(Shape::closed_line(sp, Stroke::new(width, color)));
                    }
                }
                for t in &g.texts {
                    self.draw_text(painter, rect, t.p, t.h, t.rot, &t.s, t.align, color);
                }
            }
        }
    }

    fn ent_color(&self, e: &Ent) -> (Color32, LType) {
        let l = &self.doc.layers[e.layer.min(self.doc.layers.len() - 1)];
        (aci(e.color.unwrap_or(l.color)), l.ltype)
    }

    pub(crate) fn compute_cursor(&mut self, raw: V) {
        let tol = self.prefs.snap_radius.clamp(2.0, 50.0) / self.view.s;
        let mut p = raw;
        self.snap_mark = None;
        self.snap_on_line = false;
        if self.snap_obj {
            let mut best: Option<(V, f64)> = None;
            for e in &self.doc.ents {
                if !self.doc.layers[e.layer.min(self.doc.layers.len() - 1)].visible {
                    continue;
                }
                for sp in e.snap_points() {
                    let d = sp.dist(raw);
                    if d <= tol && best.map_or(true, |b| d < b.1) {
                        best = Some((sp, d));
                    }
                }
            }
            // Schnittpunkte: mit Linienfang alle, sonst nur die mit Hilfslinien und Hilfskreisen
            let near: Vec<&Ent> = self.doc.ents.iter().filter(|e| self.doc.layers.get(e.layer).is_some_and(|l| l.visible) && e.dist_to(raw) <= tol).collect();
            for (i, e) in near.iter().enumerate() {
                for f in near[i + 1..].iter().filter(|f| self.snap_line || self.doc.is_help(e) || self.doc.is_help(f)) {
                    for sp in crate::helpline::crossings(e, f) {
                        let d = sp.dist(raw);
                        if d <= tol && best.map_or(true, |b| d <= b.1) {
                            best = Some((sp, d));
                        }
                    }
                }
            }
            if let Some((sp, _)) = best {
                p = sp;
                self.snap_mark = Some(sp);
            } else if self.snap_line {
                if let Some(sp) = self.line_snap(raw, tol) {
                    p = sp;
                    self.snap_mark = Some(sp);
                    self.snap_on_line = true;
                }
            }
        }
        if self.snap_mark.is_none() {
            if self.snap_grid {
                let g = self.grid_step;
                p = v((p.x / g).round() * g, (p.y / g).round() * g);
            }
            if self.ortho {
                if let Some(l) = self.pts.last() {
                    let d = p - *l;
                    p = if d.x.abs() >= d.y.abs() { v(p.x, l.y) } else { v(l.x, p.y) };
                }
            }
        }
        self.cursor = p;
    }

    /// Punkt auf der nächstgelegenen Linie im Fangbereich. Mit Ortho ist es der Punkt, an dem
    /// die waagerechte bzw. senkrechte Richtung vom letzten Punkt aus diese Linie trifft.
    fn line_snap(&self, raw: V, tol: f64) -> Option<V> {
        let (a, b) = self
            .doc
            .ents
            .iter()
            .filter(|e| self.doc.layers.get(e.layer).is_some_and(|l| l.visible))
            .flat_map(|e| crate::helpline::segments(&e.kind))
            .map(|(a, b)| ((a, b), seg_dist(raw, a, b)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        let ab = b - a;
        let l2 = ab.dot(ab);
        if l2 < 1e-18 {
            return None;
        }
        if let (true, Some(&last)) = (self.ortho, self.pts.last()) {
            let d = raw - last;
            let flat = d.x.abs() >= d.y.abs();
            let (rise, gap) = if flat { (ab.y, last.y - a.y) } else { (ab.x, last.x - a.x) };
            if rise.abs() < 1e-9 {
                return None;
            }
            let t = gap / rise;
            let hit = a + ab * t;
            return ((-1e-9..=1.0 + 1e-9).contains(&t) && hit.dist(raw) <= 3.0 * tol).then_some(hit);
        }
        Some(a + ab * ((raw - a).dot(ab) / l2).clamp(0.0, 1.0))
    }

    fn draw_grid(&self, painter: &egui::Painter, rect: Rect) {
        let mut step = self.grid_step.max(1e-6);
        while step * self.view.s < 9.0 {
            step *= 5.0;
        }
        let tl = self.view.s2w(rect, rect.left_top());
        let br = self.view.s2w(rect, rect.right_bottom());
        let nx = ((br.x - tl.x) / step) as i64 + 2;
        let ny = ((tl.y - br.y) / step) as i64 + 2;
        if nx * ny < 40000 {
            let x0 = (tl.x / step).floor() * step;
            let y0 = (br.y / step).floor() * step;
            let col = Color32::from_gray(70);
            for i in 0..=nx {
                for j in 0..=ny {
                    let p = self.view.w2s(rect, v(x0 + i as f64 * step, y0 + j as f64 * step));
                    painter.rect_filled(Rect::from_center_size(p, vec2(1.5, 1.5)), 0.0, col);
                }
            }
        }
        let o = self.view.w2s(rect, v(0.0, 0.0));
        painter.line_segment([pos2(o.x - 12.0, o.y), pos2(o.x + 12.0, o.y)], Stroke::new(1.0, Color32::from_rgb(120, 60, 60)));
        painter.line_segment([pos2(o.x, o.y - 12.0), pos2(o.x, o.y + 12.0)], Stroke::new(1.0, Color32::from_rgb(60, 120, 60)));
    }

    fn draw_preview(&self, painter: &egui::Painter, rect: Rect) {
        let prev_col = Color32::from_rgb(255, 255, 120);
        let tool = self.tool;
        let mut pp = self.pts.clone();
        let tmp = |k: Kind| Ent { width: None, layer: 0, color: None, kind: k };
        let solid = LType::Solid;
        if tool.is_help() {
            for k in self.help_kinds(self.cursor) {
                self.draw_ent(painter, rect, &tmp(k), prev_col, solid, 1.0);
            }
            if let (Tool::HelpPar, [a, b]) = (tool, &self.pts[..]) {
                painter.line_segment([self.view.w2s(rect, *a), self.view.w2s(rect, *b)], Stroke::new(2.0, Color32::from_rgb(255, 160, 40)));
            }
        } else if matches!(tool, Tool::Poly | Tool::Hatch) && !pp.is_empty() {
            let mut path = pp.clone();
            path.push(self.cursor);
            self.draw_path(painter, rect, &path, tool == Tool::Hatch, solid, prev_col, 1.0);
        } else if tool.is_sel_tool() || matches!(tool, Tool::Scale) {
            if let Some(op) = self.preview_op() {
                let ch = self.changes(&op);
                for (_, e) in &ch.replace {
                    self.draw_ent(painter, rect, e, prev_col, solid, 1.0);
                }
                for e in &ch.add {
                    self.draw_ent(painter, rect, e, prev_col, solid, 1.0);
                }
                if let Some(a) = self.pts.first() {
                    painter.line_segment([self.view.w2s(rect, *a), self.view.w2s(rect, self.cursor)], Stroke::new(1.0, Color32::from_gray(110)));
                }
            }
        } else if tool == Tool::DimChain {
            if let Some((angle, q)) = self.chain {
                if let Some(last) = self.pts.last() {
                    let k = Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: *last, p2: self.cursor, q, angle }, text: None, style: self.doc.style.clone() });
                    self.draw_ent(painter, rect, &tmp(k), prev_col, solid, 1.0);
                }
            } else if !pp.is_empty() {
                pp.push(self.cursor);
                if pp.len() == 2 {
                    self.draw_path(painter, rect, &pp, false, solid, prev_col, 1.0);
                } else if pp.len() >= 3 {
                    let d = pp[1] - pp[0];
                    let angle = self.chain_angle(d);
                    let k = Kind::Dim(Dim { text_at: None, kind: DimKind::Linear { p1: pp[0], p2: pp[1], q: pp[2], angle }, text: None, style: self.doc.style.clone() });
                    self.draw_ent(painter, rect, &tmp(k), prev_col, solid, 1.0);
                }
            }
        } else if !pp.is_empty() || (matches!(tool, Tool::DimRad | Tool::DimDia) && self.dim_circ.is_some()) {
            pp.push(self.cursor);
            if let Some(ks) = self.build(tool, &pp) {
                for k in ks {
                    self.draw_ent(painter, rect, &tmp(k), prev_col, solid, 1.0);
                }
            } else if pp.len() >= 2 {
                let seg = [pp[0], pp[1]];
                self.draw_path(painter, rect, &seg, false, solid, Color32::from_gray(140), 1.0);
            }
        }
    }

    /// Auswahlfenster fortführen; liefert die Ecken, sobald es fertig ist. Mit gedrückter Umschalttaste
    /// bleibt es stehen, auch wenn die Maustaste losgelassen wird. Danach hängt der Endpunkt wieder an
    /// der Maus. `set`: Klick auf der Zeichenfläche.
    fn window_step(&mut self, mouse: Option<V>, down: bool, shift: bool, set: bool) -> Option<(V, V)> {
        if shift {
            self.win_free |= !down;
            return None;
        }
        self.win_now = mouse.or(self.win_now);
        let done = if self.win_free { set } else { !down };
        if !done {
            return None;
        }
        self.win_free = false;
        self.win_start.take().zip(self.win_now.take())
    }

    pub fn canvas(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        self.canvas_size = Some(avail);
        let (resp, painter) = ui.allocate_painter(avail, Sense::click_and_drag());
        let rect = resp.rect;
        if self.fit_pending && rect.width() > 50.0 {
            self.fit_pending = false;
            self.zoom_fit();
        }
        painter.rect_filled(rect, 0.0, Color32::BLACK);
        let painter = painter.with_clip_rect(rect);

        if resp.hovered() {
            // mit Umschalt liefert das Mausrad waagerechte Werte; gezoomt wird trotzdem
            let scroll = ui.input(|i| i.smooth_scroll_delta.y + if i.modifiers.shift { i.smooth_scroll_delta.x } else { 0.0 });
            if self.held.is_some() {
                self.scale_held(ui);
            } else if scroll != 0.0 {
                if let Some(h) = resp.hover_pos() {
                    let before = self.view.s2w(rect, h);
                    self.zoom_by((scroll as f64 * 0.002).exp());
                    let after = self.view.s2w(rect, h);
                    self.view.c = self.view.c + (before - after);
                }
            }
        }
        if resp.dragged_by(egui::PointerButton::Middle) {
            let d = resp.drag_delta();
            self.view.c = self.view.c - v(d.x as f64 / self.view.s, -(d.y as f64) / self.view.s);
        }
        if let Some(h) = resp.hover_pos() {
            let raw = self.view.s2w(rect, h);
            self.raw_cursor = raw;
            self.compute_cursor(raw);
        }

        if self.show_grid {
            self.draw_grid(&painter, rect);
        }
        if self.show_sheet {
            self.draw_sheet(&painter, rect);
        }

        let selecting = self.tool == Tool::None || (self.tool.is_sel_tool() && !self.sel_done);
        let hover_pick = if (self.tool.needs_pick() && (self.picked.is_none() || self.tool.is_corner()) && self.dim_circ.is_none()) || (selecting && self.win_start.is_none()) {
            resp.hover_pos().and_then(|h| self.pick(self.view.s2w(rect, h), 8.0 / self.view.s))
        } else {
            None
        };
        for (i, e) in self.doc.ents.iter().enumerate() {
            if self.held.as_ref().is_some_and(|h| h.index == i) {
                continue;
            }
            if !self.doc.layers[e.layer.min(self.doc.layers.len() - 1)].visible {
                continue;
            }
            let (mut col, lt) = self.ent_color(e);
            let help = self.doc.is_help(e);
            let mut w = e.width.map_or(1.0, |w| ((w * self.doc.style.scale * self.view.s) as f32).max(1.0));
            if help {
                w = self.prefs.help_width.clamp(0.5, 6.0) as f32;
            }
            if Some(i) == self.picked || Some(i) == hover_pick || Some(i) == self.boundary || self.sel.contains(&i) {
                col = Color32::from_rgb(255, 160, 40);
                w = w.max(2.0);
            }
            if help {
                self.draw_help(&painter, rect, e, col, w);
            } else {
                self.draw_ent(&painter, rect, e, col, lt, w);
            }
        }

        self.draw_zero(&painter, rect);
        if let Some(kind) = self.held_at(self.raw_cursor) {
            self.draw_ent(&painter, rect, &Ent { width: None, layer: 0, color: None, kind }, Color32::from_rgb(255, 160, 40), LType::Solid, 1.0);
            self.snap_mark = None;
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        }
        // Texte und Maßtexte lassen sich ohne Werkzeug oder mit dem Text-Werkzeug ziehen
        let movable = matches!(self.tool, Tool::None | Tool::Text) && self.pending_text.is_none() && !self.move_sheet && self.win_start.is_none();
        if movable && self.held.is_none() && resp.hovered() && self.pick_text(self.raw_cursor).is_some() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }

        // anklickbare Felder des Beschriftungsfeldes hervorheben
        let field = resp.hover_pos().and_then(|h| self.field_at(self.view.s2w(rect, h)));
        if let Some((_, a, b)) = field {
            let r = Rect::from_two_pos(self.view.w2s(rect, a), self.view.w2s(rect, b));
            painter.rect_stroke(r, 0.0, Stroke::new(1.5, Color32::from_rgb(255, 160, 40)), egui::StrokeKind::Inside);
            ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
        }

        if self.tool != Tool::None && resp.hovered() {
            self.draw_preview(&painter, rect);
        }

        if resp.hover_pos().is_some() {
            let cs = self.view.w2s(rect, self.cursor);
            if let Some(m) = self.snap_mark {
                let sp = self.view.w2s(rect, m);
                let mark = Stroke::new(1.5, Color32::from_rgb(255, 200, 0));
                if self.snap_on_line {
                    // Kreuz: auf der Linie gefangen; Quadrat: ausgezeichneter Punkt
                    painter.line_segment([sp + vec2(-5.0, -5.0), sp + vec2(5.0, 5.0)], mark);
                    painter.line_segment([sp + vec2(-5.0, 5.0), sp + vec2(5.0, -5.0)], mark);
                } else {
                    painter.rect_stroke(Rect::from_center_size(sp, vec2(10.0, 10.0)), 0.0, mark, egui::StrokeKind::Middle);
                }
            }
            let col = Color32::from_gray(150);
            painter.line_segment([pos2(cs.x - 8.0, cs.y), pos2(cs.x + 8.0, cs.y)], Stroke::new(1.0, col));
            painter.line_segment([pos2(cs.x, cs.y - 8.0), pos2(cs.x, cs.y + 8.0)], Stroke::new(1.0, col));
        }

        if self.move_sheet {
            self.drag_sheet(ui, &resp);
            return;
        }

        // gewählte Elemente ohne Befehl ziehen: die Auswahl wandert mit ihren Anschlüssen
        if self.tool == Tool::None && self.held.is_none() && self.win_start.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(h) = ui.input(|i| i.pointer.press_origin()) {
                let p = self.view.s2w(rect, h);
                if self.on_selection(p, 8.0 / self.view.s) && (self.sel.len() > 1 || self.pick_text(p).is_none()) {
                    self.grab_selection(p);
                }
            }
        }
        if self.drag_sel {
            if self.tool != Tool::Move || self.pts.is_empty() {
                // mit Esc abgebrochen
                self.drag_sel = false;
                self.set_tool(Tool::None);
                return;
            }
            if let Some(h) = resp.interact_pointer_pos() {
                let raw = self.view.s2w(rect, h);
                self.compute_cursor(raw);
            }
            if resp.drag_stopped_by(egui::PointerButton::Primary) {
                self.drag_sel = false;
                self.drop_selection();
            }
            return;
        }
        if movable && self.held.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
            if let Some(h) = ui.input(|i| i.pointer.press_origin()) {
                if self.grab_text(self.view.s2w(rect, h)) {
                    self.dragging_text = true;
                    self.sel.clear();
                }
            }
        }
        if self.dragging_text {
            if let Some(h) = resp.interact_pointer_pos() {
                self.raw_cursor = self.view.s2w(rect, h);
            }
            if resp.drag_stopped_by(egui::PointerButton::Primary) || self.held.is_none() {
                self.drop_held(self.raw_cursor);
                self.dragging_text = false;
                self.msg = self.prompt();
            }
            return;
        }

        // window selection (drag with the left button while choosing elements)
        if selecting {
            if self.win_start.is_none() && resp.drag_started_by(egui::PointerButton::Primary) {
                if let Some(h) = ui.input(|i| i.pointer.press_origin()) {
                    self.win_start = Some(self.view.s2w(rect, h));
                    self.win_now = self.win_start;
                }
            }
            if self.win_start.is_some() {
                let (down, shift) = ui.input(|i| (i.pointer.primary_down(), i.modifiers.shift));
                let mouse = resp.hover_pos().or(resp.interact_pointer_pos()).map(|h| self.view.s2w(rect, h));
                let set = resp.clicked_by(egui::PointerButton::Primary) || resp.drag_stopped_by(egui::PointerButton::Primary);
                if resp.clicked_by(egui::PointerButton::Secondary) {
                    (self.win_start, self.win_now, self.win_free) = (None, None, false);
                    self.msg = self.prompt();
                } else if let Some((a, b)) = self.window_step(mouse, down, shift, set) {
                    if self.view.w2s(rect, a).distance(self.view.w2s(rect, b)) > 4.0 {
                        self.select_window(a, b);
                    }
                } else if let (Some(a), Some(b)) = (self.win_start, self.win_now) {
                    let crossing = b.x < a.x || self.tool == Tool::Stretch;
                    let col = if crossing { Color32::from_rgb(60, 220, 60) } else { Color32::from_rgb(90, 140, 255) };
                    let r = Rect::from_two_pos(self.view.w2s(rect, a), self.view.w2s(rect, b));
                    painter.rect_filled(r, 0.0, col.gamma_multiply(0.12));
                    painter.rect_stroke(r, 0.0, Stroke::new(1.0, col), egui::StrokeKind::Middle);
                    self.msg = if shift {
                        "Auswahlfenster gehalten: zoomen oder verschieben, dann Umschalt loslassen".into()
                    } else if self.win_free {
                        "Auswahlfenster: Endpunkt anklicken (Umschalt hält das Fenster, Rechtsklick bricht ab)".into()
                    } else {
                        "Auswahlfenster: Maustaste loslassen = auswählen, Umschalt halten = Fenster zum Zoomen festhalten".into()
                    };
                }
                return;
            }
        } else {
            (self.win_start, self.win_free) = (None, false);
        }

        if let (true, Some((f, ..)), Some(at)) = (resp.clicked_by(egui::PointerButton::Primary), field, resp.interact_pointer_pos()) {
            self.open_field(f, at);
        } else if self.tool == Tool::None && resp.double_clicked_by(egui::PointerButton::Primary) {
            // Doppelklick: Eigenschaften des Elements
            if let Some(i) = self.pick(self.raw_cursor, 8.0 / self.view.s) {
                if !self.sel.contains(&i) {
                    self.sel = vec![i];
                }
                self.open_props();
            }
        } else if resp.clicked_by(egui::PointerButton::Primary) {
            if let Some(h) = resp.interact_pointer_pos() {
                let raw = self.view.s2w(rect, h);
                self.compute_cursor(raw);
                let p = self.cursor;
                self.on_click(p);
            }
        }
        if resp.clicked_by(egui::PointerButton::Secondary) {
            if matches!(self.tool, Tool::Poly | Tool::Hatch) && !self.pts.is_empty() {
                self.finish();
            } else if (self.tool.is_sel_tool() || self.tool.is_corner() || matches!(self.tool, Tool::Offset | Tool::Trim | Tool::Extend))
                && (!self.sel.is_empty() || self.sel_done || !self.pts.is_empty() || self.picked.is_some() || self.boundary.is_some())
            {
                self.finish();
            } else if self.held.is_some() || !self.pts.is_empty() || self.picked.is_some() || self.dim_circ.is_some() || self.chain.is_some() {
                self.cancel();
                self.msg = self.prompt();
            } else {
                self.tool = Tool::None;
                self.sel.clear();
                self.msg = self.prompt();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;

    #[test]
    fn selection_window_is_held_with_shift() {
        let mut a = App::new(None, None);
        let (p, q, r) = (v(0.0, 0.0), v(50.0, 50.0), v(900.0, 700.0));
        // gewöhnlich: Loslassen schließt ab
        (a.win_start, a.win_now) = (Some(p), Some(p));
        assert_eq!(a.window_step(Some(q), true, false, false), None);
        assert_eq!(a.window_step(Some(q), false, false, true), Some((p, q)));
        // Umschalt: Taste loslassen, zoomen, klicken – das Fenster bleibt stehen
        (a.win_start, a.win_now) = (Some(p), Some(q));
        assert_eq!(a.window_step(Some(r), true, true, false), None);
        assert_eq!(a.window_step(Some(r), false, true, true), None);
        assert_eq!(a.win_now, Some(q));
        // Umschalt losgelassen: Endpunkt hängt an der Maus, ein Klick schließt ab
        assert_eq!(a.window_step(Some(r), false, false, false), None);
        assert_eq!(a.win_now, Some(r));
        assert_eq!(a.window_step(Some(r), false, false, true), Some((p, r)));
        assert!(a.win_start.is_none() && !a.win_free);
        // Maustaste durchgehend gehalten: Loslassen schließt wie gewohnt ab
        (a.win_start, a.win_now) = (Some(p), Some(q));
        a.window_step(Some(q), true, true, false);
        assert_eq!(a.window_step(Some(r), true, false, false), None);
        assert_eq!(a.window_step(Some(r), false, false, true), Some((p, r)));
    }

    #[test]
    fn mouse_wheel_zooms_while_the_window_is_held() {
        use egui::{Event, Modifiers, PointerButton};
        let ctx = egui::Context::default();
        let mut a = App::new(None, None);
        a.view = View { c: v(0.0, 0.0), s: 1.0 };
        a.fit_pending = false;
        a.show_sheet = false;
        a.doc.ents = [(-50.0, 0), (300.0, 0)].map(|(x, layer)| Ent { width: None, layer, color: None, kind: Kind::Line { a: v(x, -10.0), b: v(x + 20.0, 10.0) } }).to_vec();
        let mut time = 0.0;
        let mut frame = |a: &mut App, modifiers: Modifiers, mut events: Vec<Event>| {
            events.insert(0, Event::ModifiersChanged(modifiers));
            time += 0.1;
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(800.0, 600.0))), time: Some(time), events, ..Default::default() };
            let _ = ctx.run_ui(input, |ui| a.canvas(ui));
        };
        let none = Modifiers::NONE;
        let button = |pos, pressed, modifiers| Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers };
        let (p, q) = (pos2(300.0, 200.0), pos2(420.0, 380.0));
        frame(&mut a, none, vec![Event::PointerMoved(p)]);
        frame(&mut a, none, vec![button(p, true, none)]);
        frame(&mut a, none, vec![Event::PointerMoved(q)]);
        frame(&mut a, none, vec![]);
        let start = a.win_start.expect("Fenster begonnen");
        // Umschalt halten, Maustaste loslassen, mit dem Rad herauszoomen
        frame(&mut a, Modifiers::SHIFT, vec![button(q, false, Modifiers::SHIFT)]);
        let before = a.view.s;
        frame(&mut a, Modifiers::SHIFT, vec![Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, -10.0), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Unknown, modifiers: Modifiers::SHIFT }]);
        for _ in 0..10 {
            frame(&mut a, Modifiers::SHIFT, vec![]);
        }
        assert!(a.view.s < before * 0.9, "gezoomt: {}", a.view.s);
        assert_eq!(a.win_start, Some(start));
        assert!(a.sel.is_empty() && a.win_free);
        // Umschalt loslassen, Endpunkt der Maus nachführen und mit einem Klick abschließen
        let r = pos2(780.0, 560.0);
        frame(&mut a, none, vec![Event::PointerMoved(r)]);
        frame(&mut a, none, vec![]);
        assert!(a.win_now.is_some_and(|n| n.x > 300.0));
        frame(&mut a, none, vec![button(r, true, none)]);
        frame(&mut a, none, vec![button(r, false, none)]);
        assert!(a.win_start.is_none());
        assert_eq!(a.sel, vec![0, 1]);
    }

    #[test]
    fn line_snap_catches_lines_after_points_and_follows_ortho() {
        let mut a = App::new(None, None);
        a.view.s = 1.0;
        let line = |p, q| Ent { width: None, layer: 0, color: None, kind: Kind::Line { a: p, b: q } };
        a.doc.ents = vec![line(v(0.0, 0.0), v(100.0, 100.0))];
        a.compute_cursor(v(30.0, 34.0));
        assert!(a.snap_on_line && a.cursor.dist(v(32.0, 32.0)) < 1e-9);
        // der Endpunkt hat Vorrang vor der Linie
        a.compute_cursor(v(2.0, 3.0));
        assert!(!a.snap_on_line && a.cursor.dist(v(0.0, 0.0)) < 1e-9);
        // mit Ortho: waagerecht vom letzten Punkt bis an die Linie
        (a.ortho, a.pts) = (true, vec![v(-50.0, 30.0)]);
        a.compute_cursor(v(27.0, 31.0));
        assert!(a.snap_on_line && a.cursor.dist(v(30.0, 30.0)) < 1e-9);
        a.snap_line = false;
        a.compute_cursor(v(30.0, 34.0));
        assert!(!a.snap_on_line && a.snap_mark.is_none());
    }
}
