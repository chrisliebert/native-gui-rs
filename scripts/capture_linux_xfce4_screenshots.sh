#!/usr/bin/env bash
# Live-session Linux (GTK4) screenshot capture for native-gui-rs - XFCE4 lane.
#
# Captures a second GTK4 lane from a real XFCE4/X11 desktop session
# (docs/screenshots/linux-xfce4) so the committed WSL/Xvfb lane
# (docs/screenshots/linux) stays as-is and the gallery matrix shows both.
#
# Contamination guard: captures are always taken from the launched example's
# own top-level window:
#   1. the script refuses to run headless (no DISPLAY) or without a window
#      manager - the Xvfb lane is scripts/capture_linux_screenshots.sh,
#   2. the example binary is launched directly and its window is located by
#      PID via wmctrl, never the root window or the foreground window,
#   3. the window is grabbed with xwd -id (its own contents, so an overlapping
#      editor window cannot leak in) and converted with scripts/xwd_to_png.py,
#   4. when no window can be located the capture fails loudly; there is no
#      whole-desktop fallback,
#   5. the lane builds and runs from its own CARGO_TARGET_DIR
#      (target/capture-lane-xfce4) so a concurrent build can never swap the
#      example binary between the lane's build and its capture.

set -euo pipefail

ORIGINAL_ARGS=("$@")

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Hermetic build dir (B-473): never share ./target with other agents' builds.
# A concurrent `cargo build` landing between our build and our run swaps the
# example binary underneath the lane - observed as runs of one command exiting
# with "requires a native backend" (featureless binary), scanning a different
# dataset, or showing a stale UI. The lane gets its own target dir.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-${ROOT_DIR}/target/capture-lane-xfce4}"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/linux-xfce4"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs/xfce4"
FEATURE="gtk-backend"
STARTUP_DELAY="2.0"
WINDOW_TIMEOUT="20"
REGENERATE_GALLERY=1
declare -a EXAMPLE_FILTERS=()
declare -a examples=()

usage() {
  cat <<'EOF'
Usage: scripts/capture_linux_xfce4_screenshots.sh [options]

Captures GTK4 screenshots of native-gui-rs examples on a live XFCE4/X11
desktop session, window-scoped by PID (never the root window).

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name> [name ...]          Capture specific examples (repeatable; names
                                       may follow one flag and override --category)
  --output-dir <path>                  Output directory (default: docs/screenshots/linux-xfce4)
  --delay <seconds>                    Settle delay after the example window appears (default: 2.0)
  --timeout <seconds>                  Window discovery timeout per example (default: 20)
  --no-gallery                         Skip regenerating the gallery/manifest at the end
  -h, --help                           Show this help message

Requires a running window manager (Xfwm4 on the reference host), wmctrl, xwd
(x11-apps), xwininfo (x11-utils) and Python 3 with Pillow (xwd_to_png.py).
The headless Xvfb lane is scripts/capture_linux_screenshots.sh.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --category)
      CATEGORY="$2"
      shift 2
      ;;
    --example)
      shift
      added=0
      while [[ $# -gt 0 && "$1" != -* ]]; do
        EXAMPLE_FILTERS+=("$1")
        added=$((added + 1))
        shift
      done
      if [[ "${added}" -eq 0 ]]; then
        echo "--example needs at least one example name" >&2
        usage
        exit 1
      fi
      ;;
    --output-dir)
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --delay)
      STARTUP_DELAY="$2"
      shift 2
      ;;
    --timeout)
      WINDOW_TIMEOUT="$2"
      shift 2
      ;;
    --no-gallery)
      REGENERATE_GALLERY=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage
      exit 1
      ;;
  esac
done

CATEGORY="${CATEGORY:-all}"

