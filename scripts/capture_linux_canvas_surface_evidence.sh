#!/usr/bin/env bash
# Capture evidence for the GTK CanvasSurface paint path (B-303).
# The script is intentionally separate from the gallery capture: it asserts
# that the paint app's self-demo produces a real window image, that the
# rendered canvas is pixel-identical to the source asset (no editor grid,
# no scaling), and that an X11 pointer click paints the mapped image pixel.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${1:-${ROOT_DIR}/target/canvas-evidence/gtk}"
OUTPUT_FILE="${OUTPUT_DIR}/gui_paint_surface.png"
ASSET="${ROOT_DIR}/examples/assets/image.png"
# Bash array so the multi-word server args stay one `-s` value; a plain
# string expansion makes `-screen` the value of `-s` and breaks xvfb-run.
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

if [[ -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || {
    echo "xvfb-run is required for GTK canvas evidence" >&2
    exit 1
  }
  export NGRS_SCREENSHOT_UNDER_XVFB=1
  exec xvfb-run "${XVFB_ARGS[@]}" "$0" "$OUTPUT_DIR"
fi

[[ -n "${DISPLAY:-}" ]] || { echo "DISPLAY is required under Xvfb" >&2; exit 1; }
[[ -f "${ASSET}" ]] || { echo "missing fixture: ${ASSET}" >&2; exit 1; }
command -v xdotool >/dev/null 2>&1 || { echo "xdotool is required" >&2; exit 1; }
command -v import >/dev/null 2>&1 || { echo "ImageMagick import is required" >&2; exit 1; }

mkdir -p "${OUTPUT_DIR}"
export GTK_THEME="${GTK_THEME:-Adwaita}"
# GTK4's EGL/zink probing fails under Xvfb without these (B-433): the window
# never maps and every capture attempt times out.
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"

(cd "${ROOT_DIR}" && cargo build --features gtk-backend --example gui_paint)
EXE="${ROOT_DIR}/target/debug/examples/gui_paint"

(
  cd "${ROOT_DIR}"
  export NGRS_PAINT_SELF_DEMO="${ASSET}"
  export NGRS_PAINT_AUTOCLOSE_MS=8000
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
WIN_ID="$(printf '0x%x' "${WINDOW}")"
import -window "${WIN_ID}" "${OUTPUT_FILE}"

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

read -r CAP_W CAP_H <<<"$(identify -format '%w %h' "${OUTPUT_FILE}")"

# --- Locate the canvas -------------------------------------------------------
# The asset renders 1:1 somewhere in the window; the subimage search finds
# that origin, so every later probe uses real coordinates instead of theme- or
# GTK-version-dependent assumptions.
SEARCH="$(compare -metric RMSE -subimage-search "${OUTPUT_FILE}" "${ASSET}" \
  "${OUTPUT_DIR}/canvas_search.png" 2>&1 || true)"
LOC="$(printf '%s' "${SEARCH}" | sed -n 's/.*@ \([0-9][0-9]*\),\([0-9][0-9]*\).*/\1 \2/p')"
[[ -n "${LOC}" ]] || { echo "canvas not located in the capture: ${SEARCH}" >&2; exit 1; }
read -r CANVAS_X CANVAS_Y <<<"${LOC}"
awk -v x="${CANVAS_X}" -v y="${CANVAS_Y}" -v cw="${CAP_W}" -v ch="${CAP_H}" \
  'BEGIN { if (x < 0 || y < 0 || x + 320 > cw || y + 200 > ch) exit 1 }' || {
  echo "canvas location ${CANVAS_X},${CANVAS_Y} falls outside the capture" >&2
  exit 1
}

# --- Probe 1: pixel truth and grid-dot suppression ---------------------------
# Compare a diagonal-free region of the rendered canvas (image px 180..300 x
# 10..50) with the source asset. A 1:1 blit matches exactly; an injected
# editor grid, scaling, or a stale surface shows up as differing pixels.
convert "${OUTPUT_FILE}" \
  -crop "120x40+$((CANVAS_X + 180))+$((CANVAS_Y + 10))" +repage \
  "${OUTPUT_DIR}/probe_capture.png"
convert "${ASSET}" -crop "120x40+180+10" +repage "${OUTPUT_DIR}/probe_asset.png"
AE="$(compare -metric AE "${OUTPUT_DIR}/probe_capture.png" "${OUTPUT_DIR}/probe_asset.png" \
  "${OUTPUT_DIR}/probe_diff.png" 2>&1 || true)"
[[ "${AE}" =~ ^[0-9]+$ ]] || { echo "asset comparison failed: ${AE}" >&2; exit 1; }
awk -v ae="${AE}" 'BEGIN { if (ae > 8) exit 1 }' || {
  echo "rendered canvas deviates from the source asset (AE=${AE} differing pixels)" >&2
  exit 1
}

# --- Probe 2: self-demo stroke extent ----------------------------------------
# The self-demo draws an exact #dc1e1e diagonal from image (8,8) to (312,192)
# with the size-3 brush. The fixture contains no exact matches, so an exact-
# colour mask isolates the stroke; its bounding box pins the coordinate scale.
BBOX="$(convert "${OUTPUT_FILE}" -crop "320x200+${CANVAS_X}+${CANVAS_Y}" +repage \
  -alpha off -fuzz 0 -fill black +opaque '#dc1e1e' -fill white -opaque '#dc1e1e' txt:- \
  | awk -F'[:, ]+' '/#FFFFFF/ {x=$1; y=$2; if (n==0||x<minx) minx=x; if (n==0||x>maxx) maxx=x; if (n==0||y<miny) miny=y; if (n==0||y>maxy) maxy=y; n++} END {printf "%d %d %d %d %d", n, minx, miny, maxx, maxy}')"
read -r RED_PX BX0 BY0 BX1 BY1 <<<"${BBOX}"
awk -v n="${RED_PX:-0}" 'BEGIN { if (n < 250) exit 1 }' || {
  echo "self-demo stroke missing or too short (${RED_PX} exact pixels)" >&2
  exit 1
}
awk -v x0="${BX0}" -v y0="${BY0}" -v x1="${BX1}" -v y1="${BY1}" \
  'BEGIN { if (x0 < 6 || x0 > 12 || y0 < 6 || y0 > 12 || x1 < 308 || x1 > 316 || y1 < 188 || y1 > 196) exit 1 }' || {
  echo "stroke bbox (${BX0},${BY0})..(${BX1},${BY1}) is outside the expected (8,8)..(312,192)" >&2
  exit 1
}

# --- Probe 3: pointer-to-pixel mapping ---------------------------------------
# Click the canvas at image pixel (250,60) through X11 and assert the dab
# lands there: the app maps pointer coordinates 1:1 to image pixels, so the
# dab must appear at window position canvas origin + (250,60). The fixture is
# pure white there and contains no exact #dc1e1e pixels, so any exact red in
# the 24x24 probe area comes from the click.
CLICK_SX=250
CLICK_SY=60
CLICK_WX=$((CANVAS_X + CLICK_SX))
CLICK_WY=$((CANVAS_Y + CLICK_SY))
red_fraction() {
  convert "$1" -alpha off -fuzz 0 -fill black +opaque '#dc1e1e' \
    -fill white -opaque '#dc1e1e' -format '%[fx:mean]' info:
}
convert "${OUTPUT_FILE}" -crop "24x24+$((CLICK_WX - 12))+$((CLICK_WY - 12))" +repage \
  "${OUTPUT_DIR}/probe_click_pre.png"
PRE_RED="$(red_fraction "${OUTPUT_DIR}/probe_click_pre.png")"
awk -v pre="${PRE_RED}" 'BEGIN { if (pre > 0.001) exit 1 }' || {
  echo "click probe area already contains red before the click (fraction=${PRE_RED})" >&2
  exit 1
}
xdotool mousemove --window "${WINDOW}" "${CLICK_WX}" "${CLICK_WY}" click 1
sleep 0.6
POST_FILE="${OUTPUT_DIR}/gui_paint_surface_post_click.png"
import -window "${WIN_ID}" "${POST_FILE}"
convert "${POST_FILE}" -crop "24x24+$((CLICK_WX - 12))+$((CLICK_WY - 12))" +repage \
  "${OUTPUT_DIR}/probe_click_post.png"
POST_RED="$(red_fraction "${OUTPUT_DIR}/probe_click_post.png")"
awk -v post="${POST_RED}" 'BEGIN { if (post < 0.003) exit 1 }' || {
  echo "pointer click did not paint image (${CLICK_SX},${CLICK_SY}) (red fraction=${POST_RED})" >&2
  exit 1
}

echo "GTK CanvasSurface evidence: ${OUTPUT_FILE} (${BYTES} bytes, mean=${MEAN})"
echo "  canvas origin ${CANVAS_X},${CANVAS_Y}; asset match AE=${AE} over 120x40 at image (180,10)"
echo "  stroke bbox (${BX0},${BY0})..(${BX1},${BY1}) from ${RED_PX} exact pixels"
echo "  pointer click at image (${CLICK_SX},${CLICK_SY}) -> red fraction ${PRE_RED} -> ${POST_RED} (${POST_FILE})"
