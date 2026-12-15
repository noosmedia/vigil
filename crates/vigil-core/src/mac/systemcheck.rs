//! Systemcheck unter macOS (Gegenstück zu `systemcheck.rs` unter Linux): Virensignaturen,
//! Vigil-Dienst und clamd, Softwareupdates, Firewall, FileVault, Gatekeeper,
//! Systemintegritätsschutz, Festplattenvollzugriff und offene Ports. Abfragen laufen über die
//! Bordwerkzeuge von macOS mit festen Pfaden. Ergebnis in system.json, Fortschritt als Auftrag in
//! state.json (gleiches Format wie unter Linux, ohne Härtungsindex).

use crate::clamd;
use crate::cmd::{self, CmdOutput};
use crate::fsutil;
use crate::i18n::Text;
use crate::paths;
use crate::state::{new_job, StateWriter};
use crate::sysinfo;
use crate::tr;
use crate::types::{Category, CheckItem, CheckStatus, Fix, Job, JobKind, Phase, SystemReport, Trigger};
use std::path::Path;
use std::time::Duration;

/// Ein Prüfschritt liefert einen oder mehrere Prüfpunkte.
type CheckFn = fn() -> Vec<CheckItem>;

const T_SHORT: Duration = Duration::from_secs(90);
/// Die Suche nach Softwareupdates kann einige Minuten dauern.
const T_UPDATES: Duration = Duration::from_secs(10 * 60);

/// Liest system.json (`None`, wenn noch kein Systemcheck lief).
pub fn read_system() -> Result<Option<SystemReport>, Text> {
    fsutil::read_json(&paths::system_path())
}

fn item(id: &str, category: Category, status: CheckStatus, title: Text, detail: Text) -> CheckItem {
    CheckItem {
        id: id.into(),
        category,
        status,
        title: title.de_text(),
        title_en: title.en_text(),
        detail: detail.de_text(),
        detail_en: detail.en_text(),
        fix: None,
        list: Vec::new(),
        list_en: Vec::new(),
    }
}

/// Setzt die Liste; Einträge ohne Übersetzung sind in beiden Sprachen gleich.
fn set_list(i: &mut CheckItem, list: Vec<Text>) {
    i.list = list.iter().map(|t| t.de.clone()).collect();
    i.list_en = list.into_iter().map(|t| t.en).collect();
}

fn fix(action: &str, label: Text) -> Option<Fix> {
    Some(Fix { action: action.into(), label: label.de, label_en: label.en })
}

fn not_checked(id: &str, cat: Category, what: &Text, why: &Text) -> CheckItem {
    let why = Text::new(why.de.trim(), why.en.trim());
    item(id, cat, CheckStatus::Info, tr!("{}: konnte nicht geprüft werden", "{}: could not be checked", *what), why)
}

/// Führt ein Bordwerkzeug mit festem Pfad aus.
fn tool(path: &str, args: &[&str], timeout: Duration) -> Result<CmdOutput, Text> {
    cmd::run(Path::new(path), args, timeout)
}

/// stdout und stderr zusammen (manche Werkzeuge schreiben ihre Antwort nach stderr).
fn all_output(o: &CmdOutput) -> String {
    format!("{}\n{}", o.stdout, o.stderr)
}

