#!/usr/bin/env bash
# Capture GTK CanvasScene evidence for DRAW-001d/B-356.
# The example's opt-in fixture changes a red scene to blue, redraws the same
# blue scene, and remains valid after an external window resize.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${1:-${ROOT_DIR}/target/canvas-evidence/gtk-scene}"
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

if [[ -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || {
    echo "xvfb-run is required for GTK CanvasScene evidence" >&2
    exit 1
  }
  export NGRS_SCREENSHOT_UNDER_XVFB=1
  exec xvfb-run "${XVFB_ARGS[@]}" "$0" "$OUTPUT_DIR"
fi

[[ -n "${DISPLAY:-}" ]] || { echo "DISPLAY is required under Xvfb" >&2; exit 1; }
command -v xdotool >/dev/null 2>&1 || { echo "xdotool is required" >&2; exit 1; }
command -v import >/dev/null 2>&1 || { echo "ImageMagick import is required" >&2; exit 1; }
command -v convert >/dev/null 2>&1 || { echo "ImageMagick convert is required" >&2; exit 1; }

mkdir -p "${OUTPUT_DIR}"
export GTK_THEME="${GTK_THEME:-Adwaita}"

(cd "${ROOT_DIR}" && cargo build --features gtk-backend --example gui_wysiwyg_editor)
EXE="${ROOT_DIR}/target/debug/examples/gui_wysiwyg_editor"

(
  cd "${ROOT_DIR}"
  export NGRS_CANVAS_EVIDENCE=1
  exec "${EXE}"
) >"${OUTPUT_DIR}/gui_wysiwyg_editor.log" 2>&1 &
APP_PID=$!
cleanup() {
  kill -INT "${APP_PID}" >/dev/null 2>&1 || true
  wait "${APP_PID}" >/dev/null 2>&1 || true
}
trap cleanup EXIT

WINDOW=""
for _ in {1..80}; do
  WINDOW="$(xdotool search --onlyvisible --pid "${APP_PID}" 2>/dev/null | head -n 1 || true)"
  [[ -n "${WINDOW}" ]] && break
  sleep 0.25
done
[[ -n "${WINDOW}" ]] || { echo "WYSIWYG editor window was not found" >&2; exit 1; }

capture() {
  local name="$1"
  import -window "$(printf '0x%x' "${WINDOW}")" "${OUTPUT_DIR}/${name}.png"
  local bytes
  bytes="$(wc -c <"${OUTPUT_DIR}/${name}.png")"
  [[ "${bytes}" -gt 1024 ]] || { echo "${name} artifact is too small: ${bytes} bytes" >&2; exit 1; }
}

has_color() {
  local image="$1"
  local color="$2"
  local mean
  mean="$(convert "${image}" -alpha off -fuzz 12% -fill white -opaque "${color}" -format '%[fx:mean]' info:)"
  awk -v value="${mean}" 'BEGIN { if (value <= 0.01) exit 1 }'
}

sleep 0.8
capture 01-show-red
has_color "${OUTPUT_DIR}/01-show-red.png" '#dc1e1e' || {
  echo "initial GTK CanvasScene capture has no red scene pixels" >&2
  exit 1
}

sleep 1.0
capture 02-replace-blue
has_color "${OUTPUT_DIR}/02-replace-blue.png" '#1e5adc' || {
  echo "replacement GTK CanvasScene capture has no blue scene pixels" >&2
  exit 1
}

sleep 1.0
capture 03-invalidate-blue
has_color "${OUTPUT_DIR}/03-invalidate-blue.png" '#1e5adc' || {
  echo "forced-redraw GTK CanvasScene capture has no blue scene pixels" >&2
  exit 1
}

xdotool windowsize "${WINDOW}" 1100 700
sleep 0.8
capture 04-resize-blue
has_color "${OUTPUT_DIR}/04-resize-blue.png" '#1e5adc' || {
  echo "resized GTK CanvasScene capture has no blue scene pixels" >&2
  exit 1
}

printf 'GTK CanvasScene evidence: %s\n' "${OUTPUT_DIR}"
