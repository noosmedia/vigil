<p align="center">
  <img src="packaging/icon.svg" width="96" alt="Vigil">
</p>

<h1 align="center">Vigil</h1>

<p align="center">
  Virenschutz für Linux, Windows und macOS, mit ClamAV, freundlich und ruhig.<br>
  <b>Deutsch</b> · <a href="#english">English</a>
</p>

<p align="center">
  <a href="https://github.com/noosmedia/vigil/releases/latest"><img alt="Neueste Version" src="https://img.shields.io/github/v/release/noosmedia/vigil?label=Version"></a>
  <a href="LICENSE"><img alt="Lizenz GPL-3.0-or-later" src="https://img.shields.io/badge/Lizenz-GPL--3.0--or--later-blue"></a>
  <img alt="Linux, Windows und macOS" src="https://img.shields.io/badge/Linux%20%7C%20Windows%2010%2F11%20%7C%20macOS%2011%2B-informational">
</p>

![Rundgang durch Vigil: vier Ansichten, verschiedene Farbwelten, hell und dunkel](docs/screenshots/vigil-rundgang.gif)

## Was Vigil macht

- **Prüft nach Zeitplan** mit ClamAV: Schnellprüfung der Orte, an denen Schadsoftware meist landet (Downloads, Desktop, Autostart, Temp), vollständige Prüfung aller Laufwerke oder einzelne Ordner. Pausieren und Abbrechen jederzeit.
- **Download-Wächter**: Neue Dateien im Download-Ordner werden sofort geprüft, mit Benachrichtigung bei einem Fund.
- **Quarantäne**: Funde werden eingeschlossen und lassen sich wiederherstellen, freigeben oder endgültig löschen.
- **Systemcheck**: Unter Linux Updates, Firewall, offene Ports, Rootkits (rkhunter) und Härtung (Lynis); unter Windows Windows Update, Microsoft Defender, Firewall, BitLocker und offene Ports; unter macOS Updates, Firewall, Gatekeeper, Systemintegritätsschutz, FileVault und offene Ports. Mit verständlichen Erklärungen und Lösungen per Klick.
- **Updates** für Vigil selbst, jede Version mit Ed25519 signiert und vor der Installation geprüft.
- **Vier Ansichten** (Schild, Radar, Signal, Ebenen), **zehn Farbwelten**, acht Schriften, hell und dunkel, Deutsch und Englisch. Alles lässt sich oben rechts über das Palettensymbol direkt umschalten. Läuft im Tray mit Live-Menü, das Logo zeigt beim Prüfen den Fortschritt.

| | |
|---|---|
| ![Ansicht Schild, Farbwelt Aurora](docs/screenshots/01-schild-aurora.png) | ![Ansicht Radar beim Prüfen, Farbwelt Glut](docs/screenshots/02-radar-glut.png) |
| ![Ansicht Signal beim Prüfen, Farbwelt Fjord](docs/screenshots/03-signal-fjord.png) | ![Ansicht Ebenen, Farbwelt Kobalt hell](docs/screenshots/04-ebenen-kobalt-hell.png) |
| ![Funde und Quarantäne, Farbwelt Sakura](docs/screenshots/05-funde-sakura.png) | ![Systemcheck, Farbwelt Nebula](docs/screenshots/06-system-nebula.png) |
| ![Verlauf, Farbwelt Solar hell](docs/screenshots/07-verlauf-solar-hell.png) | ![Einstellungen mit Ansichten und Farbwelten](docs/screenshots/08-einstellungen.png) |

Alle Bilder zeigen erfundene Beispieldaten.

## Installation

