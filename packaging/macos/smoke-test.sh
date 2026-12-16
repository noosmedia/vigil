#!/usr/bin/env bash
# Rauchtest des Mac-Pakets auf einem frischen macOS-Rechner (GitHub-Bau, sudo ohne Passwort):
#  1. App nach /Applications kopieren, Einrichtung wie über „Jetzt einrichten“ in der App
#     (mac-setup aus dem App-Bundle),
#  2. Vigil-Dienst läuft und nimmt Befehle über seinen Socket an (als normaler Benutzer),
#  3. clamscan aus dem Paket startet und erkennt die EICAR-Testdatei mit einer eigenen
#     Testsignatur (zeigt, dass Programme und Bibliotheken zusammenpassen),
#  4. Systemcheck über den Dienst,
#  5. sobald die Virendaten geladen sind: Prüfung der EICAR-Testdatei über den Dienst und clamd.
#     Lädt freshclam in 15 Minuten keine Virendaten (Sperre der Server für Bau-Rechner), endet
#     dieser Schritt mit einer Warnung statt einem Fehler,
#  6. Selbst-Update: eine Testfassung 99.0.0 (mit einem nur hier erzeugten Testschlüssel signiert)
#     muss mit falscher Signatur abgelehnt und mit richtiger installiert werden; danach läuft der
#     Dienst neu und die App unter /Applications hat die neue Version.
# Aufruf: packaging/macos/smoke-test.sh <Pfad zu Vigil.app>
set -euo pipefail

APP="${1:?Pfad zu Vigil.app fehlt}"
APP="$(cd "$APP" && pwd)"
INST=/Applications/Vigil.app
RES="$INST/Contents/Resources"
DATA="/Library/Application Support/Vigil"
LIB="$DATA/lib"
SOCK=/var/run/vigil-helper.sock
fehler() { echo "FEHLER: $*" >&2; sudo tail -n 50 "$DATA/service.log" 2>/dev/null || true; exit 1; }

# Anfrage an den Dienst wie die App (eine JSON-Zeile, Antwort JSON)
dienst() {
  python3 - "$SOCK" "$@" <<'PY'
import json, socket, sys
s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
s.connect(sys.argv[1])
s.sendall((json.dumps({"lang": "de", "args": sys.argv[2:]}) + "\n").encode())
try:
    s.shutdown(socket.SHUT_WR)
except OSError:
    pass  # Dienst hat schon geantwortet und geschlossen (wie in der App: Fehler egal)
data = b""
while True:
    chunk = s.recv(65536)
    if not chunk:
        break
    data += chunk
print(data.decode())
PY
}

echo "== 1. Einrichtung"
sudo rm -rf "$INST"
sudo ditto "$APP" "$INST"
sudo "$RES/vigil-helper" --lang de mac-setup --source "$RES"
[ -x "$LIB/vigil-helper" ] || fehler "Helfer fehlt unter $LIB"
[ -x "$LIB/clamav/sbin/clamd" ] || fehler "clamd fehlt unter $LIB/clamav"
[ -f /Library/LaunchDaemons/de.vigil.service.plist ] || fehler "LaunchDaemon fehlt"
[ "$(cat "$DATA/app-path")" = "$INST" ] || fehler "Ort der App nicht gemerkt"
[ -f "$LIB/version" ] || fehler "Versionsdatei fehlt"

echo "== 2. Dienst"
for _ in $(seq 1 30); do [ -S "$SOCK" ] && break; sleep 1; done
[ -S "$SOCK" ] || fehler "Socket $SOCK fehlt"
sudo launchctl print system/de.vigil.service | grep -E "state = running" || fehler "Dienst läuft nicht"
antwort="$(dienst cancel)"
echo "$antwort"
echo "$antwort" | python3 -c 'import json,sys; r=json.load(sys.stdin); sys.exit(0 if r["code"] in (0,4) else 1)' || fehler "Dienst antwortet nicht wie erwartet"
abgelehnt="$(dienst delete --id x)"
echo "$abgelehnt" | python3 -c 'import json,sys; r=json.load(sys.stdin); sys.exit(0 if r["code"] == 3 else 1)' || fehler "Dienst nimmt Befehle ohne Passwort an, die er ablehnen muss"

echo "== 3. clamscan mit Testsignatur"
T="$(mktemp -d)"
chmod 755 "$T"
echo 'WDVPIVAlQEFQWzRcUFpYNTQoUF4pN0NDKTd9JEVJQ0FSLVNUQU5EQVJELUFOVElWSVJVUy1URVNULUZJTEUhJEgrSCo=' | base64 -D > "$T/eicar.com"
echo '44d88612fea8a8f36de82e1278abb02f:68:Vigil.Test.EICAR' > "$T/test.hdb"
set +e
LD_LIBRARY_PATH="$LIB/clamav/lib" "$LIB/clamav/bin/clamscan" --no-summary --cvdcertsdir="$LIB/clamav/certs" --database="$T/test.hdb" "$T/eicar.com"
rc=$?
set -e
[ "$rc" = 1 ] || fehler "clamscan hat die Testdatei nicht erkannt (Exit $rc)"

