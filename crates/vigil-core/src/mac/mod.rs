//! macOS-Schicht: mitgeliefertes ClamAV und der Vigil-Dienst (LaunchDaemon).
//!
//! Aufbau unter macOS (alles von `vigil-helper mac-setup` mit Administratorrechten angelegt):
//! - `/Library/Application Support/Vigil/lib`: Helfer und ClamAV (`clamav/{bin,sbin,lib,certs}`)
//! - `/Library/Application Support/Vigil`: Daten (Zustand, Berichte, Quarantäne, `clamav/`)
//! - `/Library/LaunchDaemons/de.vigil.service.plist`: Dienst `vigil-helper mac-service` als root.
//!   Er startet clamd, führt den Zeitplan aus und nimmt Prüfbefehle der App über
//!   `/var/run/vigil-helper.sock` an (wie der Windows-Dienst über seine Pipe).

pub mod clamav;
pub mod service;

use std::path::{Path, PathBuf};

/// Datei mit dem Ort der App (von `mac-setup` geschrieben).
fn app_path_file() -> PathBuf {
    crate::paths::data_dir().join("app-path")
}

/// Ort der installierten App. Gilt nur ein absoluter Pfad auf `Vigil.app`; sonst
/// `/Applications/Vigil.app`.
pub fn app_path() -> PathBuf {
    std::fs::read_to_string(app_path_file())
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_absolute() && p.file_name().map(|n| n == "Vigil.app").unwrap_or(false))
        .unwrap_or_else(|| PathBuf::from("/Applications/Vigil.app"))
}

/// Merkt sich den Ort der App, wenn `resources` der Ressourcenordner eines `Vigil.app` ist.
pub fn remember_app_path(resources: &Path) -> Result<(), crate::i18n::Text> {
    let Some(app) = resources.parent().and_then(Path::parent) else { return Ok(()) };
    if app.file_name().map(|n| n == "Vigil.app").unwrap_or(false) && app.is_absolute() {
        crate::fsutil::write_atomic(&app_path_file(), app.to_string_lossy().as_bytes(), 0o644)?;
    }
    Ok(())
}