# --- Guards: this lane is the live desktop, not a headless display ---------
if [[ -n "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  echo "Refusing to capture: this is the live-session XFCE4 lane." >&2
  echo "Use scripts/capture_linux_screenshots.sh for the headless Xvfb lane." >&2
  exit 1
fi
if [[ -z "${DISPLAY:-}" ]]; then
  echo "Refusing to capture: DISPLAY is not set (no X session)." >&2
  exit 1
fi

missing_tools=()
command -v wmctrl >/dev/null 2>&1 || missing_tools+=("wmctrl")
command -v xwd >/dev/null 2>&1 || missing_tools+=("xwd (x11-apps)")
command -v xwininfo >/dev/null 2>&1 || missing_tools+=("xwininfo (x11-utils)")
command -v python3 >/dev/null 2>&1 || missing_tools+=("python3")
if [[ "${#missing_tools[@]}" -gt 0 ]]; then
  echo "Refusing to capture: missing required tools: ${missing_tools[*]}" >&2
  exit 1
fi
if ! python3 -c "import PIL" >/dev/null 2>&1; then
  echo "Refusing to capture: Python Pillow is required by scripts/xwd_to_png.py (pip install pillow)." >&2
  exit 1
fi
if ! wmctrl -m >/dev/null 2>&1; then
  echo "Refusing to capture: no window manager responds on ${DISPLAY}." >&2
  echo "This lane captures a live desktop session; start the XFCE4 session or use the Xvfb lane." >&2
  exit 1
fi
if ! xwininfo -root >/dev/null 2>&1; then
  echo "Refusing to capture: the X display ${DISPLAY} is not reachable." >&2
  exit 1
fi

WM_NAME="$(wmctrl -m 2>/dev/null | sed -n 's/^Name: //p' || true)"
SESSION_THEME="$(xfconf-query -c xsettings -p /Net/ThemeName 2>/dev/null || true)"

mkdir -p "${OUTPUT_DIR}/apps" "${OUTPUT_DIR}/demos" "${OUTPUT_DIR}/widgets"
mkdir -p "${LOG_DIR}"

# Deterministic rendering: xwd reads the window's X pixmap, so software
# (cairo) rendering keeps every pixel capturable on hosts with GL/EGL drivers.
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
# GTK_THEME is intentionally left as-is: the lane captures the session theme
# (recorded in the lane log) unless the caller pins one.

# The lane log appends a dated run header (B-494): a failed run leaves durable
# evidence instead of overwriting the previous run's record.
{
  echo ""
  echo "=== run $(date -u '+%Y-%m-%d %H:%M:%S UTC') ==="
  echo "DISPLAY=${DISPLAY} WM=${WM_NAME:-unknown} xsettings.ThemeName=${SESSION_THEME:-unknown}"
  echo "renderer: GSK_RENDERER=${GSK_RENDERER} GDK_BACKEND=${GDK_BACKEND} (GTK_THEME=${GTK_THEME:-<session default>})"
} >> "${LOG_DIR}/lane.log"

# Outcome helper (B-494): the console keeps the lane's interface, and every
# line also lands in the durable lane log and - when an example is in flight -
# in that example's own log, which previously carried only build and app
# output, so a failed capture was invisible in the artifact it names.
outcome() {
  echo "$*"
  printf '[%s] %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S')" "$*" >> "${LOG_DIR}/lane.log"
  if [[ -n "${log_file:-}" ]]; then
    printf '[lane] %s\n' "$*" >> "${log_file}"
  fi
}

# --- Example selection ------------------------------------------------------
# Categories come from scripts/update_screenshot_gallery.py (the gallery's
# source of truth) so each capture lands in the subfolder the generator reads.
declare -A EXAMPLE_CATEGORY=()
while IFS=' ' read -r name category; do
  if [[ -n "${name}" ]]; then
    EXAMPLE_CATEGORY["${name}"]="${category}"
  fi
done < <(python3 - "${ROOT_DIR}" <<'PY'
import importlib.util
import pathlib
import sys

root = pathlib.Path(sys.argv[1])
spec = importlib.util.spec_from_file_location(
    "update_screenshot_gallery", root / "scripts" / "update_screenshot_gallery.py"
)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
for example in module.discover_examples():
    meta = module.EXAMPLE_METADATA.get(example, {})
    default = "widget" if example.startswith("gui_widget_") else "demo"
    print(example, meta.get("category", default))
PY
)

category_dir() {
  case "$1" in
    application) printf 'apps' ;;
    demo) printf 'demos' ;;
    *) printf 'widgets' ;;
  esac
}

