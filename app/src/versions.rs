//! Zweck:    Ältere Stände einer Zeichnung in einem zentralen Versionsverzeichnis sichern und auflisten.
//!           Ablage: <Versionen>\<Unterordner wie im Zeichnungsverzeichnis>\<Name>\<Name>_0001.dxf
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};

/// Eingestelltes Verzeichnis; sonst `Versionen` neben dem Zeichnungsverzeichnis, sonst unter Dokumente.
pub fn root(drawing_dir: &str, version_dir: &str) -> PathBuf {
    let (drawing, version) = (drawing_dir.trim(), version_dir.trim());
    if !version.is_empty() {
        return PathBuf::from(version);
    }
    if !drawing.is_empty() {
        let d = Path::new(drawing);
        return d.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(d).join("Versionen");
    }
    dirs::document_dir().unwrap_or_else(std::env::temp_dir).join("ME10-NT").join("Versionen")
}

/// `path` relativ zu `base`, ohne Rücksicht auf Groß-/Kleinschreibung (Windows).
pub fn relative(path: &Path, base: &Path) -> Option<PathBuf> {
    let lower = |c: Component| c.as_os_str().to_string_lossy().to_lowercase();
    let mut rest = path.components();
    for b in base.components() {
        if lower(rest.next()?) != lower(b) {
            return None;
        }
    }
    Some(rest.as_path().to_path_buf())
}

fn stem(file: &Path) -> String {
    file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Versionsordner einer Zeichnung. Zeichnungen außerhalb des Zeichnungsverzeichnisses
/// landen mit ihrem ganzen Pfad unter `_extern`.
pub fn folder(file: &Path, drawing_dir: &str, root: &Path) -> PathBuf {
    let drawing = drawing_dir.trim();
    let parent = file.parent().unwrap_or(Path::new(""));
    let inside = (!drawing.is_empty()).then(|| relative(parent, Path::new(drawing))).flatten();
    let sub = inside.unwrap_or_else(|| {
        let mut p = PathBuf::from("_extern");
        for c in parent.components() {
            match c {
                // "C:" wird "C", "\\server\freigabe" wird "server_freigabe"
                Component::Prefix(x) => {
                    let text = x.as_os_str().to_string_lossy().replace([':', '\\', '/', '?'], "_");
                    p.push(text.trim_matches('_'));
                }
                Component::Normal(x) => p.push(x),
                _ => {}
            }
        }
        p
    });
    root.join(sub).join(stem(file))
}

/// Vorhandene Versionen, älteste zuerst.
pub fn list(folder: &Path, file: &Path) -> Vec<(u32, PathBuf)> {
    let prefix = format!("{}_", stem(file)).to_lowercase();
    let mut found: Vec<(u32, PathBuf)> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let number = name.strip_prefix(&prefix)?.strip_suffix(".dxf")?.parse().ok()?;
            Some((number, e.path()))
        })
        .collect();
    found.sort();
    found
}

/// Sichert den bisherigen Inhalt von `file`, bevor `new` hineingeschrieben wird.
/// `None`: nichts zu sichern (neue Datei oder unveränderter Inhalt).
pub fn archive(file: &Path, new: &[u8], folder: &Path) -> std::io::Result<Option<u32>> {
    let old = match fs::read(file) {
        Ok(o) => o,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if old == new {
        return Ok(None);
    }
    let saved_at = fs::metadata(file)?.modified()?;
    fs::create_dir_all(folder)?;
    let mut number = list(folder, file).last().map_or(1, |v| v.0 + 1);
    loop {
        let target = folder.join(format!("{}_{number:04}.dxf", stem(file)));
        // create_new: zwei geöffnete Programme erhalten nie dieselbe Nummer
        match fs::OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(mut out) => {
                if let Err(e) = out.write_all(&old).and_then(|()| out.set_modified(saved_at)) {
                    drop(out);
                    let _ = fs::remove_file(&target);
                    return Err(e);
                }
                return Ok(Some(number));
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => number += 1,
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_mirror_the_drawing_directory() {
        let v = Path::new(r"D:\CAD\Versionen");
        assert_eq!(root(r"D:\CAD\Zeichnungen", ""), v);
        assert_eq!(folder(Path::new(r"D:\CAD\Zeichnungen\Meier\Lageplan.dxf"), r"d:\cad\zeichnungen", v), v.join(r"Meier\Lageplan"));
        assert_eq!(folder(Path::new(r"E:\x\Plan.dxf"), r"D:\CAD\Zeichnungen", v), v.join(r"_extern\E\x\Plan"));
        assert_eq!(folder(Path::new(r"\\nas\daten\Plan.dxf"), "", v), v.join(r"_extern\nas_daten\Plan"));
    }

    #[test]
    fn archives_only_changes_with_rising_numbers() {
        let dir = std::env::temp_dir().join(format!("me10-versions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (file, versions) = (dir.join("Plan.dxf"), dir.join("v"));
        assert_eq!(archive(&file, b"1", &versions).unwrap(), None, "neue Datei");
        fs::write(&file, b"1").unwrap();
        assert_eq!(archive(&file, b"1", &versions).unwrap(), None, "unverändert");
        assert_eq!(archive(&file, b"2", &versions).unwrap(), Some(1));
        fs::write(&file, b"2").unwrap();
        assert_eq!(archive(&file, b"3", &versions).unwrap(), Some(2));
        // gelöschte Nummern werden nicht neu vergeben
        fs::remove_file(versions.join("Plan_0001.dxf")).unwrap();
        assert_eq!(archive(&file, b"3", &versions).unwrap(), Some(3));
        assert_eq!(fs::read(versions.join("Plan_0002.dxf")).unwrap(), b"2");
        assert_eq!(list(&versions, &file).iter().map(|v| v.0).collect::<Vec<_>>(), [2, 3]);
        let _ = fs::remove_dir_all(dir);
    }
}
