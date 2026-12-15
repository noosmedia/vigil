//! Stand der Virensignaturen und Version von ClamAV.

use crate::clamd;
use crate::cmd;
use crate::engine;
#[cfg(target_os = "linux")]
use crate::paths;
use crate::i18n::Text;
use crate::tr;
use crate::types::{CheckStatus, SignatureInfo};
use chrono::{DateTime, FixedOffset, Local};
#[cfg(target_os = "linux")]
use std::fs;
use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::time::Duration;

/// Ordner der Signaturen: `DatabaseDirectory` aus /etc/clamav/freshclam.conf, sonst
/// /var/lib/clamav. Im Testbetrieb überschreibt `VIGIL_CLAMAV_DB`. Unter Windows der Ordner
/// des mitgelieferten ClamAV (`C:\ProgramData\Vigil\clamav\db`), unter macOS
/// `/Library/Application Support/Vigil/clamav/db`.
#[cfg(any(windows, target_os = "macos"))]
pub fn database_dir() -> PathBuf {
    crate::bundled_clamav::database_dir()
}

/// Ordner der Signaturen (Linux).
#[cfg(target_os = "linux")]
pub fn database_dir() -> PathBuf {
    if let Some(p) = paths::dev_override("VIGIL_CLAMAV_DB") {
        return p;
    }
    fs::read_to_string("/etc/clamav/freshclam.conf")
        .ok()
        .and_then(|t| {
            t.lines()
                .map(str::trim)
                .filter(|l| !l.starts_with('#'))
                .filter_map(|l| l.strip_prefix("DatabaseDirectory"))
                .map(|v| v.trim().to_string())
                .rfind(|v| !v.is_empty())
        })
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/var/lib/clamav"))
}

/// Liest Version und Erstellungszeit aus dem Kopf einer .cvd/.cld-Datei,
/// z. B. `ClamAV-VDB:22 Oct 2026 06-24 +0000:28161:355787:90:…`.
pub fn parse_cvd_header(header: &str) -> Option<(u64, DateTime<FixedOffset>)> {
    let rest = header.strip_prefix("ClamAV-VDB:")?;
    let mut parts = rest.split(':');
    let date = parts.next()?.trim();
    let version: u64 = parts.next()?.trim().parse().ok()?;
    let dt = DateTime::parse_from_str(date, "%d %b %Y %H-%M %z").ok()?;
    Some((version, dt))
}

/// Liest die Kopfzeile einer Datenbankdatei.
fn read_header(p: &PathBuf) -> Option<(u64, DateTime<FixedOffset>)> {
    let mut buf = [0u8; 512];
    let mut f = File::open(p).ok()?;
    let n = f.read(&mut buf).ok()?;
    parse_cvd_header(&String::from_utf8_lossy(&buf[..n]))
}

/// Stand der täglichen Signaturen (daily.cld oder daily.cvd, die neuere zählt).
/// `None`, wenn keine Signaturen gefunden werden.
pub fn signature_info() -> Option<SignatureInfo> {
    let dir = database_dir();
    let (version, date) = ["daily.cld", "daily.cvd"]
        .iter()
        .filter_map(|n| read_header(&dir.join(n)))
        .max_by_key(|(v, _)| *v)?;
    let age = Local::now().signed_duration_since(date.with_timezone(&Local));
    let age_hours = (age.num_minutes().max(0) as f64 / 60.0 * 10.0).round() / 10.0;
    Some(SignatureInfo {
        version,
        date: date.with_timezone(&Local).to_rfc3339_opts(chrono::SecondsFormat::Secs, false),
        age_hours,
        engine: engine_version(),
    })
}