if [[ "${#EXAMPLE_FILTERS[@]}" -gt 0 ]]; then
  for example in "${EXAMPLE_FILTERS[@]}"; do
    if [[ ! -f "${ROOT_DIR}/examples/${example}.rs" ]]; then
      echo "Unknown example: ${example} (no examples/${example}.rs)" >&2
      exit 1
    fi
    examples+=("${example}")
  done
else
  while IFS= read -r f; do
    name="${f%.rs}"
    name="${name##*/}"
    category="${EXAMPLE_CATEGORY[${name}]:-}"
    if [[ -z "${category}" ]]; then
      continue
    fi
    case "${CATEGORY}" in
      all) examples+=("${name}") ;;
      apps)
        if [[ "${category}" == "application" ]]; then
          examples+=("${name}")
        fi
        ;;
      widgets)
        if [[ "${category}" == "widget" ]]; then
          examples+=("${name}")
        fi
        ;;
      demos)
        if [[ "${category}" == "demo" ]]; then
          examples+=("${name}")
        fi
        ;;
    esac
  done < <(find "${ROOT_DIR}/examples" -maxdepth 1 -type f -name 'gui_*.rs' | sort)
  if [[ "${CATEGORY}" != "all" && "${CATEGORY}" != "apps" && "${CATEGORY}" != "widgets" && "${CATEGORY}" != "demos" ]]; then
    echo "Unknown category: ${CATEGORY}" >&2
    usage
    exit 1
  fi
fi

if [[ "${#examples[@]}" -eq 0 ]]; then
  echo "No matching examples found to capture." >&2
  exit 1
fi

echo "Capturing ${#examples[@]} examples on ${DISPLAY} (WM: ${WM_NAME:-unknown}, theme: ${SESSION_THEME:-session default})"

# --- Window discovery: the example's own window, located by PID ------------
largest_window_for_pid() {
  local pid="$1"
  local best="" best_area=0 wid _desktop wpid _x _y width height area

  while read -r wid _desktop wpid _x _y width height _rest; do
    [[ "${wpid}" == "${pid}" ]] || continue
    if [[ ! "${width}" =~ ^[0-9]+$ || ! "${height}" =~ ^[0-9]+$ ]]; then
      continue
    fi
    if [[ "${width}" -lt 80 || "${height}" -lt 80 ]]; then
      continue
    fi
    area=$((width * height))
    if [[ "${area}" -gt "${best_area}" ]]; then
      best_area="${area}"
      best="${wid}"
    fi
  done < <(wmctrl -lG -p 2>/dev/null || true)

  printf '%s' "${best}"
}

wait_for_window() {
  local pid="$1"
  local wid=""
  local deadline=$((SECONDS + WINDOW_TIMEOUT))
  while ((SECONDS < deadline)); do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 1
    fi
    wid="$(largest_window_for_pid "${pid}")"
    if [[ -n "${wid}" ]]; then
      printf '%s' "${wid}"
      return 0
    fi
    sleep 0.25
  done
  return 1
}

# Client geometry in screen coordinates: "x y width height" of the given
# window (xwininfo reports the client window itself, so the relay to a WM
# frame cannot shift the crop math).
client_geometry() {
  local hex="$1"
  xwininfo -id "${hex}" 2>/dev/null | awk '
    /Absolute upper-left X/ { x = $4 }
    /Absolute upper-left Y/ { y = $4 }
    /^  Width:/ { w = $2 }
    /^  Height:/ { h = $2 }
    END { if (w != "" && h != "") print x, y, w, h }'
}

