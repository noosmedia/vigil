//! Vigil-Dienst unter macOS (`vigil-helper mac-service`, gestartet von launchd als root über
//! `/Library/LaunchDaemons/de.vigil.service.plist`). Übernimmt wie der Windows-Dienst, was unter
//! Linux systemd und polkit erledigen:
//!
//! - clamd aus dem mitgelieferten ClamAV starten und bei Ausfall neu starten; fehlen noch
//!   Virendaten, lädt freshclam sie zuerst.
//! - Zeitplan: alle 30 s fällige Aufgaben ermitteln (`schedule::take_due`) und als Kindprozess
//!   `vigil-helper …` mit niedriger Priorität starten; Virendaten lädt freshclam direkt.
//! - Unix-Socket `/var/run/vigil-helper.sock`: Prüfbefehle der App (wie `vigil-scan` unter
//!   Linux) ohne Passwortabfrage ausführen. Alle anderen Befehle lehnt der Dienst ab.
//!
//! Dazu `mac-setup` (Einrichtung aus dem App-Bundle) und `mac-remove` (Entfernen), beide mit
//! Administratorrechten über die Passwortabfrage von macOS.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};
use vigil_core::i18n::Text;
use vigil_core::mac::clamav;
use vigil_core::mac::service::{PipeRequest, PipeResponse, MAX_REQUEST, SERVICE_LABEL, SERVICE_PLIST, SOCKET_PATH};
use vigil_core::{config, extrasigs, fsutil, lock, paths, schedule, tr};

// ---------------------------------------------------------------------------
// Protokoll
// ---------------------------------------------------------------------------

/// `/Library/Application Support/Vigil/service.log`, höchstens 1 MB (dann `service.log.1`).
fn log(msg: &str) {
    let p = paths::data_dir().join("service.log");
    if std::fs::metadata(&p).map(|m| m.len() > 1024 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&p, paths::data_dir().join("service.log.1"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
        let _ = writeln!(f, "{} {}", vigil_core::now_rfc3339(), msg);
    }
}

fn stopping() -> bool {
    vigil_core::TERMINATE.load(Ordering::Relaxed)
}

/// Wartet bis zu `d`, bricht früher ab, wenn der Dienst endet. `true` bei Ende.
fn sleep_or_stop(d: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < d {
        if stopping() {
            return true;
        }
        thread::sleep(Duration::from_millis(250));
    }
    stopping()
}

// ---------------------------------------------------------------------------
// Kindprozesse
// ---------------------------------------------------------------------------

fn helper_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| paths::lib_dir().join("vigil-helper"))
}

/// Startet `vigil-helper --lang <lang> <args…>` und wartet auf das Ende.
fn run_helper(lang: &str, args: &[String], low_priority: bool) -> PipeResponse {
    let mut command = Command::new(helper_exe());
    command.arg("--lang").arg(lang).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if low_priority {
        // SAFETY: setpriority ist zwischen fork und exec erlaubt (async-signal-safe)
        unsafe {
            command.pre_exec(|| {
                libc::setpriority(libc::PRIO_PROCESS, 0, 10);
                Ok(())
            });
        }
    }
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return PipeResponse { code: 4, stdout: String::new(), stderr: format!("Der Vigil-Helfer konnte nicht gestartet werden: {e}") },
    };
    let mut out = child.stdout.take().expect("stdout");
    let mut err = child.stderr.take().expect("stderr");
    let t_out = thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let t_err = thread::spawn(move || {
        let mut s = String::new();
        let _ = err.read_to_string(&mut s);
        s
    });
    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(4);
    PipeResponse { code, stdout: t_out.join().unwrap_or_default(), stderr: t_err.join().unwrap_or_default() }
}

// ---------------------------------------------------------------------------
// Vorbereitung: Ordner, Rechte, Konfiguration von ClamAV
// ---------------------------------------------------------------------------

/// Legt alle Ordner mit festen Rechten an und schreibt die Konfiguration von ClamAV.
pub fn prepare() -> Result<(), Text> {
    let dirs: [(PathBuf, u32); 8] = [
        (paths::data_dir(), 0o755),
        (paths::reports_dir(), 0o755),
        (paths::config_dir(), 0o755),
        (clamav::data_dir(), 0o755),
        (clamav::database_dir(), 0o755),
        (paths::quarantine_dir(), 0o700),
        (paths::updates_dir(), 0o700),
        (paths::pro_data_dir(), 0o700),
    ];
    for (dir, mode) in dirs {
        fsutil::ensure_dir(&dir, mode)?;
    }
    let cfg = config::load_config().unwrap_or_default();
    clamav::write_configs(cfg.signature_interval_hours)?;
    let _ = extrasigs::refresh_state(&cfg);
    Ok(())
}