pub fn run_systemcheck(trigger: Trigger) -> Job {
    let mut writer = StateWriter::new();
    let mut job = new_job(JobKind::Systemcheck, trigger, Vec::new());
    let steps: [(Text, CheckFn); 9] = [
        (tr!("Virensignaturen", "Virus signatures"), check_signatures),
        (tr!("Vigil-Dienst und ClamAV", "Vigil service and ClamAV"), check_services),
        (tr!("Festplattenvollzugriff", "Full Disk Access"), check_full_disk_access),
        (tr!("Softwareupdates", "Software updates"), check_updates),
        (tr!("Firewall", "Firewall"), check_firewall),
        (tr!("Gatekeeper", "Gatekeeper"), check_gatekeeper),
        (tr!("Systemintegritätsschutz", "System Integrity Protection"), check_sip),
        (tr!("Verschlüsselung (FileVault)", "Encryption (FileVault)"), check_filevault),
        (tr!("Offene Ports", "Open ports"), check_ports),
    ];
    job.total = steps.len() as u64;
    job.counted = true;
    writer.force(&job);

    let mut items = Vec::new();
    for (label, f) in steps {
        job.set_current(Some(&label));
        writer.force(&job);
        items.extend(f());
        job.scanned += 1;
    }

    let report = SystemReport { checked_at: crate::now_rfc3339(), signatures: sysinfo::signature_info(), hardening_index: None, items };
    job.set_current(None);
    job.finished_at = Some(crate::now_rfc3339());
    match fsutil::write_json(&paths::system_path(), &report, 0o644) {
        Ok(()) => {
            let warn = report.items.iter().filter(|i| i.status == CheckStatus::Warn).count();
            let crit = report.items.iter().filter(|i| i.status == CheckStatus::Critical).count();
            job.phase = Phase::Finished;
            let warnings = match warn {
                1 => tr!("1 Warnung", "1 warning"),
                n => tr!("{} Warnungen", "{} warnings", n),
            };
            job.set_message(&tr!("Systemcheck abgeschlossen: {} kritisch, {}.", "System check finished: {} critical, {}.", crit, warnings));
        }
        Err(e) => {
            job.phase = Phase::Failed;
            job.set_message(&tr!("Der Systemcheck konnte nicht gespeichert werden: {}", "Could not save the system check: {}", e));
        }
    }
    writer.force(&job);
    job
}

// ---------------------------------------------------------------------------
// Signaturen (wie unter Linux)
// ---------------------------------------------------------------------------

fn check_signatures() -> Vec<CheckItem> {
    let upd = fix("update-signatures", tr!("Signaturen aktualisieren", "Update signatures"));
    let mut it = match sysinfo::signature_info() {
        None => {
            let dir = sysinfo::database_dir();
            let mut i = item(
                "signatures",
                Category::Schutz,
                CheckStatus::Critical,
                tr!("Keine Virensignaturen gefunden", "No virus signatures found"),
                tr!(
                    "Im Ordner {} liegen keine Signaturen. Ohne Signaturen erkennt ClamAV nichts.",
                    "There are no signatures in the folder {}. Without signatures ClamAV detects nothing.",
                    dir.display()
                ),
            );
            i.fix = upd;
            return vec![i];
        }
        Some(s) => {
            let (status, title) = sysinfo::signature_status(s.age_hours, sysinfo::hours_since_check());
            let engine = s.engine.clone().map(Text::same).unwrap_or_else(|| tr!("unbekannt", "unknown"));
            item(
                "signatures",
                Category::Schutz,
                status,
                title,
                tr!("Version {} vom {}, ClamAV {}.", "Version {} from {}, ClamAV {}.", s.version, s.date, engine),
            )
        }
    };
    if it.status != CheckStatus::Ok {
        it.fix = upd;
    }
    vec![it]
}

// ---------------------------------------------------------------------------
// Vigil-Dienst und clamd
// ---------------------------------------------------------------------------

fn check_services() -> Vec<CheckItem> {
    if clamd::ping(&clamd::clamd_socket()) {
        return vec![item(
            "services",
            Category::Schutz,
            CheckStatus::Ok,
            tr!("Vigil-Dienst und ClamAV laufen", "Vigil service and ClamAV are running"),
            tr!("Der Prüfdienst clamd ist bereit.", "The scanning service clamd is ready."),
        )];
    }
    let mut i = item(
        "services",
        Category::Schutz,
        CheckStatus::Warn,
        tr!("Der Prüfdienst von ClamAV läuft nicht", "The ClamAV scanning service is not running"),
        tr!(
            "Ohne clamd sind Prüfungen deutlich langsamer. Beim ersten Start lädt Vigil zuerst die Virendaten, das kann einige Minuten dauern.",
            "Without clamd scans are much slower. On first start Vigil downloads the virus data first, which can take a few minutes."
        ),
    );
    i.fix = fix("services-enable", tr!("Dienst neu starten", "Restart service"));
    vec![i]
}

