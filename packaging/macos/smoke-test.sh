#!/usr/bin/env bash
# Rauchtest des Mac-Pakets auf einem frischen macOS-Rechner (GitHub-Bau, sudo ohne Passwort):
#  1. Einrichtung wie über „Jetzt einrichten“ in der App (mac-setup aus dem App-Bundle),
#  2. Vigil-Dienst läuft und nimmt Befehle über seinen Socket an (als normaler Benutzer),
#  3. clamscan aus dem Paket startet und erkennt die EICAR-Testdatei mit einer eigenen
#     Testsignatur (zeigt, dass Programme und Bibliotheken zusammenpassen),
#  4. Systemcheck über den Dienst,
#  5. sobald die Virendaten geladen sind: Prüfung der EICAR-Testdatei über den Dienst und clamd.
#     Lädt freshclam in 15 Minuten keine Virendaten (Sperre der Server für Bau-Rechner), endet
#     der Test mit einer Warnung statt einem Fehler.
# Aufruf: packaging/macos/smoke-test.sh <Pfad zu Vigil.app>
set -euo pipefail

APP="${1:?Pfad zu Vigil.app fehlt}"
APP="$(cd "$APP" && pwd)"
RES="$APP/Contents/Resources"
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
s.shutdown(socket.SHUT_WR)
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
sudo "$RES/vigil-helper" --lang de mac-setup --source "$RES"
[ -x "$LIB/vigil-helper" ] || fehler "Helfer fehlt unter $LIB"
[ -x "$LIB/clamav/sbin/clamd" ] || fehler "clamd fehlt unter $LIB/clamav"
[ -f /Library/LaunchDaemons/de.vigil.service.plist ] || fehler "LaunchDaemon fehlt"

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
  exit 0
fi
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
echo "Rauchtest bestanden."