// ---------------------------------------------------------------------------
// Dienstbetrieb
// ---------------------------------------------------------------------------

/// `mac-service`: läuft, bis launchd SIGTERM schickt.
pub fn run_service() -> Result<Text, Text> {
    log(&format!("Vigil-Dienst {} gestartet.", vigil_core::VERSION));
    if let Err(e) = prepare() {
        log(&format!("Vorbereitung unvollständig: {}", e.de_text()));
    }
    let clamd: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
    let mut threads = Vec::new();
    {
        let clamd = Arc::clone(&clamd);
        threads.push(thread::spawn(move || supervise_clamd(&clamd)));
    }
    threads.push(thread::spawn(scheduler));
    let listener = bind_socket()?;
    thread::spawn(move || socket_server(listener));

    while !stopping() {
        thread::sleep(Duration::from_millis(500));
    }
    log("Vigil-Dienst wird beendet.");
    // Laufende Prüfung sauber abbrechen lassen (Bericht wird noch geschrieben)
    if lock::is_job_running() {
        let _ = fsutil::write_atomic(&paths::cancel_path(), b"", 0o644);
        let start = Instant::now();
        while lock::is_job_running() && start.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(250));
        }
    }
    if let Some(mut c) = clamd.lock().ok().and_then(|mut g| g.take()) {
        let _ = c.kill();
        let _ = c.wait();
    }
    for t in threads {
        let _ = t.join();
    }
    let _ = std::fs::remove_file(SOCKET_PATH);
    Ok(tr!("Der Vigil-Dienst wurde beendet.", "The Vigil service has stopped."))
}

/// Hält clamd am Laufen. Ohne Virendaten lädt freshclam sie zuerst (alle 10 Minuten ein Versuch).
fn supervise_clamd(slot: &Mutex<Option<Child>>) {
    let backoff = [10u64, 30, 60, 120, 300];
    let mut failures = 0usize;
    while !stopping() {
        if !clamav::has_database() {
            log("Keine Virendaten vorhanden, freshclam lädt sie.");
            match clamav::run_freshclam() {
                Ok(o) => log(&format!("freshclam beendet (Exit {:?}). {}", o.code, o.stderr.trim())),
                Err(e) => log(&format!("freshclam: {}", e.de_text())),
            }
            if !clamav::has_database() {
                if sleep_or_stop(Duration::from_secs(600)) {
                    return;
                }
                continue;
            }
        }
        let conf = format!("--config-file={}", clamav::clamd_conf().display());
        let spawned = Command::new(clamav::clamd_exe())
            .arg(conf)
            .envs(clamav::env())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let started = Instant::now();
        match spawned {
            Ok(child) => {
                log(&format!("clamd gestartet (PID {}).", child.id()));
                if let Ok(mut g) = slot.lock() {
                    *g = Some(child);
                }
                loop {
                    if stopping() {
                        return;
                    }
                    let exited = slot.lock().ok().and_then(|mut g| g.as_mut().and_then(|c| c.try_wait().ok().flatten()));
                    if let Some(st) = exited {
                        log(&format!("clamd ist beendet ({st})."));
                        break;
                    }
                    thread::sleep(Duration::from_millis(500));
                }
            }
            Err(e) => log(&format!("clamd konnte nicht gestartet werden: {e}")),
        }
        if started.elapsed() > Duration::from_secs(600) {
            failures = 0;
        }
        let wait = backoff[failures.min(backoff.len() - 1)];
        failures += 1;
        if sleep_or_stop(Duration::from_secs(wait)) {
            return;
        }
    }
}