screen_dimensions() {
  xwininfo -root 2>/dev/null | awk '
    /^  Width:/ { w = $2 }
    /^  Height:/ { h = $2 }
    END { if (w != "" && h != "") print w, h }'
}

# Top edge of a bottom-anchored dock (the XFCE panel), or the screen height
# when none is present. xwd returns screen content clipped to the screen, so
# a window that reaches under the panel would drag panel pixels into the
# capture; the loop crops at this line and records the note.
bottom_dock_top() {
  local screen_h="$1"
  local wid desk pid x y w h host title
  while read -r wid desk pid x y w h host title; do
    [[ "${desk}" == "-1" ]] || continue
    [[ -n "${y:-}" && -n "${h:-}" ]] || continue
    [[ "${y}" =~ ^-?[0-9]+$ && "${h}" =~ ^[0-9]+$ ]] || continue
    if xprop -id "${wid}" _NET_WM_WINDOW_TYPE 2>/dev/null | grep -q '_NET_WM_WINDOW_TYPE_DOCK'; then
      if [[ "${y}" -ge $((screen_h / 2)) ]]; then
        printf '%s' "${y}"
        return 0
      fi
    fi
  done < <(wmctrl -lG -p 2>/dev/null)
  printf '%s' "${screen_h}"
}

# Capture exactly the located window's own contents (never the root window);
# `crop_height` trims the dock band when the window reaches under the panel.
capture_window() {
  local wid="$1"
  local output_file="$2"
  local crop_height="${3:-0}"
  local hex_wid tmp_file
  hex_wid="$(printf '0x%x' "${wid}")"
  tmp_file="$(mktemp --suffix=.xwd)"

  if ! xwd -id "${hex_wid}" -silent -out "${tmp_file}"; then
    rm -f "${tmp_file}"
    return 1
  fi
  if ! python3 "${ROOT_DIR}/scripts/xwd_to_png.py" "${tmp_file}" "${output_file}"; then
    rm -f "${tmp_file}"
    return 1
  fi
  rm -f "${tmp_file}"

  if [[ "${crop_height}" -gt 0 ]]; then
    if ! python3 - "${output_file}" "${crop_height}" <<'PY'
import sys

from PIL import Image

image = Image.open(sys.argv[1])
crop_height = int(sys.argv[2])
if crop_height < image.height:
    image.crop((0, 0, image.width, crop_height)).save(sys.argv[1])
PY
    then
      rm -f "${output_file}"
      return 1
    fi
  fi

  if ! python3 - "${output_file}" <<'PY'
import sys

from PIL import Image

image = Image.open(sys.argv[1])
if image.width < 80 or image.height < 80:
    raise SystemExit(f"degenerate capture {image.width}x{image.height}")
PY
  then
    rm -f "${output_file}"
    return 1
  fi
}

graceful_stop() {
  local pid="$1"
  kill -INT "${pid}" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then return 0; fi
    sleep 0.1
  done
  kill -TERM "${pid}" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then return 0; fi
    sleep 0.1
  done
  kill -KILL "${pid}" >/dev/null 2>&1 || true
}

