//! Mitgeliefertes ClamAV unter macOS: Programme und Bibliotheken unter
//! `/Library/Application Support/Vigil/lib/clamav` (aus dem offiziellen, von Cisco Talos
//! signierten Paket; beim Bau so angepasst, dass sie ihre Bibliotheken neben sich finden),
//! Konfiguration und Virendaten unter `/Library/Application Support/Vigil/clamav`.
//! clamd läuft als Kindprozess des Vigil-Dienstes und lauscht nur auf einem Unix-Socket;
//! freshclam ruft der Dienst im eingestellten Abstand auf (wie unter Windows).
//! Eine vom Benutzer selbst installierte ClamAV-Fassung (`/usr/local/clamav`) bleibt unberührt.

use crate::cmd::{self, CmdOutput};
use crate::fsutil;
use crate::i18n::Text;
use crate::paths;
use crate::tr;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// Unix-Socket von clamd (ohne Leerzeichen, damit ihn auch ältere Werkzeuge lesen).
pub const CLAMD_SOCKET: &str = "/var/run/vigil-clamd.sock";

/// Wartezeit auf einen Lauf von freshclam (erste Virendaten sind rund 350 MB groß).
pub const FRESHCLAM_TIMEOUT: Duration = Duration::from_secs(30 * 60);

/// Programme und Bibliotheken von ClamAV (`<lib>/clamav`).
pub fn program_dir() -> PathBuf {
    paths::lib_dir().join("clamav")
}

/// Konfiguration, Protokolle und Virendaten (`<data>/clamav`).
pub fn data_dir() -> PathBuf {
    paths::data_dir().join("clamav")
}

/// Ordner der Virendaten. Im Testbetrieb überschreibt `VIGIL_CLAMAV_DB` (wie unter Linux).
pub fn database_dir() -> PathBuf {
    paths::dev_override("VIGIL_CLAMAV_DB").unwrap_or_else(|| data_dir().join("db"))
}

pub fn clamd_conf() -> PathBuf {
    data_dir().join("clamd.conf")
}

pub fn freshclam_conf() -> PathBuf {
    data_dir().join("freshclam.conf")
}

/// Protokoll von freshclam (für den Zeitpunkt der letzten Suche).
pub fn freshclam_log() -> PathBuf {
    data_dir().join("freshclam.log")
}

pub fn clamd_exe() -> PathBuf {
    program_dir().join("sbin").join("clamd")
}

pub fn clamscan_exe() -> PathBuf {
    program_dir().join("bin").join("clamscan")
}

pub fn freshclam_exe() -> PathBuf {
    program_dir().join("bin").join("freshclam")
}

/// Bibliotheken von ClamAV. libclamav lädt die RAR-Unterstützung zur Laufzeit und sucht sie
/// zuerst in `LD_LIBRARY_PATH` (wertet ClamAV selbst aus, nicht der Lader von macOS), danach
/// fest unter `/usr/local/clamav/lib`. Deshalb setzt Vigil diese Variable bei jedem Aufruf.
pub fn lib_dir() -> PathBuf {
    program_dir().join("lib")
}

/// Umgebung für clamd, clamscan und freshclam. `CVD_CERTS_DIR` ist nötig, weil freshclam
/// neue Virendaten mit einer eigenen Engine probeweise lädt, die CVDCertsDirectory aus der
/// Einstellungsdatei nicht übernimmt (libfreshclam `fc_test_database`); ohne die Variable
/// sucht sie die Zertifikate unter /usr/local/clamav/etc/certs.
pub fn env() -> [(&'static str, String); 2] {
    [
        ("LD_LIBRARY_PATH", lib_dir().to_string_lossy().into_owned()),
        ("CVD_CERTS_DIR", certs_dir().to_string_lossy().into_owned()),
    ]
}

/// Ordner mit den Zertifikaten, mit denen ClamAV die Virendaten prüft.
pub fn certs_dir() -> PathBuf {
    program_dir().join("certs")
}

/// Zusätzliche Parameter für clamscan: eigene Virendaten, Zertifikate und Bibliotheksordner.
pub fn clamscan_args(c: &mut Command) {
    c.envs(env());
    c.arg(format!("--database={}", database_dir().display()));
    c.arg(format!("--cvdcertsdir={}", certs_dir().display()));
}

/// Liest einen Wert aus einer ClamAV-Konfiguration (`Schlüssel Wert`, der letzte gilt).
pub fn conf_value(text: &str, key: &str) -> Option<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let mut it = l.splitn(2, char::is_whitespace);
            let k = it.next()?;
            let v = it.next()?.trim();
            let v = v.trim_matches('"');
            (k == key && !v.is_empty()).then(|| v.to_string())
        })
        .next_back()
}