/// Zeitplan: alle 30 s fällige Aufgaben starten, jede in einem eigenen Thread.
fn scheduler() {
    loop {
        let cfg = config::load_config().unwrap_or_default();
        for task in schedule::take_due(&cfg) {
            log(&format!("Zeitplan: {} ({})", task.name, task.args.join(" ")));
            thread::spawn(move || {
                if task.name == schedule::SIGNATURES_TIMER {
                    match clamav::run_freshclam() {
                        Ok(o) => log(&format!("freshclam beendet (Exit {:?}).", o.code)),
                        Err(e) => log(&format!("freshclam: {}", e.de_text())),
                    }
                    let _ = extrasigs::refresh_state(&config::load_config().unwrap_or_default());
                    return;
                }
                let r = run_helper("de", &task.args, true);
                log(&format!("Zeitplan: {} beendet (Exit {}). {}", task.name, r.code, r.stderr.trim()));
            });
        }
        if sleep_or_stop(Duration::from_secs(30)) {
            return;
        }
    }
}

/// Legt den Socket neu an. `/var/run` gehört root, die App kann ihn also nicht vorher anlegen.
/// Rechte 0666: alle Benutzer dürfen Prüfbefehle schicken (wie `vigil-scan` unter Linux).
fn bind_socket() -> Result<UnixListener, Text> {
    let _ = std::fs::remove_file(SOCKET_PATH);
    let l = UnixListener::bind(SOCKET_PATH)
        .map_err(|e| tr!("Der Socket {} konnte nicht angelegt werden: {}", "Could not create the socket {}: {}", SOCKET_PATH, e))?;
    std::fs::set_permissions(SOCKET_PATH, std::fs::Permissions::from_mode(0o666))
        .map_err(|e| tr!("Die Rechte von {} konnten nicht gesetzt werden: {}", "Could not set the permissions of {}: {}", SOCKET_PATH, e))?;
    Ok(l)
}

fn socket_server(listener: UnixListener) {
    for conn in listener.incoming() {
        if stopping() {
            return;
        }
        match conn {
            Ok(s) => {
                thread::spawn(move || handle_client(s));
            }
            Err(e) => {
                log(&format!("Verbindung zum Socket fehlgeschlagen: {e}"));
                thread::sleep(Duration::from_millis(200));
            }
        }
    }
}

