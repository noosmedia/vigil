//! Vigil-Dienst unter macOS: gemeinsame Festlegungen für Dienst (Helfer) und App.
//!
//! Der LaunchDaemon `de.vigil.service` läuft als root und übernimmt, was unter Linux
//! `pkexec vigil-scan` ohne Passwort erledigt: Die App schickt einen Befehl über den Unix-Socket
//! `/var/run/vigil-helper.sock` (eine JSON-Zeile `{"lang":"de","args":["scan","--kind","quick"]}`),
//! der Dienst prüft, dass der Befehl zu den Prüfbefehlen gehört, startet
//! `vigil-helper --lang <lang> <args…>` und antwortet nach dessen Ende mit
//! `{"code":0,"stdout":"…","stderr":"…"}` (gleiches Format wie die Pipe unter Windows).
//! Alles andere läuft über die Passwortabfrage von macOS.

use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::os::unix::fs::MetadataExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

/// Kennung des LaunchDaemons.
pub const SERVICE_LABEL: &str = "de.vigil.service";
/// Ort der plist des LaunchDaemons.
pub const SERVICE_PLIST: &str = "/Library/LaunchDaemons/de.vigil.service.plist";
/// Unix-Socket des Dienstes.
pub const SOCKET_PATH: &str = "/var/run/vigil-helper.sock";
/// Größte Anfrage (eine Zeile).
pub const MAX_REQUEST: usize = 256 * 1024;

/// Anfrage der App an den Dienst.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeRequest {
    pub lang: String,
    pub args: Vec<String>,
}

/// Antwort des Dienstes: Exit-Code, stdout und stderr des Helfers.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PipeResponse {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Ist der Dienst eingerichtet (plist vorhanden)?
pub fn installed() -> bool {
    Path::new(SERVICE_PLIST).is_file()
}

/// Schickt einen Prüfbefehl an den Vigil-Dienst und wartet auf das Ergebnis. Vorher wird
/// geprüft, dass der Socket root gehört: `/var/run` darf nur root beschreiben, ein Programm des
/// Benutzers kann ihn also nicht vorher anlegen und Anfragen abfangen.
pub fn call(lang: &str, args: &[String]) -> Result<PipeResponse, String> {
    let meta = std::fs::symlink_metadata(SOCKET_PATH).map_err(|_| "Der Vigil-Dienst läuft nicht.".to_string())?;
    if meta.uid() != 0 && !crate::paths::is_dev() {
        return Err("Die Verbindung zum Vigil-Dienst ist nicht vertrauenswürdig.".into());
    }
    let mut sock = UnixStream::connect(SOCKET_PATH).map_err(|e| format!("Der Vigil-Dienst ist nicht erreichbar: {e}"))?;
    let _ = sock.set_write_timeout(Some(Duration::from_secs(10)));
    let req = PipeRequest { lang: lang.to_string(), args: args.to_vec() };
    let mut line = serde_json::to_vec(&req).map_err(|e| e.to_string())?;
    line.push(b'\n');
    sock.write_all(&line).map_err(|e| format!("Der Vigil-Dienst ist nicht erreichbar: {e}"))?;
    let _ = sock.shutdown(std::net::Shutdown::Write);
    let mut out = Vec::new();
    sock.read_to_end(&mut out).map_err(|e| format!("Die Antwort des Vigil-Dienstes fehlt: {e}"))?;
    serde_json::from_slice(&out).map_err(|e| format!("Die Antwort des Vigil-Dienstes ist nicht lesbar: {e}"))
}
