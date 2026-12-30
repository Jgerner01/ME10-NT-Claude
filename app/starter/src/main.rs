//! Zweck:    Kleiner Starter: lädt die neueste ME10-NT-Version von GitHub, prüft sie (SHA-256),
//!           installiert sie für den angemeldeten Benutzer und startet sie
//! Hardware: Windows-PC
//! Autor:    Johann Gerner
#![windows_subsystem = "windows"]

use sha2::{Digest, Sha256};
use std::error::Error;
use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use windows::core::{Interface, HSTRING, PCWSTR};
use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDOK, MB_ICONERROR, MB_ICONINFORMATION, MB_OKCANCEL, MESSAGEBOX_STYLE};

/// Gleichbleibende Dateinamen im Release (siehe tools/Release-Paket.ps1)
const BASE: &str = "https://github.com/Jgerner01/ME10-NT-Claude/releases/latest/download";
const ZIP: &str = "ME10-NT-win-x64.zip";
const EXE: &str = "me10_nt.exe";
const TITLE: &str = "ME10-NT Starter";

type Res<T> = Result<T, Box<dyn Error>>;

fn message(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(TITLE), style) == IDOK }
}

fn download(name: &str, dir: &Path) -> Res<Vec<u8>> {
    let file = dir.join(name);
    let url = HSTRING::from(format!("{BASE}/{name}"));
    unsafe { URLDownloadToFileW(None, &url, &HSTRING::from(file.as_os_str()), 0, None) }
        .map_err(|e| format!("Download von {name} fehlgeschlagen: {e}"))?;
    let data = fs::read(&file)?;
    let _ = fs::remove_file(&file);
    Ok(data)
}

/// Prüft das Paket und schreibt die Programmdatei nach `dir`.
fn install(zip: &[u8], checksum: &str, dir: &Path) -> Res<PathBuf> {
    let expected = checksum.split_whitespace().next().unwrap_or("");
    let actual: String = Sha256::digest(zip).iter().map(|b| format!("{b:02X}")).collect();
    if !actual.eq_ignore_ascii_case(expected) {
        return Err("Die Prüfsumme stimmt nicht.".into());
    }
    let mut data = Vec::new();
    zip::ZipArchive::new(Cursor::new(zip))?.by_name(EXE)?.read_to_end(&mut data)?;
    fs::create_dir_all(dir)?;
    // erst vollständig schreiben, dann umbenennen: keine halbe EXE nach einem Abbruch
    let part = dir.join("me10_nt.neu");
    fs::write(&part, data)?;
    let exe = dir.join(EXE);
    fs::rename(&part, &exe)?;
    Ok(exe)
}

fn desktop_link(exe: &Path, dir: &Path) -> Res<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
        let desktop = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let path = PathBuf::from(desktop.to_string()?).join("ME10-NT.lnk");
        CoTaskMemFree(Some(desktop.0 as *const _));
        link.cast::<IPersistFile>()?.Save(PCWSTR(HSTRING::from(path.as_os_str()).as_ptr()), true)?;
    }
    Ok(())
}

fn run() -> Res<()> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA fehlt")?;
    let dir = PathBuf::from(base).join("Programs").join("ME10-NT");
    let mut exe = dir.join(EXE);
    // bereits installiert: nur starten, um Updates kümmert sich das Programm selbst
    if !exe.is_file() {
        let question = format!(
            "ME10-NT (2D-CAD) von GitHub herunterladen und installieren?\n\nDownload ca. 5 MB, Ziel:\n{}\n\nNach OK bitte kurz warten.",
            dir.display()
        );
        if !message(&question, MB_OKCANCEL | MB_ICONINFORMATION) {
            return Ok(());
        }
        let temp = std::env::temp_dir().join(format!("me10-starter-{}", std::process::id()));
        fs::create_dir_all(&temp)?;
        let checksum = String::from_utf8(download(&format!("{ZIP}.sha256"), &temp)?)?;
        let zip = download(ZIP, &temp)?;
        let _ = fs::remove_dir(&temp);
        exe = install(&zip, &checksum, &dir)?;
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        if let Err(e) = desktop_link(&exe, &dir) {
            message(&format!("Installiert, aber ohne Desktop-Verknüpfung: {e}"), MB_ICONINFORMATION);
        }
    }
    std::process::Command::new(&exe).current_dir(&dir).spawn()?;
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        message(&format!("Das hat nicht geklappt:\n\n{e}"), MB_ICONERROR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Braucht das mit tools/Release-Paket.ps1 erzeugte Paket in ../dist
    #[test]
    #[ignore]
    fn installs_release_package() {
        let dist = Path::new("../dist");
        let zip = fs::read(dist.join(ZIP)).unwrap();
        let sum = fs::read_to_string(dist.join(format!("{ZIP}.sha256"))).unwrap();
        let dir = std::env::temp_dir().join(format!("me10-starter-test-{}", std::process::id()));
        assert!(install(&zip, "00", &dir).is_err());
        let exe = install(&zip, &sum, &dir).unwrap();
        assert!(fs::metadata(exe).unwrap().len() > 1_000_000);
        fs::remove_dir_all(dir).unwrap();
    }
}