/// Liest eine Anfrage, prüft sie und antwortet mit dem Ergebnis des Helfers.
fn handle_client(mut sock: UnixStream) {
    let _ = sock.set_read_timeout(Some(Duration::from_secs(10)));
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    while !buf.contains(&b'\n') && buf.len() <= MAX_REQUEST {
        match sock.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let line = buf.split(|b| *b == b'\n').next().unwrap_or_default();
    let resp = match serde_json::from_slice::<PipeRequest>(line) {
        Err(e) => PipeResponse { code: 2, stdout: String::new(), stderr: format!("Ungültige Anfrage an den Vigil-Dienst: {e}") },
        Ok(req) => {
            let lang = if req.lang == "en" { "en" } else { "de" };
            let cmd = req.args.first().map(String::as_str).unwrap_or_default();
            if !crate::SCAN_COMMANDS.contains(&cmd) || req.args.len() > 300 || req.args.iter().any(|a| a.len() > 4096) {
                let msg: Text = tr!(
                    "Der Befehl {} ist über den Vigil-Dienst nicht erlaubt. Dafür sind Administratorrechte nötig.",
                    "The command {} is not allowed via the Vigil service. It requires administrator rights.",
                    cmd
                );
                PipeResponse { code: 3, stdout: String::new(), stderr: msg.get(vigil_core::i18n::Lang::parse(lang).unwrap_or(vigil_core::i18n::Lang::De)) }
            } else {
                run_helper(lang, &req.args, false)
            }
        }
    };
    if let Ok(data) = serde_json::to_vec(&resp) {
        let _ = sock.write_all(&data);
    }
}

// ---------------------------------------------------------------------------
// Einrichtung und Entfernen (mit Administratorrechten)
// ---------------------------------------------------------------------------

fn launchctl(args: &[&str]) -> Result<vigil_core::cmd::CmdOutput, Text> {
    vigil_core::cmd::run(Path::new("/bin/launchctl"), args, Duration::from_secs(60))
}

/// Kopiert einen Ordnerbaum (nur Ordner, Dateien und Verknüpfungen).
fn copy_tree(src: &Path, dst: &Path) -> Result<(), Text> {
    let err = |p: &Path, e: std::io::Error| tr!("{} konnte nicht kopiert werden: {}", "Could not copy {}: {}", p.display(), e);
    std::fs::create_dir_all(dst).map_err(|e| err(dst, e))?;
    for entry in std::fs::read_dir(src).map_err(|e| err(src, e))? {
        let entry = entry.map_err(|e| err(src, e))?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        let ft = entry.file_type().map_err(|e| err(&from, e))?;
        if ft.is_symlink() {
            let target = std::fs::read_link(&from).map_err(|e| err(&from, e))?;
            std::os::unix::fs::symlink(&target, &to).map_err(|e| err(&from, e))?;
        } else if ft.is_dir() {
            copy_tree(&from, &to)?;
        } else if ft.is_file() {
            std::fs::copy(&from, &to).map_err(|e| err(&from, e))?;
        }
    }
    Ok(())
}

/// Ersetzt `dst` durch eine Kopie von `src` (erst vollständig kopieren, dann umbenennen).
fn replace_tree(src: &Path, dst: &Path) -> Result<(), Text> {
    let tmp = dst.with_extension("neu");
    let old = dst.with_extension("alt");
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::remove_dir_all(&old);
    copy_tree(src, &tmp)?;
    if dst.exists() {
        std::fs::rename(dst, &old)
            .map_err(|e| tr!("{} konnte nicht ersetzt werden: {}", "Could not replace {}: {}", dst.display(), e))?;
    }
    std::fs::rename(&tmp, dst).map_err(|e| tr!("{} konnte nicht ersetzt werden: {}", "Could not replace {}: {}", dst.display(), e))?;
    let _ = std::fs::remove_dir_all(&old);
    Ok(())
}

/// Inhalt der plist des LaunchDaemons.
fn plist() -> String {
    let helper = paths::lib_dir().join("vigil-helper");
    let log = paths::data_dir().join("service-stderr.log");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{SERVICE_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{helper}</string>
        <string>mac-service</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>ExitTimeOut</key>
    <integer>30</integer>
    <key>StandardErrorPath</key>
    <string>{log}</string>
</dict>
</plist>
"#,
        helper = xml_escape(&helper.to_string_lossy()),
        log = xml_escape(&log.to_string_lossy()),
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// `mac-setup --source <Ordner>`: richtet Vigil unter macOS ein oder aktualisiert die
/// Einrichtung. `<Ordner>` ist der Ressourcenordner des App-Bundles mit `vigil-helper` und
/// `clamav/`. Schritte: Dienst anhalten, Helfer und ClamAV nach
/// `/Library/Application Support/Vigil/lib` kopieren, Quarantäne-Kennzeichen von macOS
/// entfernen, Ordner und Konfiguration anlegen, LaunchDaemon schreiben und starten.
pub fn setup(source: &Path) -> Result<Text, Text> {
    // Laufenden Dienst anhalten (Fehler: war nicht eingerichtet)
    let target = format!("system/{SERVICE_LABEL}");
    check_source(source)?;
    let _ = launchctl(&["bootout", &target]);
    install_files(source)?;
    prepare()?;
    fsutil::write_atomic(Path::new(SERVICE_PLIST), plist().as_bytes(), 0o644)?;
    let out = launchctl(&["bootstrap", "system", SERVICE_PLIST])?;
    if !out.success() {
        return Err(tr!("Der Vigil-Dienst konnte nicht gestartet werden: {}", "Could not start the Vigil service: {}", out.error_text()));
    }
    let _ = launchctl(&["enable", &target]);
    Ok(tr!(
        "Vigil ist eingerichtet. Beim ersten Start lädt der Dienst die Virendaten, das kann einige Minuten dauern.",
        "Vigil is set up. On first start the service downloads the virus data, which can take a few minutes."
    ))
}

/// Nach dem Austausch der App (Selbst-Update): Helfer und ClamAV aus der neuen App übernehmen,
/// Ordner und Einstellungen ergänzen und den Dienst neu starten. Läuft der Aufruf im Dienst
/// selbst (automatisches Update), beendet der Neustart auch diesen Prozess; deshalb startet
/// `launchctl` in einer eigenen Sitzung und als letzter Schritt.
pub fn after_update() -> Result<Text, Text> {
    let source = vigil_core::mac::app_path().join("Contents").join("Resources");
    check_source(&source)?;
    install_files(&source)?;
    prepare()?;
    let plist_path = Path::new(SERVICE_PLIST);
    let new_plist = plist();
    let target = format!("system/{SERVICE_LABEL}");
    if std::fs::read_to_string(plist_path).map(|c| c != new_plist).unwrap_or(true) {
        fsutil::write_atomic(plist_path, new_plist.as_bytes(), 0o644)?;
    }
    let mut command = Command::new("/bin/launchctl");
    command.args(["kickstart", "-k", &target]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // SAFETY: setsid ist zwischen fork und exec erlaubt (async-signal-safe)
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    command
        .spawn()
        .map_err(|e| tr!("Der Vigil-Dienst konnte nicht neu gestartet werden: {}", "Could not restart the Vigil service: {}", e))?;
    Ok(tr!("Der Vigil-Dienst startet mit der neuen Fassung neu.", "The Vigil service restarts with the new version."))
}

/// Prüft, dass der Ressourcenordner einer App Helfer und ClamAV enthält.
fn check_source(source: &Path) -> Result<(), Text> {
    let src_clamav = source.join("clamav");
    for need in [source.join("vigil-helper"), src_clamav.join("sbin").join("clamd"), src_clamav.join("bin").join("freshclam")] {
        if !need.is_file() {
            return Err(tr!("Im App-Paket fehlt {}. Bitte Vigil neu laden.", "{} is missing in the app bundle. Please download Vigil again.", need.display()));
        }
    }
    Ok(())
}

/// Kopiert Helfer und ClamAV aus dem Ressourcenordner nach `lib`, entfernt das
/// Quarantäne-Kennzeichen und merkt sich den Ort der App.
fn install_files(source: &Path) -> Result<(), Text> {
    let src_helper = source.join("vigil-helper");
    let src_clamav = source.join("clamav");
    let lib = paths::lib_dir();
    fsutil::ensure_dir(&paths::data_dir(), 0o755)?;
    fsutil::ensure_dir(&lib, 0o755)?;
    replace_tree(&src_clamav, &clamav::program_dir())?;
    let helper = lib.join("vigil-helper");
    let tmp = lib.join("vigil-helper.neu");
    std::fs::copy(&src_helper, &tmp).map_err(|e| tr!("{} konnte nicht kopiert werden: {}", "Could not copy {}: {}", src_helper.display(), e))?;
    std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
        .map_err(|e| tr!("Die Rechte von {} konnten nicht gesetzt werden: {}", "Could not set the permissions of {}: {}", tmp.display(), e))?;
    std::fs::rename(&tmp, &helper).map_err(|e| tr!("{} konnte nicht ersetzt werden: {}", "Could not replace {}: {}", helper.display(), e))?;
    // Aus dem Internet geladene Dateien tragen ein Quarantäne-Kennzeichen; ohne Entfernen
    // würde macOS den Start der Programme im Hintergrund verweigern.
    let _ = vigil_core::cmd::run(Path::new("/usr/bin/xattr"), &["-dr", "com.apple.quarantine", &lib.to_string_lossy()], Duration::from_secs(60));
    // Version der eingerichteten Fassung (die App vergleicht sie mit ihrer eigenen)
    fsutil::write_atomic(&lib.join("version"), vigil_core::VERSION.as_bytes(), 0o644)?;
    vigil_core::mac::remember_app_path(source)
}

/// `mac-remove`: Dienst anhalten und entfernen, Programme unter `lib` löschen. Daten
/// (Berichte, Quarantäne, Einstellungen) bleiben unter `/Library/Application Support/Vigil`.
pub fn remove() -> Result<Text, Text> {
    let target = format!("system/{SERVICE_LABEL}");
    let _ = launchctl(&["bootout", &target]);
    let _ = std::fs::remove_file(SERVICE_PLIST);
    let _ = std::fs::remove_file(SOCKET_PATH);
    let lib = paths::lib_dir();
    if lib.exists() {
        std::fs::remove_dir_all(&lib).map_err(|e| tr!("{} konnte nicht entfernt werden: {}", "Could not remove {}: {}", lib.display(), e))?;
    }
    Ok(tr!(
        "Der Vigil-Dienst ist entfernt. Berichte, Quarantäne und Einstellungen liegen weiter unter {}.",
        "The Vigil service has been removed. Reports, quarantine and settings remain in {}.",
        paths::data_dir().display()
    ))
}
