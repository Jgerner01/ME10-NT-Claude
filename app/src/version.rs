//! Zweck:    Projektabhängige Konstanten für Versionsanzeige und Update
//! Hardware: Windows-PC
//! Autor:    Johann Gerner

pub const PROGRAMM: &str = "ME10-NT";
pub const PAKET: &str = "ME10-NT";
pub const REPOSITORY: &str = "Jgerner01/ME10-NT-Claude";
pub const GUI_EXE: &str = "me10_nt.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