/// Schreibt clamd.conf und freshclam.conf neu (Vigil verwaltet beide vollständig) und legt die
/// Ordner an. Der Dienst ruft das bei jedem Start auf, set-config beim Ändern des Abstands.
/// Pfade stehen in Anführungszeichen, weil „Application Support“ ein Leerzeichen enthält.
/// clamd und freshclam laufen als root (wie unter Windows als LocalSystem); deshalb
/// `DatabaseOwner root`, sonst sucht freshclam den Benutzer `clamav`, den es unter macOS nicht gibt.
pub fn write_configs(interval_hours: u32) -> Result<(), Text> {
    fsutil::ensure_dir(&data_dir(), 0o755)?;
    fsutil::ensure_dir(&database_dir(), 0o755)?;
    let db = database_dir();
    let data = data_dir();
    let clamd = format!(
        "# Von Vigil geschrieben. Bitte nicht von Hand ändern.\n\
         LocalSocket {CLAMD_SOCKET}\n\
         LocalSocketMode 666\n\
         FixStaleSocket yes\n\
         DatabaseDirectory \"{db}\"\n\
         CVDCertsDirectory \"{certs}\"\n\
         LogFile \"{log}\"\n\
         LogFileMaxSize 2M\n\
         LogTime yes\n\
         LogRotate yes\n\
         StreamMaxLength 26M\n\
         MaxThreads 12\n\
         SelfCheck 3600\n\
         Foreground yes\n",
        db = db.display(),
        certs = certs_dir().display(),
        log = data.join("clamd.log").display(),
    );
    let checks = 24 / interval_hours.clamp(1, 24);
    let freshclam = format!(
        "# Von Vigil geschrieben. Bitte nicht von Hand ändern.\n\
         DatabaseDirectory \"{db}\"\n\
         CVDCertsDirectory \"{certs}\"\n\
         DatabaseOwner root\n\
         UpdateLogFile \"{log}\"\n\
         LogFileMaxSize 2M\n\
         LogTime yes\n\
         LogRotate yes\n\
         DatabaseMirror database.clamav.net\n\
         Checks {checks}\n\
         NotifyClamd \"{clamd_conf}\"\n",
        db = db.display(),
        certs = certs_dir().display(),
        log = freshclam_log().display(),
        clamd_conf = clamd_conf().display(),
    );
    fsutil::write_atomic(&clamd_conf(), clamd.as_bytes(), 0o644)?;
    fsutil::write_atomic(&freshclam_conf(), freshclam.as_bytes(), 0o644)?;
    Ok(())
}

/// Liegen schon Virendaten vor (main und daily)?
pub fn has_database() -> bool {
    let db = database_dir();
    let any = |names: &[&str]| names.iter().any(|n| db.join(n).is_file());
    any(&["main.cvd", "main.cld"]) && any(&["daily.cvd", "daily.cld"])
}

/// Führt freshclam einmal aus (lädt neue Virendaten, meldet clamd das Neuladen).
pub fn run_freshclam() -> Result<CmdOutput, Text> {
    let conf = format!("--config-file={}", freshclam_conf().display());
    if !freshclam_exe().is_file() {
        return Err(tr!(
            "freshclam fehlt ({}). Bitte Vigil in der App neu einrichten.",
            "freshclam is missing ({}). Please set up Vigil again in the app.",
            freshclam_exe().display()
        ));
    }
    let env = env();
    let pairs: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
    cmd::run_env(&freshclam_exe(), &[&conf, "--stdout", "--no-warnings"], &pairs, FRESHCLAM_TIMEOUT)
}

/// Zeitpunkt der letzten Suche von freshclam aus dessen Protokoll (RFC 3339), sonst `None`.
pub fn last_check() -> Option<String> {
    let text = std::fs::read_to_string(freshclam_log()).ok()?;
    let t = text.lines().rev().find_map(|l| {
        let stamp = l.split(" -> ").next()?.trim();
        chrono::NaiveDateTime::parse_from_str(stamp, "%a %b %e %H:%M:%S %Y").ok()
    })?;
    let local = t.and_local_timezone(chrono::Local).single()?;
    Some(local.to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
}
