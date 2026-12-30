//! Zweck:    Maße der Zeichnungsschrift (Helvetica oder eine eigene TTF-Datei, z. B. Normschrift)
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

/// Zeichenbreiten von Helvetica für die Zeichen 32..=126 (Tausendstel der Schriftgröße)
#[rustfmt::skip]
const HELVETICA: [u16; 95] = [
    278,278,355,556,556,889,667,191,333,333,389,584,278,333,278,278, 556,556,556,556,556,556,556,556,556,556,
    278,278,584,584,584,556,1015, 667,667,722,722,667,611,778,722,278,500,667,556,833,722,778,667,778,722,667,611,722,667,944,667,667,611,
    278,278,278,469,556,333, 556,556,500,556,556,278,556,556,222,222,500,222,833,556,556,556,556,333,500,278,556,500,722,500,500,500,
    334,260,334,584,
];

pub struct Font {
    /// Inhalt der TTF-Datei; `None` = Helvetica
    pub data: Option<Vec<u8>>,
    /// Breiten der Zeichen 32..=255 in Tausendstel der Schriftgröße
    pub widths: [u16; 224],
    /// Versalhöhe bezogen auf die Schriftgröße
    pub cap: f64,
    /// Oberlänge, Unterlänge und Rahmen in Tausendstel
    pub ascent: i32,
    pub descent: i32,
    pub bbox: [i32; 4],
}

impl Default for Font {
    fn default() -> Self {
        let mut widths = [556; 224];
        widths[..95].copy_from_slice(&HELVETICA);
        Font { data: None, widths, cap: 0.718, ascent: 718, descent: -207, bbox: [-166, -225, 1000, 931] }
    }
}

impl Font {
    /// Liest eine TrueType-Datei (Umrisse in „glyf“, nur diese lassen sich ins PDF einbetten).
    pub fn load(path: &std::path::Path) -> Result<Font, String> {
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        let face = ttf_parser::Face::parse(&data, 0).map_err(|e| format!("keine gültige Schriftdatei ({e})"))?;
        if face.tables().glyf.is_none() {
            return Err("nur TrueType-Schriften (.ttf) werden unterstützt".into());
        }
        let unit = 1000.0 / face.units_per_em() as f64;
        let mil = |x: i16| (x as f64 * unit).round() as i32;
        let mut widths = [500u16; 224];
        for (i, w) in widths.iter_mut().enumerate() {
            let c = char::from_u32(32 + i as u32).unwrap_or(' ');
            if let Some(adv) = face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g)) {
                *w = (adv as f64 * unit).round() as u16;
            }
        }
        let cap = face.capital_height().filter(|c| *c > 0).map(|c| c as f64 / face.units_per_em() as f64);
        let cap = cap.or_else(|| face.glyph_index('H').and_then(|g| face.glyph_bounding_box(g)).map(|b| b.y_max as f64 / face.units_per_em() as f64));
        let b = face.global_bounding_box();
        let (ascent, descent, bbox) = (mil(face.ascender()), mil(face.descender()), [mil(b.x_min), mil(b.y_min), mil(b.x_max), mil(b.y_max)]);
        Ok(Font { widths, cap: cap.unwrap_or(0.7).clamp(0.3, 1.0), ascent, descent, bbox, data: Some(data) })
    }

    /// Breite bei Schriftgröße 1
    pub fn width(&self, s: &str) -> f64 {
        s.chars().map(|c| (c as usize).checked_sub(32).and_then(|i| self.widths.get(i)).map_or(0.556, |w| *w as f64 / 1000.0)).sum()
    }

    /// Breite einer Zeile mit der Versalhöhe `h`
    pub fn text_width(&self, s: &str, h: f64) -> f64 {
        self.width(s) * h / self.cap
    }
}

/// Sucht eine Schriftdatei: als Pfad, in den Windows-Schriftordnern oder neben dem Programm.
pub fn find(name: &str) -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let direct = PathBuf::from(name);
    if direct.is_file() {
        return Some(direct);
    }
    let env = |key: &str, sub: &str| std::env::var_os(key).map(|d| PathBuf::from(d).join(sub));
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
    [env("LOCALAPPDATA", r"Microsoft\Windows\Fonts"), env("WINDIR", "Fonts"), exe]
        .into_iter()
        .flatten()
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}