// ---------------------------------------------------------------------------
// Festplattenvollzugriff
// ---------------------------------------------------------------------------

/// Ohne „Festplattenvollzugriff“ verweigert macOS dem Dienst geschützte Ordner (Mail,
/// Nachrichten, Safari, Teile der Benutzerordner); diese Dateien bleiben dann ungeprüft.
/// Prüfung: Die Datenbank der Datenschutzfreigaben ist nur mit Festplattenvollzugriff lesbar.
fn check_full_disk_access() -> Vec<CheckItem> {
    let probe = Path::new("/Library/Application Support/com.apple.TCC/TCC.db");
    match std::fs::File::open(probe) {
        Ok(_) => vec![item(
            "full-disk-access",
            Category::Schutz,
            CheckStatus::Ok,
            tr!("Festplattenvollzugriff ist erteilt", "Full Disk Access is granted"),
            tr!("Vigil kann auch geschützte Ordner prüfen.", "Vigil can also scan protected folders."),
        )],
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let what = tr!("Festplattenvollzugriff", "Full Disk Access");
            vec![not_checked("full-disk-access", Category::Schutz, &what, &Text::same(e.to_string()))]
        }
        Err(_) => {
            let mut i = item(
                "full-disk-access",
                Category::Schutz,
                CheckStatus::Warn,
                tr!("Festplattenvollzugriff fehlt", "Full Disk Access is missing"),
                tr!(
                    "Ohne diese Freigabe lässt macOS Vigil geschützte Ordner (z. B. Mail, Nachrichten, Safari) nicht prüfen. In den Systemeinstellungen unter Datenschutz & Sicherheit → Festplattenvollzugriff „vigil-helper“ hinzufügen und einschalten. Der Helfer liegt in /Library/Application Support/Vigil/lib.",
                    "Without this permission macOS does not let Vigil scan protected folders (e.g. Mail, Messages, Safari). In System Settings under Privacy & Security → Full Disk Access, add and turn on “vigil-helper”. The helper is in /Library/Application Support/Vigil/lib."
                ),
            );
            i.fix = fix("open-privacy-settings", tr!("Einstellung öffnen", "Open setting"));
            vec![i]
        }
    }
}

// ---------------------------------------------------------------------------
// Softwareupdates
// ---------------------------------------------------------------------------

/// Titel offener Updates aus `softwareupdate -l` (Zeilen `* Label: …`, danach `Title: …`).
pub fn parse_softwareupdate(out: &str) -> Vec<String> {
    let mut list = Vec::new();
    let mut label: Option<String> = None;
    for line in out.lines() {
        let t = line.trim();
        if let Some(l) = t.strip_prefix("* Label:") {
            if let Some(prev) = label.take() {
                list.push(prev);
            }
            label = Some(l.trim().to_string());
        } else if let Some(rest) = t.strip_prefix("Title:") {
            let title = rest.split(',').next().unwrap_or("").trim();
            let version = rest.split(',').find_map(|p| p.trim().strip_prefix("Version:")).map(str::trim);
            if !title.is_empty() {
                label = Some(match version {
                    Some(v) if !v.is_empty() && !title.contains(v) => format!("{title} {v}"),
                    _ => title.to_string(),
                });
            }
            if let Some(l) = label.take() {
                list.push(l);
            }
        }
    }
    if let Some(l) = label {
        list.push(l);
    }
    list
}

