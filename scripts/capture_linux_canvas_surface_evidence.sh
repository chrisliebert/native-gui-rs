#!/usr/bin/env bash
# Capture evidence for the GTK CanvasSurface paint path (B-303).
# The script is intentionally separate from the gallery capture: it asserts
# that the paint app's self-demo produces a real window image, that the
# rendered canvas is pixel-identical to the source asset (no editor grid,
# no scaling), and that an X11 pointer click paints the mapped image pixel.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Honour CARGO_TARGET_DIR (B-433 pattern): CI and WSL lanes may build into a
# shared or private target directory instead of the in-tree one.
TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}"
OUTPUT_DIR="${1:-${TARGET_DIR}/canvas-evidence/gtk}"
OUTPUT_FILE="${OUTPUT_DIR}/gui_drawing_board_surface.png"
ASSET="${ROOT_DIR}/apps/native-gui-examples/examples/assets/image.png"
[[ -f "${ASSET}" ]] || ASSET="${ROOT_DIR}/examples/assets/image.png"
# Bash array so the multi-word server args stay one `-s` value; a plain
# string expansion makes `-screen` the value of `-s` and breaks xvfb-run.
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

if [[ -z "${NATIVE_GUI_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  command -v xvfb-run >/dev/null 2>&1 || {
    echo "xvfb-run is required for GTK canvas evidence" >&2
    exit 1
  }
  export NATIVE_GUI_SCREENSHOT_UNDER_XVFB=1
  # `bash "$0"`: the script is not required to carry the exec bit in git.
  exec xvfb-run "${XVFB_ARGS[@]}" bash "$0" "$OUTPUT_DIR"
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

(cd "${ROOT_DIR}" && cargo build --features gtk-backend --example gui_drawing_board)
EXE="${TARGET_DIR}/debug/examples/gui_drawing_board"

(
  cd "${ROOT_DIR}"
  export NATIVE_GUI_PAINT_SELF_DEMO="${ASSET}"
  # The autoclose variable follows the example's crate name
  # (NATIVE_GUI_<APP>_AUTOCLOSE_MS), so gui_drawing_board reads
  # NATIVE_GUI_DRAWING_BOARD_AUTOCLOSE_MS. Without it the app never exits.
  export NATIVE_GUI_DRAWING_BOARD_AUTOCLOSE_MS=30000
  exec "${EXE}"
) >"${OUTPUT_DIR}/gui_drawing_board.log" 2>&1 &
APP_PID=$!
cleanup() {
  # Background jobs of a non-interactive shell start with SIGINT ignored, so
  # follow up with TERM instead of waiting for the autoclose timer.
  kill -INT "${APP_PID}" >/dev/null 2>&1 || true
  kill -TERM "${APP_PID}" >/dev/null 2>&1 || true
  wait "${APP_PID}" >/dev/null 2>&1 || true
}
trap cleanup EXIT

WINDOW=""
for _ in {1..60}; do
  WINDOW="$(xdotool search --onlyvisible --pid "${APP_PID}" 2>/dev/null | head -n 1 || true)"
  [[ -n "${WINDOW}" ]] && break
  sleep 0.25
done
[[ -n "${WINDOW}" ]] || { echo "gui_drawing_board window was not found" >&2; exit 1; }

sleep 1
WIN_ID="$(printf '0x%x' "${WINDOW}")"
import -window "${WIN_ID}" "${OUTPUT_FILE}"

BYTES="$(wc -c <"${OUTPUT_FILE}")"
[[ "${BYTES}" -gt 1024 ]] || { echo "canvas evidence is too small: ${BYTES} bytes" >&2; exit 1; }

grep -q "canvas surface applied" "${OUTPUT_DIR}/gui_drawing_board.log" || {
  echo "gui_drawing_board did not report a successful CanvasSurface application" >&2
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
# The self-demo draws an exact #dc1e1e diagonal from image (8,8) to (312,192).
# Exact-colour connected components isolate it even though the palette's Red
# swatch uses the same colour: the stroke is the widest exact-red blob, so its
# bounding box gives the canvas origin (bbox min - (8,8)) without any
# assumption about the palette or canvas position. The extent assertions fail
# on a missing/short stroke, and the asset comparison further down (AE must
# stay near 0) independently validates the derived origin.
STROKE="$(convert "${OUTPUT_FILE}" -alpha off -fuzz 0 \
  -fill black +opaque '#dc1e1e' -fill white -opaque '#dc1e1e' \
  -define connected-components:verbose=true -define connected-components:area-threshold=50 \
  -connected-components 8 null: 2>&1 \
  | awk '/255,255,255/ { split($2, g, "x"); w=g[1]+0; if (w > best) { best=w; bbox=$2 } } END { print bbox }')"
[[ "${STROKE}" =~ ^([0-9]+)x([0-9]+)\+([0-9]+)\+([0-9]+)$ ]] || {
  echo "self-demo stroke not found in the capture (widest exact-red blob '${STROKE}')" >&2
  exit 1
}
ST_W="${BASH_REMATCH[1]}"
ST_H="${BASH_REMATCH[2]}"
ST_X="${BASH_REMATCH[3]}"
ST_Y="${BASH_REMATCH[4]}"
CANVAS_X=$((ST_X - 8))
CANVAS_Y=$((ST_Y - 8))
awk -v w="${ST_W}" -v h="${ST_H}" \
  'BEGIN { if (w < 296 || w > 316 || h < 176 || h > 196) exit 1 }' || {
  echo "self-demo stroke extent ${ST_W}x${ST_H} is outside the expected ~305x185" >&2
  exit 1
}
awk -v x="${CANVAS_X}" -v y="${CANVAS_Y}" -v cw="${CAP_W}" -v ch="${CAP_H}" \
  'BEGIN { if (x < 0 || y < 0 || x + 320 > cw || y + 200 > ch) exit 1 }' || {
  echo "canvas location ${CANVAS_X},${CANVAS_Y} falls outside the capture" >&2
  exit 1
}

# --- Probe 1: pointer-to-pixel mapping ---------------------------------------
# Run this while the window is still alive: click the canvas at image pixel
# (250,60) through X11 and assert the dab lands there — the app maps pointer
# coordinates 1:1 to image pixels, so the dab must appear at window position
# canvas origin + (250,60). The fixture is pure white there and contains no
# exact #dc1e1e pixels, so any exact red in the 24x24 probe area is the click.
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
# The self-demo leaves the Line tool active, and a zero-length line stroke
# paints nothing, so switch to Pencil first: a single click then paints a dab
# at the pressed pixel. Use the Tools > Pencil accelerator (Ctrl+1) rather
# than a hard-coded toolbar coordinate: the toolbar now leads with
# New/Save/Undo/Redo/Clear, so the old (25,40) click hit "New" and wiped the
# canvas instead of selecting Pencil.
# `--sync` waits for a window-manager reply; Xvfb runs without one, so bound it.
timeout 10 xdotool windowactivate --sync "${WINDOW}" >/dev/null 2>&1 \
  || timeout 10 xdotool windowfocus --sync "${WINDOW}" >/dev/null 2>&1 || true
sleep 0.3
# No --window: XSendEvent-synthesised keys are ignored by GTK; send via XTEST
# to the focused window instead.
xdotool key --clearmodifiers ctrl+1
sleep 0.5
# Warp first, let GDK process the motion, then press: a combined
# `mousemove ... click` can deliver the press before the surface has routed
# the pointer, and GTK then drops the click.
xdotool mousemove --window "${WINDOW}" "${CLICK_WX}" "${CLICK_WY}"
sleep 0.3
xdotool click 1
sleep 0.8
POST_FILE="${OUTPUT_DIR}/gui_drawing_board_surface_post_click.png"
import -window "${WIN_ID}" "${POST_FILE}"
convert "${POST_FILE}" -crop "24x24+$((CLICK_WX - 12))+$((CLICK_WY - 12))" +repage \
  "${OUTPUT_DIR}/probe_click_post.png"
POST_RED="$(red_fraction "${OUTPUT_DIR}/probe_click_post.png")"
# The default brush is 1 px, so one click paints a single pixel: 1/576 of the
# 24x24 probe (~0.0017). Require at least that, and require it on the clicked
# pixel itself (a 3x3 window allows for rounding) so the mapping stays checked.
convert "${POST_FILE}" -crop "3x3+$((CLICK_WX - 1))+$((CLICK_WY - 1))" +repage \
  "${OUTPUT_DIR}/probe_click_center.png"
CENTER_RED="$(red_fraction "${OUTPUT_DIR}/probe_click_center.png")"
awk -v post="${POST_RED}" -v center="${CENTER_RED}" \
  'BEGIN { if (post < 0.0015 || center <= 0) exit 1 }' || {
  echo "pointer click did not paint image (${CLICK_SX},${CLICK_SY}) (red fraction=${POST_RED}, at the pixel=${CENTER_RED})" >&2
  exit 1
}

# The remaining probes analyze the saved base capture, so they run after the
# live window is no longer needed (the heavy `txt:` dump is the slowest step).

# --- Probe 2: pixel truth and grid-dot suppression ---------------------------
# Compare a diagonal-free region of the rendered canvas (image px 180..300 x
# 10..50) with the source asset. A 1:1 blit matches exactly; an injected
# editor grid, scaling, or a stale surface shows up as differing pixels.
convert "${OUTPUT_FILE}" \
  -crop "120x40+$((CANVAS_X + 180))+$((CANVAS_Y + 10))" +repage \
  "${OUTPUT_DIR}/probe_capture.png"
convert "${ASSET}" -crop "120x40+180+10" +repage "${OUTPUT_DIR}/probe_asset.png"
AE="$(compare -metric AE "${OUTPUT_DIR}/probe_capture.png" "${OUTPUT_DIR}/probe_asset.png" \
  "${OUTPUT_DIR}/probe_diff.png" 2>&1 || true)"
# ImageMagick 6 prints "12"; ImageMagick 7 prints "12 (0.000183)". Keep the count.
AE="${AE%% *}"
[[ "${AE}" =~ ^[0-9]+(\.[0-9]+)?$ ]] || { echo "asset comparison failed: ${AE}" >&2; exit 1; }
awk -v ae="${AE}" 'BEGIN { if (ae > 8) exit 1 }' || {
  echo "rendered canvas deviates from the source asset (AE=${AE} differing pixels)" >&2
  exit 1
}

echo "GTK CanvasSurface evidence: ${OUTPUT_FILE} (${BYTES} bytes, mean=${MEAN})"
echo "  canvas origin ${CANVAS_X},${CANVAS_Y}; stroke extent ${ST_W}x${ST_H} (expected ~305x185)"
echo "  asset match AE=${AE} over 120x40 at image (180,10)"
echo "  pointer click at image (${CLICK_SX},${CLICK_SY}) -> red fraction ${PRE_RED} -> ${POST_RED} (${POST_FILE})"
