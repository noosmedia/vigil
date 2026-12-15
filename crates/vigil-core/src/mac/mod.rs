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