# `gui_photo_gallery` scans a folder pinned through NGRS_GALLERY_FOLDER; seed
# the same deterministic sample set the other lanes use (B-363/B-450) so the
# cell shows the gallery instead of the empty-library state.
GALLERY_FIXTURE_DIR="${ROOT_DIR}/target/capture-samples/b243-samples"
GALLERY_APPDATA_DIR="${ROOT_DIR}/target/capture-appdata-xfce4"
prepare_gallery_fixture() {
  rm -rf "${GALLERY_FIXTURE_DIR}"
  mkdir -p "${GALLERY_FIXTURE_DIR}" "${GALLERY_APPDATA_DIR}/data" "${GALLERY_APPDATA_DIR}/config"
  python3 - "${GALLERY_FIXTURE_DIR}" <<'PY'
import pathlib
import sys

from PIL import Image, ImageDraw, ImageFont

colors = [
    "#c0392b", "#e67e22", "#f1c40f", "#2ecc71", "#1abc9c", "#3498db",
    "#9b59b6", "#34495e", "#e74c3c", "#16a085", "#8e44ad", "#d35400",
]
out = pathlib.Path(sys.argv[1])
font = None
for candidate in (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
):
    if pathlib.Path(candidate).is_file():
        font = ImageFont.truetype(candidate, 34)
        break

for index, color in enumerate(colors, start=1):
    image = Image.new("RGB", (320, 220), color)
    draw = ImageDraw.Draw(image)
    text = f"Sample {index}"
    if font is not None:
        draw.text((16, 92), text, fill="white", font=font)
    else:
        draw.text((16, 100), text, fill="white")
    image.save(out / f"sample-{index:02d}.png")
PY
}

# `gui_file_manager` opens the user's home directory unless
# `NGRS_FILE_MANAGER_FOLDER` pins a capture fixture (GALLERY-016/B-366). The
# live lane must never commit personal file names, so seed the same synthetic
# tree the Windows lane uses and pin the XDG homes to scratch directories.
FILE_MANAGER_FIXTURE_DIR="${ROOT_DIR}/target/capture-samples/file-manager-fixture"
prepare_file_manager_fixture() {
  rm -rf "${FILE_MANAGER_FIXTURE_DIR}"
  local dir
  for dir in Documents Pictures Projects Downloads src docs; do
    mkdir -p "${FILE_MANAGER_FIXTURE_DIR}/${dir}"
  done
  printf '# Fixture project\nDeterministic capture content.\n' > "${FILE_MANAGER_FIXTURE_DIR}/readme.md"
  printf 'Synthetic notes for capture runs.\n' > "${FILE_MANAGER_FIXTURE_DIR}/notes.txt"
  printf 'item,amount\nwidgets,42\ngadgets,7\n' > "${FILE_MANAGER_FIXTURE_DIR}/budget.csv"
  printf 'fn main() { println!("fixture"); }\n' > "${FILE_MANAGER_FIXTURE_DIR}/main.rs"
  printf '[package]\nname = "fixture"\nversion = "0.1.0"\n' > "${FILE_MANAGER_FIXTURE_DIR}/Cargo.toml"
  printf 'Q1..Q4 fixture report.\n' > "${FILE_MANAGER_FIXTURE_DIR}/Documents/quarterly.txt"
  printf 'pub fn run() { }\n' > "${FILE_MANAGER_FIXTURE_DIR}/src/app.rs"
  printf '# Fixture design doc\n' > "${FILE_MANAGER_FIXTURE_DIR}/docs/design.md"
}

failures=0
captured=0

