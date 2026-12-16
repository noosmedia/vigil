//! macOS-Teil der App: Helfer über den Vigil-Dienst (Prüfbefehle) oder mit
//! Administratorrechten über die Passwortabfrage von macOS (alle anderen Befehle) aufrufen,
//! Einrichtung aus dem App-Bundle, Zustand des Dienstes, Autostart, Adressen öffnen und
//! Systemsprache. Unter Linux erledigen das pkexec, polkit und xdg-open.

use std::path::{Path, PathBuf};
use std::process::Command;
use vigil_core::mac::service;
use vigil_core::paths;

/// Kennung des Autostart-Eintrags des Benutzers.
const AGENT_LABEL: &str = "de.vigil.app";

/// Ausgabe eines Helfer-Aufrufs: Exit-Code (`None`, wenn die Abfrage abgebrochen wurde), stdout, stderr.
pub struct Output {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

/// Eingerichteter Helfer unter `/Library/Application Support/Vigil/lib` (im Testbetrieb
/// `VIGIL_HELPER_DIR`).
pub fn helper_exe() -> PathBuf {
    if paths::is_dev() {
        if let Some(d) = std::env::var_os("VIGIL_HELPER_DIR") {
            return PathBuf::from(d).join("vigil-helper");
        }
    }
    paths::lib_dir().join("vigil-helper")
}

/// Ist der Vigil-Dienst eingerichtet (Helfer und LaunchDaemon vorhanden)?
pub fn service_installed() -> bool {
    helper_exe().is_file() && service::installed()
}

/// Ist der eingerichtete Dienst mindestens so neu wie die App? Nach dem Austausch der App per
/// .dmg ist er es nicht; dann zeigt die App wieder „Jetzt einrichten“ (bringt Helfer, ClamAV und
/// Dienst aus der neuen App auf den neuen Stand). Fassungen ohne Versionsdatei gelten als älter.
pub fn service_current() -> bool {
    let Ok(v) = std::fs::read_to_string(paths::lib_dir().join("version")) else { return false };
    !vigil_core::selfupdate::version_greater(vigil_core::VERSION, v.trim()).unwrap_or(true)
}

/// Version der App auf der Platte (Info.plist des eigenen Bundles), unabhängig von der laufenden.
fn bundle_version() -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let plist = exe.parent()?.parent()?.join("Info.plist");
    let text = std::fs::read_to_string(plist).ok()?;
    let after = &text[text.find("<key>CFBundleShortVersionString</key>")?..];
    let start = after.find("<string>")? + "<string>".len();
    let end = after[start..].find("</string>")?;
    Some(after[start..start + end].trim().to_string())
}

/// Nach einem automatischen Update (der Vigil-Dienst tauscht die App aus) läuft noch die alte
/// Fassung. Sobald die App auf der Platte eine andere Version hat, startet Vigil neu.
pub fn watch_bundle_version(app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        if let Some(v) = bundle_version() {
            if v != vigil_core::VERSION {
                app.restart();
            }
        }
    });
}

/// Antwortet der Vigil-Dienst auf seinem Socket?
pub fn service_running() -> bool {
    std::os::unix::net::UnixStream::connect(service::SOCKET_PATH).is_ok()
}

/// Prüfbefehl über den Vigil-Dienst (ohne Abfrage). Im Testbetrieb direkt.
pub fn call_service(lang: &str, args: &[String]) -> Result<Output, String> {
    if paths::is_dev() {
        return run_direct(&helper_exe(), lang, args);
    }
    let r = service::call(lang, args)?;
    Ok(Output { code: Some(r.code), stdout: r.stdout, stderr: r.stderr })
}

fn run_direct(program: &Path, lang: &str, args: &[String]) -> Result<Output, String> {
    let out = Command::new(program).args(["--lang", lang]).args(args).output().map_err(|e| e.to_string())?;
    Ok(Output {
        code: out.status.code(),
        stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    })
}