fn check_updates() -> Vec<CheckItem> {
    let what = tr!("Softwareupdates", "Software updates");
    let open = fix("open-update-manager", tr!("Softwareupdate öffnen", "Open Software Update"));
    let out = match tool("/usr/sbin/softwareupdate", &["-l"], T_UPDATES) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("updates", Category::Updates, &what, &e)],
    };
    let text = all_output(&out);
    let list = parse_softwareupdate(&text);
    if list.is_empty() {
        if text.contains("No new software available") || out.success() {
            return vec![item(
                "updates",
                Category::Updates,
                CheckStatus::Ok,
                tr!("macOS ist aktuell", "macOS is up to date"),
                tr!("Softwareupdate meldet keine offenen Updates.", "Software Update reports no pending updates."),
            )];
        }
        return vec![not_checked("updates", Category::Updates, &what, &out.error_text())];
    }
    let mut i = item(
        "updates",
        Category::Updates,
        CheckStatus::Warn,
        match list.len() {
            1 => tr!("1 Update steht aus", "1 update is pending"),
            n => tr!("{} Updates stehen aus", "{} updates are pending", n),
        },
        tr!(
            "Updates schließen Sicherheitslücken. Installieren über Systemeinstellungen → Allgemein → Softwareupdate.",
            "Updates close security holes. Install them via System Settings → General → Software Update."
        ),
    );
    set_list(&mut i, list.into_iter().map(Text::same).collect());
    i.fix = open;
    vec![i]
}

// ---------------------------------------------------------------------------
// Firewall
// ---------------------------------------------------------------------------

/// Zustand aus `socketfilterfw --getglobalstate` („… (State = 1)“): 0 aus, 1 an, 2 alles blockieren.
pub fn parse_firewall_state(out: &str) -> Option<u8> {
    let rest = out.split("State =").nth(1)?;
    rest.trim().trim_end_matches(')').trim().chars().next()?.to_digit(10).map(|d| d as u8)
}

fn check_firewall() -> Vec<CheckItem> {
    let what = tr!("Firewall", "Firewall");
    let out = match tool("/usr/libexec/ApplicationFirewall/socketfilterfw", &["--getglobalstate"], T_SHORT) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("firewall", Category::Netz, &what, &e)],
    };
    let text = all_output(&out);
    let state = parse_firewall_state(&text).or_else(|| {
        if text.contains("enabled") {
            Some(1)
        } else if text.contains("disabled") {
            Some(0)
        } else {
            None
        }
    });
    match state {
        Some(s) if s >= 1 => vec![item(
            "firewall",
            Category::Netz,
            CheckStatus::Ok,
            tr!("Firewall ist eingeschaltet", "Firewall is turned on"),
            tr!("Die Firewall von macOS filtert eingehende Verbindungen.", "The macOS firewall filters incoming connections."),
        )],
        Some(_) => {
            let mut i = item(
                "firewall",
                Category::Netz,
                CheckStatus::Warn,
                tr!("Firewall ist ausgeschaltet", "Firewall is turned off"),
                tr!(
                    "Eingehende Verbindungen werden nicht gefiltert. Beim Einschalten erlaubt macOS weiterhin signierte Programme.",
                    "Incoming connections are not filtered. When turned on, macOS still allows signed apps."
                ),
            );
            i.fix = fix("firewall-enable", tr!("Firewall einschalten", "Turn on firewall"));
            vec![i]
        }
        None => vec![not_checked("firewall", Category::Netz, &what, &Text::same(text.trim().to_string()))],
    }
}

// ---------------------------------------------------------------------------
// Gatekeeper, SIP, FileVault
// ---------------------------------------------------------------------------

