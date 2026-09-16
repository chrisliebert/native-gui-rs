#!/usr/bin/env bash
# Capture evidence for the GTK CanvasSurface paint path (B-303).
# The script is intentionally separate from the gallery capture: it asserts
# that the paint app's self-demo produces a real, non-trivial window image.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${1:-${ROOT_DIR}/target/canvas-evidence/gtk}"
OUTPUT_FILE="${OUTPUT_DIR}/gui_paint_surface.png"
ASSET="${ROOT_DIR}/examples/assets/image.png"
XVFB_ARGS="-a -s -screen 0 1440x900x24"

if [[ -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || {
    echo "xvfb-run is required for GTK canvas evidence" >&2
    exit 1
  }
  export NGRS_SCREENSHOT_UNDER_XVFB=1
  exec xvfb-run ${XVFB_ARGS} "$0" "$OUTPUT_DIR"
fi

[[ -n "${DISPLAY:-}" ]] || { echo "DISPLAY is required under Xvfb" >&2; exit 1; }
[[ -f "${ASSET}" ]] || { echo "missing fixture: ${ASSET}" >&2; exit 1; }
command -v xdotool >/dev/null 2>&1 || { echo "xdotool is required" >&2; exit 1; }
command -v import >/dev/null 2>&1 || { echo "ImageMagick import is required" >&2; exit 1; }

mkdir -p "${OUTPUT_DIR}"
export GTK_THEME="${GTK_THEME:-Adwaita}"

(cd "${ROOT_DIR}" && cargo build --features gtk-backend --example gui_paint)
EXE="${ROOT_DIR}/target/debug/examples/gui_paint"

(
  cd "${ROOT_DIR}"
  export NGRS_PAINT_SELF_DEMO="${ASSET}"
  export NGRS_PAINT_AUTOCLOSE_MS=5000
  exec "${EXE}"
) >"${OUTPUT_DIR}/gui_paint.log" 2>&1 &
APP_PID=$!
cleanup() {
  kill -INT "${APP_PID}" >/dev/null 2>&1 || true
  wait "${APP_PID}" >/dev/null 2>&1 || true
}
trap cleanup EXIT

WINDOW=""
for _ in {1..60}; do
  WINDOW="$(xdotool search --onlyvisible --pid "${APP_PID}" 2>/dev/null | head -n 1 || true)"
  [[ -n "${WINDOW}" ]] && break
  sleep 0.25
done
[[ -n "${WINDOW}" ]] || { echo "gui_paint window was not found" >&2; exit 1; }

sleep 1
import -window "$(printf '0x%x' "${WINDOW}")" "${OUTPUT_FILE}"

BYTES="$(wc -c <"${OUTPUT_FILE}")"
[[ "${BYTES}" -gt 1024 ]] || { echo "canvas evidence is too small: ${BYTES} bytes" >&2; exit 1; }

grep -q "canvas surface applied" "${OUTPUT_DIR}/gui_paint.log" || {
  echo "gui_paint did not report a successful CanvasSurface application" >&2
  exit 1
}

# Reject a blank white capture. The exact pixels are backend/theme dependent,
# but a painted raster surface must produce more than a uniform white frame.
MEAN="$(convert "${OUTPUT_FILE}" -alpha off -format '%[fx:mean]' info:)"
awk -v mean="${MEAN}" 'BEGIN { if (mean >= 0.995) exit 1 }' || {
  echo "canvas evidence appears blank (mean=${MEAN})" >&2
  exit 1
}

# The self-demo draws a deterministic red diagonal after loading the fixture.
# Probe the whole window rather than assuming a particular GTK decoration or
# canvas origin, which can vary between Xvfb themes and GTK versions.
RED_MEAN="$(convert "${OUTPUT_FILE}" -alpha off -fuzz 12% -fill white -opaque '#dc1e1e' -format '%[fx:mean]' info:)"
awk -v red="${RED_MEAN}" 'BEGIN { if (red <= 0.0001) exit 1 }' || {
  echo "canvas evidence contains no measurable red self-demo stroke (mean=${RED_MEAN})" >&2
  exit 1
}

echo "GTK CanvasSurface evidence: ${OUTPUT_FILE} (${BYTES} bytes, mean=${MEAN}, red=${RED_MEAN})"