Die Dateien der neuesten Version gibt es auf der [Release-Seite](https://github.com/noosmedia/vigil/releases/latest).

**Linux Mint, Ubuntu, Debian** (64 Bit):

```bash
sudo apt install --no-install-recommends ./Vigil_<version>_amd64.deb
```

Das Paket bringt ClamAV, rkhunter und Lynis mit. `--no-install-recommends` verhindert, dass rkhunter einen Mailserver nachinstalliert. Vigil startet danach bei jeder Anmeldung im Tray.

**Windows 10 und 11** (64 Bit): `Vigil_<version>_x64-setup.exe` starten. Der Installer richtet den Vigil-Dienst ein und bringt ClamAV mit. Vigil arbeitet neben Microsoft Defender. Der Installer ist nicht mit einem Zertifikat signiert, deshalb fragt Windows SmartScreen beim ersten Start nach („Weitere Informationen“, dann „Trotzdem ausführen“).

**macOS 11 oder neuer**: `Vigil_<version>_aarch64.dmg` für Macs mit Apple-Chip (M1 und neuer), `Vigil_<version>_x64.dmg` für Macs mit Intel-Prozessor. Die `.dmg` öffnen und Vigil in den Ordner „Programme“ ziehen.

- Vigil ist nicht von Apple beglaubigt. Beim ersten Start meldet macOS deshalb, dass die App nicht überprüft werden kann. Dann unter Systemeinstellungen → Datenschutz & Sicherheit auf „Dennoch öffnen“ klicken.
- In Vigil auf „Jetzt einrichten“ klicken und das Administratorpasswort eingeben. Damit richtet Vigil seinen Dienst ein und bringt ClamAV mit. Beim ersten Start lädt der Dienst die Virendaten, das dauert einige Minuten.
- Damit Vigil alle Ordner prüfen kann, unter Systemeinstellungen → Datenschutz & Sicherheit → Festplattenvollzugriff `vigil-helper` aus `/Library/Application Support/Vigil/lib` hinzufügen. Der Systemcheck zeigt an, ob das fehlt.

Vigil kann sich unter Linux, Windows und macOS selbst aktualisieren. Automatisch passiert das nur, wenn man in den Einstellungen „Updates automatisch installieren“ einschaltet.

## Kostenlos und frei

Vigil ist freie Software unter der [GPL-3.0-or-later](LICENSE). Der Schutz ist und bleibt kostenlos.

Wer mehr möchte, kann **Vigil Pro** als optionalen Zusatz abonnieren: Software- und Treiber-Updates (Treiber nur unter Linux und Windows), USB-Wächter, erweiterter Echtzeitschutz, Mailschutz, Härtungs-Assistent, Systempflege, Berichte und eine Übersicht aller eigenen Geräte. Vigil Pro ist nicht Teil dieses Repositorys und wird nach dem Kauf direkt in Vigil freigeschaltet.

![Vigil Pro](docs/screenshots/09-pro-moos.png)

## Selbst bauen

Voraussetzungen: Rust, Node.js mit npm, webkit2gtk-4.1 und libayatana-appindicator3 (jeweils mit Entwicklerpaketen).

```bash
npm install
npm run tauri build
```

Das Ergebnis liegt unter `target/release/bundle/deb/`. Den Windows-Installer baut man von Linux aus mit mingw-w64, NSIS und dem Rust-Ziel `x86_64-pc-windows-gnu`:

```bash
rustup target add x86_64-pc-windows-gnu
npm run tauri build -- --target x86_64-pc-windows-gnu
```

Die Mac-Fassung baut man auf einem Mac (`packaging/macos/prepare.sh <Ziel>`, danach `npm run tauri build -- --target <Ziel>`). Bei jeder neuen Version baut GitHub alle Pakete aus diesem Code ([`.github/workflows/build.yml`](.github/workflows/build.yml)).

Entwicklung: `npm run tauri dev`. Ohne installierten Helfer zeigt die App den Einrichtungsbildschirm. Für Tests ohne Administratorrechte setzt `VIGIL_DEV=1` zusammen mit `VIGIL_DATA_DIR`, `VIGIL_CONFIG_DIR` und `VIGIL_HELPER_DIR` eigene Ordner ein.

### Aufbau

| Ordner | Inhalt |
|---|---|
| `src/` | Oberfläche (Svelte 5, TypeScript) |
| `src-tauri/` | Desktop-App mit Tray, Download-Wächter und Updates (Tauri 2) |
| `crates/vigil-core/` | Scanner, Quarantäne, Systemcheck, Zeitplan, Datenformate |
| `crates/vigil-helper/` | Helfer mit Administratorrechten: unter Linux über pkexec und systemd-Timer, unter Windows als Vigil-Dienst und über die Benutzerkontensteuerung, unter macOS als LaunchDaemon |
| `packaging/` | polkit-Regel, systemd-Units, Paketskripte, Windows-Installer, Mac-Bauskript |
| `docs/WINDOWS.md` | Einzelheiten zur Windows-Fassung |

Änderungen stehen im [CHANGELOG](CHANGELOG.md).

---

<a id="english"></a>

## English

Antivirus for Linux, Windows and macOS, built on ClamAV, friendly and calm.

### What Vigil does

- **Scheduled scans** with ClamAV: a quick scan of the places where malware usually lands (downloads, desktop, autostart, temp), a full scan of all drives or single folders. Pause and cancel at any time.
- **Download watcher**: new files in the download folder are scanned immediately, with a notification on a finding.
- **Quarantine**: findings are locked away and can be restored, allowed or deleted for good.
- **System check**: on Linux updates, firewall, open ports, rootkits (rkhunter) and hardening (Lynis); on Windows Windows Update, Microsoft Defender, firewall, BitLocker and open ports; on macOS updates, firewall, Gatekeeper, System Integrity Protection, FileVault and open ports. With plain explanations and one-click fixes.
- **Updates** for Vigil itself, every version signed with Ed25519 and verified before installing.
- **Four views** (Shield, Radar, Signal, Layers), **ten colour worlds**, eight fonts, light and dark, German and English. Switch everything directly with the palette icon at the top right. Lives in the tray with a live menu; the logo shows the progress while scanning.

The screenshots above show made-up sample data.

### Installation

Get the files of the latest version from the [releases page](https://github.com/noosmedia/vigil/releases/latest).

**Linux Mint, Ubuntu, Debian** (64-bit):

```bash
sudo apt install --no-install-recommends ./Vigil_<version>_amd64.deb
```

The package brings ClamAV, rkhunter and Lynis. `--no-install-recommends` keeps rkhunter from pulling in a mail server. Vigil then starts in the tray at every login.

**Windows 10 and 11** (64-bit): run `Vigil_<version>_x64-setup.exe`. The installer sets up the Vigil service and brings ClamAV. Vigil works alongside Microsoft Defender. The installer is not signed with a certificate, so Windows SmartScreen asks on first launch ("More info", then "Run anyway").

**macOS 11 or later**: `Vigil_<version>_aarch64.dmg` for Macs with Apple silicon (M1 and later), `Vigil_<version>_x64.dmg` for Macs with an Intel processor. Open the `.dmg` and drag Vigil into the Applications folder.

- Vigil is not notarized by Apple, so on first launch macOS says it cannot verify the app. Then click "Open Anyway" under System Settings → Privacy & Security.
- In Vigil, click "Set up now" and enter the administrator password. Vigil then sets up its service and brings ClamAV. On first start the service downloads the virus data, which takes a few minutes.
- To let Vigil scan every folder, add `vigil-helper` from `/Library/Application Support/Vigil/lib` under System Settings → Privacy & Security → Full Disk Access. The system check shows whether this is missing.

Vigil can update itself on Linux, Windows and macOS. This happens automatically only if you turn on "Install updates automatically" in the settings.

### Free and open

Vigil is free software under the [GPL-3.0-or-later](LICENSE). Protection is and stays free.

For more, **Vigil Pro** is an optional subscription: software and driver updates (drivers on Linux and Windows only), USB guard, extended real-time protection, mail protection, hardening assistant, system cleanup, reports and an overview of all your devices. Vigil Pro is not part of this repository and is activated directly in Vigil after purchase.

### Building

Requirements: Rust, Node.js with npm, webkit2gtk-4.1 and libayatana-appindicator3 (with development packages).

```bash
npm install
npm run tauri build
```

The result is in `target/release/bundle/deb/`. The Windows installer is built from Linux with mingw-w64, NSIS and the Rust target `x86_64-pc-windows-gnu`:

```bash
rustup target add x86_64-pc-windows-gnu
npm run tauri build -- --target x86_64-pc-windows-gnu
```

The Mac version is built on a Mac (`packaging/macos/prepare.sh <target>`, then `npm run tauri build -- --target <target>`). For every new version GitHub builds all packages from this code ([`.github/workflows/build.yml`](.github/workflows/build.yml)).

Development: `npm run tauri dev`. Without the installed helper the app shows the setup screen. For tests without administrator rights, `VIGIL_DEV=1` together with `VIGIL_DATA_DIR`, `VIGIL_CONFIG_DIR` and `VIGIL_HELPER_DIR` uses separate folders.

Changes are listed in the [CHANGELOG](CHANGELOG.md).
