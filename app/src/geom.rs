use std::f64::consts::PI;
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct V {
    pub x: f64,
    pub y: f64,
}

pub fn v(x: f64, y: f64) -> V {
    V { x, y }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for V {
    type Output = V;
    fn mul(self, k: f64) -> V {
        v(self.x * k, self.y * k)
    }
}
impl Neg for V {
    type Output = V;
    fn neg(self) -> V {
        v(-self.x, -self.y)
    }
}

impl V {
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn dot(self, o: V) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: V) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn ang(self) -> f64 {
        self.y.atan2(self.x)
    }
    pub fn dist(self, o: V) -> f64 {
        (self - o).len()
    }
    pub fn norm(self) -> V {
        let l = self.len();
        if l < 1e-12 {
            v(1.0, 0.0)
        } else {
            self * (1.0 / l)
        }
    }
    pub fn perp(self) -> V {
        v(-self.y, self.x)
    }
    pub fn from_angle(a: f64) -> V {
        v(a.cos(), a.sin())
    }
    pub fn rot(self, a: f64) -> V {
        let (s, c) = a.sin_cos();
        v(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn rot_about(self, c: V, a: f64) -> V {
        c + (self - c).rot(a)
    }
    pub fn mid(self, o: V) -> V {
        (self + o) * 0.5
    }
}

pub fn norm_ang(a: f64) -> f64 {
    let mut r = a % (2.0 * PI);
    if r < 0.0 {
        r += 2.0 * PI;
    }
    r
}

/// Is angle `a` inside the counter-clockwise sweep from `a0` to `a1`?
pub fn in_sweep(a: f64, a0: f64, a1: f64) -> bool {
    let s = norm_ang(a1 - a0);
    let d = norm_ang(a - a0);
    d <= s + 1e-9
}

pub fn arc_points(c: V, r: f64, a0: f64, a1: f64, n: usize) -> Vec<V> {
    let sweep = {
        let s = norm_ang(a1 - a0);
        if s < 1e-12 {
            2.0 * PI
        } else {
            s
        }
    };
    let n = n.max(2);
    (0..=n)
        .map(|i| c + V::from_angle(a0 + sweep * i as f64 / n as f64) * r)
        .collect()
}

pub fn seg_dist(p: V, a: V, b: V) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 < 1e-18 {
        return p.dist(a);
    }
    let t = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    p.dist(a + ab * t)
}

/// Circle through three points: (centre, radius)
pub fn circle_3p(a: V, b: V, c: V) -> Option<(V, f64)> {
    let d = 2.0 * (a.x * (b.y - c.y) + b.x * (c.y - a.y) + c.x * (a.y - b.y));
    if d.abs() < 1e-12 {
        return None;
    }
    let a2 = a.dot(a);
    let b2 = b.dot(b);
    let c2 = c.dot(c);
    let ux = (a2 * (b.y - c.y) + b2 * (c.y - a.y) + c2 * (a.y - b.y)) / d;
    let uy = (a2 * (c.x - b.x) + b2 * (a.x - c.x) + c2 * (b.x - a.x)) / d;
    let ctr = v(ux, uy);
    Some((ctr, ctr.dist(a)))
}

pub fn line_intersection(a: V, b: V, c: V, d: V) -> Option<V> {
    let r = b - a;
    let s = d - c;
    let den = r.cross(s);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = (c - a).cross(s) / den;
    Some(a + r * t)
}

/// Format a number like ME10 dimension text: fixed decimals, trailing zeros removed.
pub fn fmt_num(x: f64, decimals: usize) -> String {
    let mut s = format!("{:.*}", decimals, x);
    if s.contains('.') {
        while s.ends_with('0') {
            s.pop();
        }
        if s.ends_with('.') {
            s.pop();
        }
    }
    if s == "-0" {
        s = "0".into();
    }
    s
}
