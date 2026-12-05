#!/usr/bin/env bash
# Idle memory footprint.
#
# Two measurements:
#   1. Library-side widget-graph footprint via the counting-allocator bench
#      `benches/memory_footprint.rs` (deterministic, no timings).
#   2. Process footprint of a release example with one window, sampled after
#      the window is up: peak working set, working set and private bytes on
#      Windows, VmHWM on Linux, `ps` RSS on macOS. Private bytes are the memory
#      the process committed for itself (`PrivateMemorySize64`), so shared DLL
#      pages that the working set counts are left out.
#
# Usage: bash scripts/measure_memory.sh
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

case "$(uname -s)" in
  Linux*) BACKEND="gtk-backend" ;;
  Darwin*) BACKEND="cocoa-backend" ;;
  MINGW* | MSYS* | CYGWIN*) BACKEND="windows-backend" ;;
  *)
    echo "measure_memory: unsupported host '$(uname -s)'" >&2
    exit 1
    ;;
esac

echo "== widget-graph footprint (counting allocator, MockBackend) =="
cargo bench --bench memory_footprint --quiet

echo
echo "== process footprint (release example, single window) =="
EXAMPLE="gui_widget_window"
cargo build --release --example "$EXAMPLE" --features "$BACKEND" >/dev/null
EXAMPLE_FILE="$ROOT_DIR/target/release/examples/$EXAMPLE"
if [ ! -f "$EXAMPLE_FILE" ] && [ -f "$EXAMPLE_FILE.exe" ]; then
  EXAMPLE_FILE="$EXAMPLE_FILE.exe"
fi
[ -f "$EXAMPLE_FILE" ] || { echo "measure_memory: missing $EXAMPLE_FILE" >&2; exit 1; }

case "$(uname -s)" in
  MINGW* | MSYS* | CYGWIN*)
    windows_path="$(cygpath -w "$EXAMPLE_FILE")"
    powershell.exe -NoProfile -Command "
      \$p = Start-Process -FilePath '${windows_path}' -PassThru
      Start-Sleep -Seconds 3
      \$p.Refresh()
      if (\$p.HasExited) { Write-Output 'measure_memory: example exited early'; exit 1 }
      Write-Output ('peak_working_set_bytes=' + \$p.PeakWorkingSet64)
      Write-Output ('working_set_bytes=' + \$p.WorkingSet64)
      Write-Output ('private_bytes=' + \$p.PrivateMemorySize64)
      \$p.Kill()
    "
    ;;
  Linux*)
    "$EXAMPLE_FILE" &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    sleep 3
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "measure_memory: example exited early" >&2
      exit 1
    fi
    echo "peak_rss_kb=$(awk '/VmHWM/ {print $2}' "/proc/$pid/status")"
    kill "$pid" 2>/dev/null || true
    trap - EXIT
    ;;
  Darwin*)
    "$EXAMPLE_FILE" &
    pid=$!
    trap 'kill "$pid" 2>/dev/null || true' EXIT
    sleep 3
    if ! kill -0 "$pid" 2>/dev/null; then
      echo "measure_memory: example exited early" >&2
      exit 1
    fi
    echo "rss_kb=$(ps -o rss= -p "$pid" | tr -d ' ')"
    kill "$pid" 2>/dev/null || true
    trap - EXIT
    ;;
esac