for example in "${examples[@]}"; do
  category="${EXAMPLE_CATEGORY[${example}]:-widget}"
  dest_dir="${OUTPUT_DIR}/$(category_dir "${category}")"
  dest_file="${dest_dir}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"
  printf '=== %s lane run %s ===\n' "${example}" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" > "${log_file}"

  auto_open_file_chooser="0"
  if [[ "${example}" == "gui_widget_file_chooser_dialog" ]]; then
    auto_open_file_chooser="1"
  fi

  gallery_env=()
  if [[ "${example}" == "gui_photo_gallery" ]]; then
    prepare_gallery_fixture
    gallery_env=(
      "NGRS_GALLERY_FOLDER=${GALLERY_FIXTURE_DIR}"
      "XDG_DATA_HOME=${GALLERY_APPDATA_DIR}/data"
      "XDG_CONFIG_HOME=${GALLERY_APPDATA_DIR}/config"
    )
  fi

  file_manager_env=()
  if [[ "${example}" == "gui_file_manager" ]]; then
    prepare_file_manager_fixture
    file_manager_env=(
      "NGRS_FILE_MANAGER_FOLDER=${FILE_MANAGER_FIXTURE_DIR}"
      "XDG_DATA_HOME=${GALLERY_APPDATA_DIR}/data"
      "XDG_CONFIG_HOME=${GALLERY_APPDATA_DIR}/config"
    )
  fi

  outcome "[build] cargo build --features ${FEATURE} --example ${example}"
  if ! (cd "${ROOT_DIR}" && cargo build --features "${FEATURE}" --example "${example}") >>"${log_file}" 2>&1; then
    outcome "[fail] ${example}: build failed (see ${log_file})"
    failures=$((failures + 1))
    continue
  fi

  exe="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}/debug/examples/${example}"
  if [[ ! -x "${exe}" ]]; then
    outcome "[fail] ${example}: binary not found at ${exe}"
    failures=$((failures + 1))
    continue
  fi

  outcome "[run] ${exe}"
  (
    cd "${ROOT_DIR}"
    export NGRS_AUTO_OPEN_FILE_CHOOSER="${auto_open_file_chooser}"
    # GTK4 carries its own input-method handling; a host GTK_IM_MODULE (fcitx
    # and friends) only produces 'No IM module matching' noise in every
    # capture log (B-494).
    unset GTK_IM_MODULE
    exec env "${gallery_env[@]}" "${file_manager_env[@]}" "${exe}"
  ) >>"${log_file}" 2>&1 &
  app_pid=$!

  if ! wid="$(wait_for_window "${app_pid}")"; then
    outcome "[fail] ${example}: no visible example window within ${WINDOW_TIMEOUT}s (see ${log_file})"
    failures=$((failures + 1))
    graceful_stop "${app_pid}"
    wait "${app_pid}" >/dev/null 2>&1 || true
    continue
  fi

  # Move and raise the example so the capture never inherits a neighbouring
  # window: every example lands in the same deterministic spot, clear of the
  # bottom panel for windows that fit the work area.
  hex_wid="$(printf '0x%x' "${wid}")"
  wmctrl -i -r "${hex_wid}" -e 0,60,60,-1,-1 >/dev/null 2>&1 || true
  wmctrl -i -R "${hex_wid}" >/dev/null 2>&1 || wmctrl -i -a "${hex_wid}" >/dev/null 2>&1 || true

  sleep "${STARTUP_DELAY}"

  # Some examples declare a minimum size larger than the screen (e.g.
  # gui_todo_board: 2118x1474 on a 2560x1440 desktop), so they slide under the
  # panel. xwd returns screen content clipped to the screen, so crop the
  # capture at the panel's top edge and record the note.
  crop_height=0
  if read -r client_x client_y client_w client_h < <(client_geometry "${hex_wid}"); then
    if [[ -n "${client_h:-}" && "${client_y}" =~ ^-?[0-9]+$ ]]; then
      read -r _screen_w screen_h < <(screen_dimensions)
      panel_top="$(bottom_dock_top "${screen_h:-0}")"
      if [[ "${panel_top}" =~ ^[0-9]+$ && "${panel_top}" -gt "${client_y}" && $((client_y + client_h)) -gt "${panel_top}" ]]; then
        crop_height=$((panel_top - client_y))
        outcome "[note] ${example}: window ${client_w}x${client_h} at ${client_x},${client_y} reaches under the panel; cropping at ${crop_height}px"
      fi
    fi
  fi

  if capture_window "${wid}" "${dest_file}" "${crop_height}"; then
    captured=$((captured + 1))
    outcome "[ok] ${dest_file} (window ${hex_wid})"
  else
    outcome "[fail] ${example}: capture of window ${hex_wid} failed"
    failures=$((failures + 1))
  fi

  graceful_stop "${app_pid}"
  wait "${app_pid}" >/dev/null 2>&1 || true
done

outcome "XFCE4 lane capture finished: ${captured} captured, ${failures} failures."

if [[ "${REGENERATE_GALLERY}" -eq 1 ]]; then
  echo "Updating cross-platform screenshot gallery..."
  python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
fi

exit "${failures}"