echo "== 4. Systemcheck über den Dienst"
check="$(dienst systemcheck --trigger manual)"
echo "$check" | python3 -c 'import json,sys; r=json.load(sys.stdin); print(r["stdout"] or r["stderr"]); sys.exit(r["code"])' || fehler "Systemcheck fehlgeschlagen"
python3 -c 'import json,sys; r=json.load(open(sys.argv[1])); [print(i["status"], i["id"], "-", i["title"]) for i in r["items"]]' "$DATA/system.json"

echo "== 5. Prüfung über den Dienst mit clamd"
for _ in $(seq 1 90); do [ -S /var/run/vigil-clamd.sock ] && break; sleep 10; done
if [ ! -S /var/run/vigil-clamd.sock ]; then
  sudo tail -n 30 "$DATA/clamav/freshclam.log" 2>/dev/null || true
  echo "::warning::Die Virendaten wurden in 15 Minuten nicht geladen; die Prüfung über clamd wurde übersprungen."
else
scan="$(dienst scan --kind custom --trigger manual --path "$T/eicar.com")"
echo "$scan"
echo "$scan" | python3 -c '
import json, sys
r = json.load(sys.stdin)
line = [l for l in r["stdout"].splitlines() if l.strip()][-1]
out = json.loads(line)
print("Funde:", out.get("threats"))
sys.exit(0 if r["code"] == 0 and out.get("threats", 0) >= 1 else 1)
' || fehler "Die EICAR-Testdatei wurde über den Dienst nicht gefunden"
fi

echo "== 6. Selbst-Update"
U="$(mktemp -d)"
ditto "$APP" "$U/Vigil.app"
plutil -replace CFBundleShortVersionString -string 99.0.0 "$U/Vigil.app/Contents/Info.plist"
codesign --force --deep --sign - "$U/Vigil.app"
(cd "$U" && COPYFILE_DISABLE=1 tar --no-mac-metadata -czf update.tgz Vigil.app)
# Testschlüssel nur für diesen Test; der Helfer nimmt ihn nur im Testbetrieb (VIGIL_DEV=1) an
PUB="$(node -e '
  const c = require("crypto"), fs = require("fs"), f = process.argv[1]
  const { privateKey, publicKey } = c.generateKeyPairSync("ed25519")
  fs.writeFileSync(f + ".sig", c.sign(null, fs.readFileSync(f), privateKey).toString("base64url"))
  const other = c.generateKeyPairSync("ed25519").privateKey
  fs.writeFileSync(f + ".falsch.sig", c.sign(null, fs.readFileSync(f), other).toString("base64url"))
  process.stdout.write(publicKey.export({ type: "spki", format: "der" }).subarray(-32).toString("base64"))
' "$U/update.tgz")"
version() { plutil -extract CFBundleShortVersionString raw -o - "$INST/Contents/Info.plist"; }
dienst_pid() { sudo launchctl print system/de.vigil.service | awk '/^\tpid = /{print $3; exit}'; }
alt="$(version)"
set +e
sudo env VIGIL_DEV=1 VIGIL_UPDATE_PUBKEY="$PUB" "$LIB/vigil-helper" --lang de self-update --deb "$U/update.tgz" --sig "$U/update.tgz.falsch.sig"
rc=$?
set -e
[ "$rc" != 0 ] || fehler "Update mit falscher Signatur wurde angenommen"
[ "$(version)" = "$alt" ] || fehler "App wurde trotz falscher Signatur verändert"
pid_vorher="$(dienst_pid)"
sudo env VIGIL_DEV=1 VIGIL_UPDATE_PUBKEY="$PUB" "$LIB/vigil-helper" --lang de self-update --deb "$U/update.tgz" --sig "$U/update.tgz.sig" || fehler "Update wurde nicht installiert"
[ "$(version)" = "99.0.0" ] || fehler "App hat nach dem Update die Version $(version)"
codesign --verify --deep --strict "$INST" || fehler "Code-Signatur der App nach dem Update ungültig"
for _ in $(seq 1 30); do
  p="$(dienst_pid)"
  [ -n "$p" ] && [ "$p" != "$pid_vorher" ] && [ -S "$SOCK" ] && break
  sleep 1
done
[ "$(dienst_pid)" != "$pid_vorher" ] || fehler "Dienst wurde nach dem Update nicht neu gestartet"
for _ in $(seq 1 30); do [ -S "$SOCK" ] && dienst cancel >/dev/null 2>&1 && break; sleep 1; done
dienst cancel | python3 -c 'import json,sys; r=json.load(sys.stdin); sys.exit(0 if r["code"] in (0,4) else 1)' || fehler "Dienst antwortet nach dem Update nicht"
ls -a "$(dirname "$INST")" | grep -q '^\.Vigil\.app\.' && fehler "Reste des Austauschs liegen noch neben der App"
echo "Selbst-Update geprüft (Version $alt -> 99.0.0, Dienst neu gestartet)."
echo "Rauchtest bestanden."
