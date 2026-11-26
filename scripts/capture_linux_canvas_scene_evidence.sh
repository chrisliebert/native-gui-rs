#!/usr/bin/env bash
# Capture GTK CanvasScene evidence for DRAW-001d/B-356.
# The example's opt-in fixture changes a red scene to blue, redraws the same
# blue scene, and remains valid after an external window resize.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${1:-${ROOT_DIR}/target/canvas-evidence/gtk-scene}"
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

if [[ -z "${NATIVE_GUI_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || {
    echo "xvfb-run is required for GTK CanvasScene evidence" >&2
    exit 1
  }
  export NATIVE_GUI_SCREENSHOT_UNDER_XVFB=1
  # `bash "$0"`: the script is not required to carry the exec bit in git.
  exec xvfb-run "${XVFB_ARGS[@]}" bash "$0" "$OUTPUT_DIR"
fi

[[ -n "${DISPLAY:-}" ]] || { echo "DISPLAY is required under Xvfb" >&2; exit 1; }
command -v xdotool >/dev/null 2>&1 || { echo "xdotool is required" >&2; exit 1; }
command -v import >/dev/null 2>&1 || { echo "ImageMagick import is required" >&2; exit 1; }
command -v convert >/dev/null 2>&1 || { echo "ImageMagick convert is required" >&2; exit 1; }

mkdir -p "${OUTPUT_DIR}"
export GTK_THEME="${GTK_THEME:-Adwaita}"
# GTK4's EGL/zink probing fails under Xvfb without these (B-433 pattern):
# the window never maps and every capture attempt times out.
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"

TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}"
(cd "${ROOT_DIR}" && cargo build --features gtk-backend --example gui_wysiwyg_editor)
EXE="${TARGET_DIR}/debug/examples/gui_wysiwyg_editor"

(
  cd "${ROOT_DIR}"
  export NATIVE_GUI_CANVAS_EVIDENCE=1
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
  # Measure only inside the right-hand canvas pane (+290+90) with a tight 5%
  # fuzz so Adwaita's selected tree-row highlight (#3584e4) on the left never
  # false-matches the canvas scene blue (#1e5adc).
  mean="$(convert "${image}" -crop +290+90 +repage -alpha off -fuzz 5% -fill black +opaque "${color}" -fill white -opaque "${color}" -format '%[fx:mean]' info:)"
  awk -v value="${mean}" 'BEGIN { if (value <= 0.01) exit 1 }'
}

sleep 0.8
# Poll for each expected state instead of racing fixed sleeps: window
# discovery and the fixture's staged updates are not synchronised.
wait_for_color() {
  local name="$1"
  local color="$2"
  local attempts="${3:-32}"
  for _ in $(seq 1 "${attempts}"); do
    capture "${name}"
    if has_color "${OUTPUT_DIR}/${name}.png" "${color}"; then
      return 0
    fi
    sleep 0.25
  done
  return 1
}

wait_for_color 01-show-red '#dc1e1e' || {
  echo "initial GTK CanvasScene capture has no red scene pixels" >&2
  exit 1
}

wait_for_color 02-replace-blue '#1e5adc' || {
  echo "replacement GTK CanvasScene capture has no blue scene pixels" >&2
  exit 1
}

# The fixture switches to stage 2 (re-set blue scene / forced redraw) at 6s
# and exits at 10s, so wait until after 6s to capture the redraw stage and
# still leave headroom before exit for the resize capture.
sleep 2.2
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