/// Setzt ein Argument für /bin/sh in einfache Anführungszeichen.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Text für eine Zeichenkette in AppleScript.
fn as_quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// Befehl mit Administratorrechten: macOS fragt nach dem Passwort (`do shell script … with
/// administrator privileges`). Ausgabe, Fehlerausgabe und Exit-Code schreibt die Shell in einen
/// privaten Ordner der App, weil `do shell script` bei einem Fehler nur die Fehlerausgabe liefert.
/// Abbruch der Abfrage ergibt `code: None` (wie Code 126 bei pkexec).
pub fn call_admin(program: &Path, lang: &str, args: &[String]) -> Result<Output, String> {
    if paths::is_dev() {
        return run_direct(program, lang, args);
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("vigil-admin-{}-{stamp}", std::process::id()));
    {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let (out, err, code) = (dir.join("out"), dir.join("err"), dir.join("code"));
    let mut line = sh_quote(&program.to_string_lossy());
    line.push_str(" --lang ");
    line.push_str(&sh_quote(lang));
    for a in args {
        line.push(' ');
        line.push_str(&sh_quote(a));
    }
    let shell = format!(
        "{line} >{} 2>{}; echo $? >{}",
        sh_quote(&out.to_string_lossy()),
        sh_quote(&err.to_string_lossy()),
        sh_quote(&code.to_string_lossy())
    );
    let prompt = if lang == "en" {
        "Vigil needs your administrator password for this step."
    } else {
        "Vigil braucht für diesen Schritt Ihr Administratorpasswort."
    };
    let script = format!("do shell script {} with prompt {} with administrator privileges", as_quote(&shell), as_quote(prompt));
    let res = Command::new("/usr/bin/osascript").arg("-e").arg(script).output();
    let read = |p: &Path| std::fs::read_to_string(p).unwrap_or_default();
    let result = match res {
        Err(e) => Err(e.to_string()),
        Ok(o) if !o.status.success() => {
            let msg = String::from_utf8_lossy(&o.stderr).into_owned();
            if msg.contains("-128") {
                Ok(Output { code: None, stdout: String::new(), stderr: String::new() })
            } else {
                Err(msg.trim().to_string())
            }
        }
        Ok(_) => Ok(Output { code: read(&code).trim().parse().ok().or(Some(4)), stdout: read(&out), stderr: read(&err) }),
    };
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Öffnet eine Adresse (https, x-apple.systempreferences:) mit dem zuständigen Programm.
pub fn open(target: &str) -> Result<(), String> {
    Command::new("/usr/bin/open").arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// `~/Library/LaunchAgents/de.vigil.app.plist`
fn agent_plist() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/tmp"));
    home.join("Library/LaunchAgents").join(format!("{AGENT_LABEL}.plist"))
}

/// Startet Vigil bei der Anmeldung?
pub fn autostart_enabled() -> bool {
    agent_plist().is_file()
}

/// Autostart ein- oder ausschalten (LaunchAgent des Benutzers mit `<Vigil> --hidden`).
pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let p = agent_plist();
    if !enabled {
        return match std::fs::remove_file(&p) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let esc = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{}</string>
        <string>--hidden</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
"#,
        esc(&exe.to_string_lossy())
    );
    crate::settings::write_private(&p, content.as_bytes())
}

/// Beim ersten Start: Autostart einschalten (wie unter Linux und Windows). Danach gilt die Wahl
/// des Benutzers; die Markierung liegt in den Benutzerdaten von Vigil.
pub fn init_autostart() {
    let marker = crate::settings::config_dir().join("autostart-initialized");
    if marker.exists() {
        return;
    }
    if set_autostart(true).is_ok() {
        let _ = crate::settings::write_private(&marker, b"1\n");
    }
}

/// Sprache der macOS-Oberfläche (`de` oder `en`): erste bevorzugte Sprache.
pub fn system_lang() -> &'static str {
    static LANG: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    LANG.get_or_init(|| {
        let out = Command::new("/usr/bin/defaults").args(["read", "-g", "AppleLanguages"]).output();
        let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
        let first = text.split(|c: char| c == '"' || c.is_whitespace() || c == '(' || c == ',').find(|s| !s.is_empty());
        if first.map(|s| s.starts_with("de")).unwrap_or(false) {
            "de"
        } else {
            "en"
        }
    })
}

/// Richtet Vigil aus dem App-Bundle ein: startet den mitgelieferten Helfer mit
/// Administratorrechten (`mac-setup --source <Resources>`).
pub fn setup(resources: &Path, lang: &str) -> Result<Output, String> {
    let helper = resources.join("vigil-helper");
    if !helper.is_file() {
        return Err(format!("{} fehlt.", helper.display()));
    }
    call_admin(&helper, lang, &["mac-setup".into(), "--source".into(), resources.to_string_lossy().into_owned()])
}
