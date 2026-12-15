#!/usr/bin/env bash
# ==========================================================================
#  KiCad Engineering Desktop - Setup unter Linux bauen (Cross-Build für 64-Bit-Windows)
#  Alternative zu setup\build_setup.cmd ohne Windows und ohne Microsoft C++ Build Tools:
#  Rust-Ziel x86_64-pc-windows-gnu mit MinGW-w64. Der WebView2-Loader wird wie beim Bau mit MSVC
#  statisch eingebunden (WebView2LoaderStatic.lib aus webview2-com-sys, ergänzt um build/wv2shim/wv2shim.S),
#  die .exe braucht also keine WebView2Loader.dll.
#
#  Voraussetzungen: rustup target add x86_64-pc-windows-gnu; Paket mingw-w64 (gcc, binutils)
#  Ergebnis: setup/KiCadEngineeringDesktop_Setup_<Version>_windows-x64.exe (ältere Setups werden gelöscht)
# ==========================================================================
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
TARGET=x86_64-pc-windows-gnu
VER=$(grep -m1 '"version"' src-tauri/tauri.conf.json | sed -E 's/.*"version": *"([^"]+)".*/\1/')
[ -n "$VER" ] || { echo "Die Version konnte nicht gelesen werden."; exit 1; }

# Abhängigkeiten laden, damit der Pfad zu webview2-com-sys bekannt ist
(cd src-tauri && cargo fetch --target "$TARGET" >/dev/null)
WV2=$(cd src-tauri && cargo metadata --format-version 1 --filter-platform "$TARGET" \
  | python3 -c 'import json,sys; m=json.load(sys.stdin); print([p for p in m["packages"] if p["name"]=="webview2-com-sys"][0]["manifest_path"].rsplit("/",1)[0])')

# statischer Loader unter dem Namen, den webview2-com-sys für das GNU-Ziel einbindet (WebView2Loader.dll)
LIBDIR="$ROOT/src-tauri/target/wv2static"
mkdir -p "$LIBDIR"
cp "$WV2/x64/WebView2LoaderStatic.lib" "$LIBDIR/libWebView2Loader.dll.a"
x86_64-w64-mingw32-gcc -c build/wv2shim/wv2shim.S -o "$LIBDIR/wv2shim.o"

export CARGO_TARGET_DIR="$ROOT/src-tauri/target"
export RUSTFLAGS="-C target-feature=+crt-static -L native=$LIBDIR -C link-arg=$LIBDIR/wv2shim.o"

echo "Baue das Programm $VER ..."
(cd src-tauri && cargo build --release --target "$TARGET")
APP="$CARGO_TARGET_DIR/$TARGET/release/kicad-engineering-desktop.exe"
if x86_64-w64-mingw32-objdump -p "$APP" | grep -qi "WebView2Loader.dll"; then
  echo "FEHLER: die .exe verlangt WebView2Loader.dll (statischer Loader nicht eingebunden)."; exit 1
fi

echo "Baue das Setup ..."
(cd setup && KED_APP_EXE="$APP" KED_APP_VERSION="$VER" cargo build --release --target "$TARGET")

# frühere Setups entfernen, damit im Ordner setup immer nur das neueste liegt
rm -f setup/KiCadEngineeringDesktop_Setup_*.exe
OUT="setup/KiCadEngineeringDesktop_Setup_${VER}_windows-x64.exe"
cp "$CARGO_TARGET_DIR/$TARGET/release/kicad-engineering-desktop-setup.exe" "$OUT"
echo "Fertig: $ROOT/$OUT"
