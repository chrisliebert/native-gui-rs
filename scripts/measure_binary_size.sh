#!/usr/bin/env bash
# Release binary size per platform backend (backlog B-326 / DEFENSE-001, target (e)).
#
# Builds the release library and one representative example with the host's
# backend feature, then reports raw bytes + MiB and checks the documented
# marketing budget ("< 2 MB binary"). Run from any OS; the backend feature is
# chosen from `uname`. Linux needs GTK4 dev libraries, macOS the SDK.
#
# Usage: bash scripts/measure_binary_size.sh
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

case "$(uname -s)" in
  Linux*) BACKEND="gtk-backend" ;;
  Darwin*) BACKEND="cocoa-backend" ;;
  MINGW* | MSYS* | CYGWIN*) BACKEND="windows-backend" ;;
  *)
    echo "measure_binary_size: unsupported host '$(uname -s)'" >&2
    exit 1
    ;;
esac

EXAMPLE="gui_widget_window"
echo "measure_binary_size: host backend feature '$BACKEND'"

cargo build --release --lib --features "$BACKEND" >/dev/null
cargo build --release --example "$EXAMPLE" --features "$BACKEND" >/dev/null

file_size() {
  if stat -c %s "$1" >/dev/null 2>&1; then
    stat -c %s "$1"
  else
    stat -f %z "$1"
  fi
}

# Locate the built artifacts (Windows uses .exe/.dll-in-rlib layout too).
LIB_FILE="$ROOT_DIR/target/release/libnative_gui_rs.rlib"
EXAMPLE_FILE="$ROOT_DIR/target/release/examples/$EXAMPLE"
if [ ! -f "$EXAMPLE_FILE" ] && [ -f "$EXAMPLE_FILE.exe" ]; then
  EXAMPLE_FILE="$EXAMPLE_FILE.exe"
fi

[ -f "$LIB_FILE" ] || { echo "measure_binary_size: missing $LIB_FILE" >&2; exit 1; }
[ -f "$EXAMPLE_FILE" ] || { echo "measure_binary_size: missing $EXAMPLE_FILE" >&2; exit 1; }

lib_bytes=$(file_size "$LIB_FILE")
example_bytes=$(file_size "$EXAMPLE_FILE")

mib() { awk -v b="$1" 'BEGIN { printf "%.2f", b / 1048576 }'; }

printf '%-44s %10s  %8s\n' "artifact" "bytes" "MiB"
printf '%-44s %10s  %8s\n' "target/release/libnative_gui_rs.rlib" "$lib_bytes" "$(mib "$lib_bytes")"
printf '%-44s %10s  %8s\n' "target/release/examples/$EXAMPLE" "$example_bytes" "$(mib "$example_bytes")"

budget_bytes=$((2 * 1024 * 1024))
if [ "$example_bytes" -le "$budget_bytes" ]; then
  echo "budget (< 2 MB example binary): PASS ($(mib "$example_bytes") MiB)"
else
  echo "budget (< 2 MB example binary): OVER by $(mib "$((example_bytes - budget_bytes))") MiB"
fi