fn check_gatekeeper() -> Vec<CheckItem> {
    let what = tr!("Gatekeeper", "Gatekeeper");
    let out = match tool("/usr/sbin/spctl", &["--status"], T_SHORT) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("gatekeeper", Category::Haertung, &what, &e)],
    };
    let text = all_output(&out);
    if text.contains("assessments enabled") {
        return vec![item(
            "gatekeeper",
            Category::Haertung,
            CheckStatus::Ok,
            tr!("Gatekeeper ist eingeschaltet", "Gatekeeper is turned on"),
            tr!("macOS prüft Programme vor dem ersten Start.", "macOS checks apps before their first launch."),
        )];
    }
    if text.contains("assessments disabled") {
        return vec![item(
            "gatekeeper",
            Category::Haertung,
            CheckStatus::Warn,
            tr!("Gatekeeper ist ausgeschaltet", "Gatekeeper is turned off"),
            tr!(
                "macOS startet Programme ohne Prüfung der Herkunft. Einschalten im Terminal mit „sudo spctl --global-enable“.",
                "macOS launches apps without checking where they come from. Turn it on in Terminal with “sudo spctl --global-enable”."
            ),
        )];
    }
    vec![not_checked("gatekeeper", Category::Haertung, &what, &Text::same(text.trim().to_string()))]
}

fn check_sip() -> Vec<CheckItem> {
    let what = tr!("Systemintegritätsschutz", "System Integrity Protection");
    let out = match tool("/usr/bin/csrutil", &["status"], T_SHORT) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("sip", Category::Haertung, &what, &e)],
    };
    let text = all_output(&out);
    if text.contains("status: enabled") {
        return vec![item(
            "sip",
            Category::Haertung,
            CheckStatus::Ok,
            tr!("Systemintegritätsschutz ist eingeschaltet", "System Integrity Protection is turned on"),
            tr!("Systemdateien von macOS sind vor Änderungen geschützt.", "macOS system files are protected against changes."),
        )];
    }
    if text.contains("status: disabled") {
        return vec![item(
            "sip",
            Category::Haertung,
            CheckStatus::Warn,
            tr!("Systemintegritätsschutz ist ausgeschaltet", "System Integrity Protection is turned off"),
            tr!(
                "Schadprogramme mit Administratorrechten können Systemdateien verändern. Einschalten nur im Wiederherstellungsmodus mit „csrutil enable“.",
                "Malware with administrator rights can change system files. It can only be turned on in Recovery mode with “csrutil enable”."
            ),
        )];
    }
    vec![not_checked("sip", Category::Haertung, &what, &Text::same(text.trim().to_string()))]
}

fn check_filevault() -> Vec<CheckItem> {
    let what = tr!("FileVault", "FileVault");
    let out = match tool("/usr/bin/fdesetup", &["status"], T_SHORT) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("filevault", Category::Haertung, &what, &e)],
    };
    let text = all_output(&out);
    if text.contains("FileVault is On") {
        return vec![item(
            "filevault",
            Category::Haertung,
            CheckStatus::Ok,
            tr!("Startvolume ist verschlüsselt", "Startup disk is encrypted"),
            tr!("FileVault schützt die Daten auf diesem Mac.", "FileVault protects the data on this Mac."),
        )];
    }
    if text.contains("FileVault is Off") {
        let mut i = item(
            "filevault",
            Category::Haertung,
            CheckStatus::Info,
            tr!("Startvolume ist nicht verschlüsselt", "Startup disk is not encrypted"),
            tr!(
                "Bei Verlust oder Diebstahl des Geräts sind die Daten lesbar. Einschalten unter Systemeinstellungen → Datenschutz & Sicherheit → FileVault. Empfohlen für Notebooks.",
                "If the device is lost or stolen, the data can be read. Turn it on under System Settings → Privacy & Security → FileVault. Recommended for laptops."
            ),
        );
        i.fix = fix("open-security-settings", tr!("Einstellung öffnen", "Open setting"));
        return vec![i];
    }
    vec![not_checked("filevault", Category::Haertung, &what, &Text::same(text.trim().to_string()))]
}

// ---------------------------------------------------------------------------
// Offene Ports
// ---------------------------------------------------------------------------

