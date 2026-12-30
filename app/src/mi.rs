//! Reader for the ME10 model interchange format ("MI" files, text records ended by `|~`).
use crate::geom::*;
use crate::model::*;
use std::collections::HashMap;

pub fn looks_like_mi(bytes: &[u8]) -> bool {
    bytes.starts_with(b"#~2") || bytes.starts_with(b"#~1")
}

/// ME10 colour number -> AutoCAD colour index (estimated order: black, white, red, green, yellow, blue, magenta, cyan)
pub fn mi_color(c: i64) -> Option<u8> {
    Some(match c {
        0 => 7,
        1 => 7,
        2 => 1,
        3 => 3,
        4 => 2,
        5 => 5,
        6 => 6,
        7 => 4,
        _ => return None,
    })
}

fn num(s: &str) -> f64 {
    s.trim().parse().unwrap_or(0.0)
}

/// HP Roman8, bytes 0xA0..=0xFF (character set of ME10 files); 0xFF is unassigned.
#[rustfmt::skip]
const ROMAN8: [char; 96] = [
    '\u{A0}', '\u{C0}', '\u{C2}', '\u{C8}', '\u{CA}', '\u{CB}', '\u{CE}', '\u{CF}',
    '\u{B4}', '\u{2CB}', '\u{2C6}', '\u{A8}', '\u{2DC}', '\u{D9}', '\u{DB}', '\u{20A4}',
    '\u{AF}', '\u{DD}', '\u{FD}', '\u{B0}', '\u{C7}', '\u{E7}', '\u{D1}', '\u{F1}',
    '\u{A1}', '\u{BF}', '\u{A4}', '\u{A3}', '\u{A5}', '\u{A7}', '\u{192}', '\u{A2}',
    '\u{E2}', '\u{EA}', '\u{F4}', '\u{FB}', '\u{E1}', '\u{E9}', '\u{F3}', '\u{FA}',
    '\u{E0}', '\u{E8}', '\u{F2}', '\u{F9}', '\u{E4}', '\u{EB}', '\u{F6}', '\u{FC}',
    '\u{C5}', '\u{EE}', '\u{D8}', '\u{C6}', '\u{E5}', '\u{ED}', '\u{F8}', '\u{E6}',
    '\u{C4}', '\u{EC}', '\u{D6}', '\u{DC}', '\u{C9}', '\u{EF}', '\u{DF}', '\u{D4}',
    '\u{C1}', '\u{C3}', '\u{E3}', '\u{D0}', '\u{F0}', '\u{CD}', '\u{CC}', '\u{D3}',
    '\u{D2}', '\u{D5}', '\u{F5}', '\u{160}', '\u{161}', '\u{DA}', '\u{178}', '\u{FF}',
    '\u{DE}', '\u{FE}', '\u{B7}', '\u{B5}', '\u{B6}', '\u{BE}', '\u{2014}', '\u{BC}',
    '\u{BD}', '\u{AA}', '\u{BA}', '\u{AB}', '\u{25A0}', '\u{BB}', '\u{B1}', '\u{FFFD}',
];

fn roman8(b: u8) -> char {
    match b {
        0xA0.. => ROMAN8[(b - 0xA0) as usize],
        _ => b as char,
    }
}