/// Stunden seit der letzten Suche nach neuen Virendaten. Linux: Änderungszeit des
/// Datenbankordners (freshclam legt bei jeder Suche dort Dateien an oder ändert sie).
/// Windows und macOS: letzter Eintrag im Protokoll von freshclam.
pub fn hours_since_check() -> Option<f64> {
    #[cfg(target_os = "linux")]
    let checked: DateTime<Local> = fs::metadata(database_dir()).and_then(|m| m.modified()).ok()?.into();
    #[cfg(any(windows, target_os = "macos"))]
    let checked = DateTime::parse_from_rfc3339(&crate::bundled_clamav::last_check()?).ok()?.with_timezone(&Local);
    Some(Local::now().signed_duration_since(checked).num_minutes().max(0) as f64 / 60.0)
}

/// Bewertung des Signaturalters für den Systemcheck. Alte Signaturen sind nur dann ein
/// Problem, wenn seit über 24 Stunden nicht mehr nach neuen gesucht wurde: Hat freshclam
/// gerade nachgesehen, hat ClamAV schlicht noch nichts Neues veröffentlicht, und der Nutzer
/// kann nichts tun. Ab 7 Tagen gilt es immer als kritisch, falls freshclam zwar läuft,
/// aber nichts laden kann.
pub fn signature_status(age_hours: f64, hours_since_check: Option<f64>) -> (CheckStatus, Text) {
    if age_hours > 7.0 * 24.0 {
        let days = age_hours / 24.0;
        return (CheckStatus::Critical, tr!("Virensignaturen sind {:.0} Tage alt", "Virus signatures are {:.0} days old", days));
    }
    if age_hours <= 48.0 {
        return (CheckStatus::Ok, tr!("Virensignaturen sind aktuell", "Virus signatures are up to date"));
    }
    match hours_since_check {
        Some(h) if h <= 24.0 => (
            CheckStatus::Ok,
            tr!(
                "Virensignaturen sind auf dem neuesten Stand (ClamAV hat noch keine neuen veröffentlicht)",
                "Virus signatures are the latest available (ClamAV has not published newer ones yet)"
            ),
        ),
        _ => (CheckStatus::Warn, tr!("Virensignaturen sind {:.0} Stunden alt", "Virus signatures are {:.0} hours old", age_hours)),
    }
}

/// Version von ClamAV (z. B. `1.5.4`): über clamd, sonst `clamscan --version`.
/// clamd antwortet mit `COMMAND UNAVAILABLE`, wenn `EnableVersionCommand` aus ist;
/// dann gilt die Antwort als fehlend und `clamscan` wird gefragt.
pub fn engine_version() -> Option<String> {
    let sock = clamd::clamd_socket();
    clamd::version(&sock).ok().and_then(|t| parse_engine_version(&t)).or_else(|| {
        cmd::run(&engine::clamscan_path(), &["--version"], Duration::from_secs(30))
            .ok()
            .filter(|o| o.success())
            .and_then(|o| parse_engine_version(&o.stdout))
    })
}

/// Liest die Version aus `ClamAV 1.5.4/28161/Thu Oct 22 06:24:00 2026`.
fn parse_engine_version(text: &str) -> Option<String> {
    let v = text.trim().strip_prefix("ClamAV ")?.split('/').next()?.trim().to_string();
    (!v.is_empty()).then_some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_status_rates_age_by_last_check() {
        // frisch
        assert_eq!(signature_status(10.0, Some(1.0)).0, CheckStatus::Ok);
        // alt, aber gerade nachgesehen: ClamAV hat nichts Neues, kein Grund zur Warnung
        assert_eq!(signature_status(72.0, Some(0.1)).0, CheckStatus::Ok);
        // alt und seit über 24 Stunden nicht nachgesehen
        assert_eq!(signature_status(72.0, Some(30.0)).0, CheckStatus::Warn);
        // alt und Zeitpunkt der Suche unbekannt
        assert_eq!(signature_status(72.0, None).0, CheckStatus::Warn);
        // über 7 Tage ist immer kritisch
        assert_eq!(signature_status(8.0 * 24.0, Some(0.1)).0, CheckStatus::Critical);
    }
}
