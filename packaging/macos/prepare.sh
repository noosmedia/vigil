#!/usr/bin/env bash
# Bereitet die Beigaben des Mac-Pakets vor (läuft auf macOS, z. B. im GitHub-Bau):
#  1. baut vigil-helper für das gewünschte Ziel,
#  2. lädt ClamAV für macOS (offizielles Paket von Cisco Talos auf GitHub) und prüft die
#     Signatur mit dem fest eingetragenen Schlüssel von Talos,
#  3. nimmt nur clamd, clamscan, freshclam, deren Bibliotheken, die Zertifikate für die
#     Virendaten und den Lizenztext heraus,
#  4. biegt die Bibliotheksverweise von /usr/local/clamav/lib auf den eigenen Ordner um, damit
#     eine vom Benutzer selbst installierte ClamAV-Fassung nie hineinspielt, und signiert die
#     geänderten Dateien ad hoc neu.
# Ergebnis: target/mac-bundle/{vigil-helper,clamav/} (Ressourcen des App-Bundles, siehe
# src-tauri/tauri.macos.conf.json).
# Aufruf: packaging/macos/prepare.sh aarch64-apple-darwin|x86_64-apple-darwin
set -euo pipefail

TARGET="${1:?Rust-Ziel fehlt (aarch64-apple-darwin oder x86_64-apple-darwin)}"
case "$TARGET" in
  aarch64-apple-darwin) ARCH=arm64 ;;
  x86_64-apple-darwin) ARCH=x86_64 ;;
  *) echo "FEHLER: unbekanntes Ziel $TARGET" >&2; exit 1 ;;
esac

VERSION="1.5.4"
# Fingerabdruck des Signaturschlüssels von Talos (research@sourcefire.com), gültig bis 2027-03-13
TALOS_FPR="5BADCA2665EF59DCF8A23D8B707F0DB480836771"
BASE="https://github.com/Cisco-Talos/clamav/releases/download/clamav-${VERSION}"
PKG="clamav-${VERSION}.macos.universal.pkg"

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
DL="$ROOT/target/clamav-mac-download"
OUT="$ROOT/target/mac-bundle"
OLD_RPATH="/usr/local/clamav/lib"

fehler() { echo "FEHLER: $*" >&2; exit 1; }
for t in curl gpg pkgutil lipo install_name_tool codesign otool cargo; do
  command -v "$t" >/dev/null || fehler "$t fehlt"
done

# 1. Helfer
cargo build --release -p vigil-helper --target "$TARGET"
rm -rf "$OUT"
mkdir -p "$OUT/clamav/bin" "$OUT/clamav/sbin" "$OUT/clamav/lib" "$OUT/clamav/certs"
cp "$ROOT/target/$TARGET/release/vigil-helper" "$OUT/vigil-helper"

# 2. ClamAV laden und Signatur prüfen
mkdir -p "$DL"
holen() {
  [ -s "$DL/$1" ] && return 0
  curl -fsSL --retry 3 -o "$DL/$1.part" "$2"
  mv "$DL/$1.part" "$DL/$1"
}
holen "$PKG" "$BASE/$PKG"
holen "$PKG.sig" "$BASE/$PKG.sig"
holen talos.asc "https://keyserver.ubuntu.com/pks/lookup?op=get&search=0x${TALOS_FPR}"

GNUPGHOME="$(mktemp -d)"
export GNUPGHOME
X="$(mktemp -d)"
trap 'rm -rf "$GNUPGHOME" "$X"' EXIT
gpg -q --import "$DL/talos.asc" 2>/dev/null || fehler "Schlüssel von Talos nicht lesbar"
STATUS="$(LANG=C gpg --status-fd 1 --verify "$DL/$PKG.sig" "$DL/$PKG" 2>/dev/null || true)"
echo "$STATUS" | grep -q "^\[GNUPG:\] VALIDSIG ${TALOS_FPR} " || fehler "Signatur von $PKG ist ungültig"
echo "$STATUS" | grep -qE "BADSIG|ERRSIG" && fehler "Signatur von $PKG ist ungültig"
echo "Signatur von $PKG gültig (Talos ${TALOS_FPR})."

# 3. Auspacken und nur die nötigen Dateien übernehmen
pkgutil --expand-full "$DL/$PKG" "$X/pkg"
PROG="$(find "$X/pkg" -maxdepth 1 -name '*-programs.pkg')/Payload/usr/local/clamav"
LIBS="$(find "$X/pkg" -maxdepth 1 -name '*-libraries.pkg')/Payload/usr/local/clamav/lib"
[ -x "$PROG/sbin/clamd" ] || fehler "clamd fehlt im Paket"
[ -d "$LIBS" ] || fehler "Bibliotheken fehlen im Paket"

# Nur die Architektur des Ziels (halbiert die Größe)
duenn() { lipo "$1" -thin "$ARCH" -output "$2" 2>/dev/null || cp "$1" "$2"; chmod 755 "$2"; }
duenn "$PROG/sbin/clamd" "$OUT/clamav/sbin/clamd"
duenn "$PROG/bin/clamscan" "$OUT/clamav/bin/clamscan"
duenn "$PROG/bin/freshclam" "$OUT/clamav/bin/freshclam"
# Bibliotheken unter dem Namen, unter dem sie geladen werden (keine Verknüpfungen im Bundle)
for name in libclamav.12 libclammspack.0 libclamunrar.12 libclamunrar_iface.12 libfreshclam.4; do
  real="$(cd "$LIBS" && readlink "$name.dylib" || echo "$name.dylib")"
  duenn "$LIBS/$real" "$OUT/clamav/lib/$name.dylib"
done
# libclamav sucht die RAR-Unterstützung auch unter dem Namen ohne Versionsnummer
cp "$OUT/clamav/lib/libclamunrar_iface.12.dylib" "$OUT/clamav/lib/libclamunrar_iface.dylib"
cp "$PROG/etc/certs/"* "$OUT/clamav/certs/"
LICENSE="$(find "$X/pkg" -maxdepth 2 -name 'License.txt' | head -1)"
[ -n "$LICENSE" ] && cp "$LICENSE" "$OUT/clamav/COPYING.txt"

# 4. Bibliotheksverweise umbiegen und ad hoc neu signieren
umbiegen() {
  local f="$1" neu="$2"
  if otool -l "$f" | grep -q "path $OLD_RPATH "; then
    install_name_tool -delete_rpath "$OLD_RPATH" "$f"
  fi
  install_name_tool -add_rpath "$neu" "$f"
  codesign --force --sign - "$f"
}
for f in "$OUT"/clamav/bin/* "$OUT"/clamav/sbin/*; do umbiegen "$f" "@executable_path/../lib"; done
for f in "$OUT"/clamav/lib/*.dylib; do umbiegen "$f" "@loader_path"; done

# Kontrolle: kein Verweis mehr auf /usr/local/clamav/lib, alle Signaturen gültig
for f in "$OUT"/clamav/bin/* "$OUT"/clamav/sbin/* "$OUT"/clamav/lib/*.dylib; do
  if otool -l "$f" | grep -q "path $OLD_RPATH "; then fehler "$f verweist noch auf $OLD_RPATH"; fi
  codesign --verify "$f" || fehler "Signatur von $f ungültig"
done
"$OUT/clamav/bin/clamscan" --version || fehler "clamscan startet nicht"
echo "Mac-Beigaben für $TARGET liegen in $OUT ($(du -sh "$OUT" | cut -f1))."