/// Lauschende TCP-Ports aus `lsof -nP -iTCP -sTCP:LISTEN` (ohne Loopback), z. B. `TCP *:5000 (ControlCe)`.
pub fn parse_lsof_listen(out: &str) -> Vec<String> {
    let mut list = Vec::new();
    for line in out.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        let Some(pos) = cols.iter().position(|c| *c == "(LISTEN)") else { continue };
        if pos == 0 || cols.is_empty() {
            continue;
        }
        let addr = cols[pos - 1];
        let Some((host, port)) = addr.rsplit_once(':') else { continue };
        let bare = host.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = bare.split('%').next().unwrap_or(bare).parse::<std::net::IpAddr>() {
            if ip.is_loopback() || ip.is_multicast() {
                continue;
            }
        } else if bare == "localhost" {
            continue;
        }
        let entry = format!("TCP {host}:{port} ({})", cols[0].replace("\\x20", " "));
        if !list.contains(&entry) {
            list.push(entry);
        }
    }
    list
}

fn check_ports() -> Vec<CheckItem> {
    let what = tr!("Offene Ports", "Open ports");
    let out = match tool("/usr/sbin/lsof", &["-nP", "-iTCP", "-sTCP:LISTEN"], T_SHORT) {
        Ok(o) => o,
        Err(e) => return vec![not_checked("ports", Category::Netz, &what, &e)],
    };
    let list = parse_lsof_listen(&out.stdout);
    if list.is_empty() {
        return vec![item(
            "ports",
            Category::Netz,
            CheckStatus::Ok,
            tr!("Keine offenen Ports nach außen", "No ports open to the outside"),
            tr!("Kein Dienst lauscht außerhalb von Loopback.", "No service is listening outside of loopback."),
        )];
    }
    let mut i = item(
        "ports",
        Category::Netz,
        CheckStatus::Info,
        tr!("{} Dienste lauschen im Netzwerk", "{} services are listening on the network", list.len()),
        tr!(
            "Diese Dienste sind von anderen Geräten aus erreichbar, sofern die Firewall sie nicht blockiert.",
            "These services can be reached from other devices unless the firewall blocks them."
        ),
    );
    set_list(&mut i, list.into_iter().map(Text::same).collect());
    vec![i]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn softwareupdate() {
        let out = "Software Update Tool\n\nFinding available software\nSoftware Update found the following new or updated software:\n* Label: macOS Sonoma 14.5-23F79\n\tTitle: macOS Sonoma 14.5, Version: 14.5, Size: 1234K, Recommended: YES, Action: restart,\n* Label: Safari17.5\n\tTitle: Safari, Version: 17.5, Size: 100K, Recommended: YES,\n";
        assert_eq!(parse_softwareupdate(out), vec!["macOS Sonoma 14.5", "Safari 17.5"]);
        assert!(parse_softwareupdate("No new software available.").is_empty());
    }

    #[test]
    fn firewall() {
        assert_eq!(parse_firewall_state("Firewall is enabled. (State = 1)"), Some(1));
        assert_eq!(parse_firewall_state("Firewall is disabled. (State = 0)"), Some(0));
        assert_eq!(parse_firewall_state("Firewall is blocking all non-essential incoming connections. (State = 2)"), Some(2));
    }

    #[test]
    fn lsof() {
        let out = "COMMAND   PID USER   FD   TYPE DEVICE SIZE/OFF NODE NAME\n\
                   ControlCe 512 nutzer 10u IPv4 0x1 0t0 TCP *:5000 (LISTEN)\n\
                   cupsd     99 root    5u IPv6 0x2 0t0 TCP [::1]:631 (LISTEN)\n\
                   cupsd     99 root    6u IPv4 0x3 0t0 TCP 127.0.0.1:631 (LISTEN)\n\
                   rapportd  400 nutzer 7u IPv6 0x4 0t0 TCP *:49152 (LISTEN)\n";
        assert_eq!(parse_lsof_listen(out), vec!["TCP *:5000 (ControlCe)", "TCP *:49152 (rapportd)"]);
    }
}