pub fn read_mi(bytes: &[u8]) -> Result<Drawing, String> {
    let text: String = bytes.iter().map(|&b| roman8(b)).collect();
    let mut recs: Vec<Vec<String>> = vec![];
    let mut cur: Vec<String> = vec![];
    for l in text.split('\n') {
        let l = l.trim_end_matches('\r');
        if l == "|~" {
            recs.push(std::mem::take(&mut cur));
        } else if l.starts_with("#~") {
            cur.clear();
        } else {
            cur.push(l.to_string());
        }
    }
    let mut pts: HashMap<i64, V> = HashMap::new();
    let mut attr: HashMap<i64, String> = HashMap::new();
    for r in &recs {
        if r.len() < 2 {
            continue;
        }
        match r[0].as_str() {
            "P" if r.len() >= 4 => {
                pts.insert(num(&r[1]) as i64, v(num(&r[2]), num(&r[3])));
            }
            "ASSP" if r.len() >= 4 => {
                attr.insert(num(&r[1]) as i64, r[3].clone());
            }
            _ => {}
        }
    }
    if pts.is_empty() && recs.iter().all(|r| r.first().map(|s| s != "LIN").unwrap_or(true)) {
        return Err("Keine ME10-Geometrie gefunden".into());
    }
    // up to format 2.20 the geometry records have one field less before the attribute count
    let version = text.lines().take(40).map(str::trim_end).find_map(|l| (l.len() == 4 && l.as_bytes()[1] == b'.').then(|| l.parse::<f64>().ok()).flatten());
    let np = if version.is_some_and(|v| v < 2.205) { 5 } else { 6 };
    let mut doc = Drawing::default();
    doc.layers.truncate(1);
    doc.layers[0].name = "0".into();
    let mut count = 0usize;
    for r in &recs {
        if r.len() < np + 2 {
            continue;
        }
        let kind = r[0].as_str();
        if !matches!(kind, "LIN" | "ARC" | "FIL" | "CIR" | "TEX") {
            continue;
        }
        let col = num(&r[2]) as i64;
        let n = num(&r[np]) as usize;
        let k = np + 1 + n;
        if r.len() < k {
            continue;
        }
        let mut layer = "0".to_string();
        for a in &r[np + 1..k] {
            if let Some(t) = attr.get(&(num(a) as i64)) {
                if let Some(rest) = t.strip_prefix("LAYER:") {
                    layer = rest.trim().to_string();
                    break;
                }
            }
        }
        let p = |i: usize| -> Option<V> { r.get(i).and_then(|s| pts.get(&(num(s) as i64))).copied() };
        let kd = match kind {
            "LIN" => match (p(k), p(k + 1)) {
                (Some(a), Some(b)) => Some(Kind::Line { a, b }),
                _ => None,
            },
            "ARC" | "FIL" => match (p(k), p(k + 1), p(k + 2)) {
                (Some(c), Some(s), Some(e)) => Some(Kind::Arc { c, r: c.dist(s), a0: (s - c).ang(), a1: (e - c).ang() }),
                _ => None,
            },
            "CIR" => match (p(k), p(k + 1)) {
                (Some(c), Some(e)) => Some(Kind::Circle { c, r: c.dist(e) }),
                _ => None,
            },
            "TEX" => {
                if r.len() > k + 21 {
                    let a = num(&r[k + 1]);
                    let c = num(&r[k + 4]);
                    let d = num(&r[k + 5]);
                    let pos = v(num(&r[k + 3]), num(&r[k + 6]));
                    let h = num(&r[k + 15]) * d.abs().max(1e-6);
                    let cnt = num(&r[k + 20]) as usize;
                    let mut lines = vec![];
                    for i in 0..cnt {
                        if let Some(s) = r.get(k + 21 + 2 * i) {
                            lines.push(s.clone());
                        }
                    }
                    Some(Kind::Text { p: pos, h: if h > 0.0 { h } else { 2.5 }, rot: c.atan2(a), s: lines.join("\n") })
                } else {
                    None
                }
            }
            _ => None,
        };
        if let Some(kd) = kd {
            let li = doc.layer_index(&layer);
            doc.ents.push(Ent { width: None, layer: li, color: mi_color(col), kind: kd });
            count += 1;
        }
    }
    if count == 0 {
        return Err("Keine lesbaren ME10-Elemente".into());
    }
    // layers 1..n: give them different colours so that the structure is visible
    for (i, l) in doc.layers.iter_mut().enumerate() {
        l.color = 7;
        let _ = i;
    }
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_and_new_record_layout() {
        // 2.20: one field less before the attribute count than 2.31
        for (version, line) in [("2.20", "LIN\n9\n7\n0\n0\n1\n2\n5\n6"), ("2.31", "LIN\n9\n7\n0\n0\n0\n1\n2\n5\n6")] {
            let file = format!("#~1\n{version}\n#~7\nASSP\n2\n1\nLAYER: 3\n|~\nP\n5\n0\n0\n|~\nP\n6\n10\n0\n|~\n{line}\n|~\n");
            let d = read_mi(file.as_bytes()).unwrap();
            assert_eq!(d.ents.len(), 1, "{version}");
            assert!(matches!(d.ents[0].kind, Kind::Line { b, .. } if b.x == 10.0), "{version}");
            assert_eq!(d.layers[d.ents[0].layer].name, "3", "{version}");
        }
    }

    #[test]
    fn roman8_umlauts() {
        let s: String = [0xD8, 0xDA, 0xDB, 0xCC, 0xCE, 0xCF, 0xDE, b'A'].iter().map(|&b| roman8(b)).collect();
        assert_eq!(s, "ÄÖÜäöüßA");
    }
}

