#!/usr/bin/env bash
# Automated Linux (GTK4) GUI Screenshot Capture Script for native-gui-rs.
# Captures native GTK4 screenshots for widgets, applications, and demos.
#
# Contamination guard (CAPTURE-001): captures are always taken from a headless
# Xvfb display and cropped to the launched example's own top-level window:
#   1. the script re-executes itself under xvfb-run and refuses to run without
#      it, so an editor/terminal window on a live desktop can never be captured,
#   2. the example binary is launched directly and its window is located by PID
#      (xdotool/wmctrl), never the root window or the foreground window,
#   3. when no window can be located the capture fails loudly; the script never
#      falls back to a whole-desktop screenshot.

set -euo pipefail

ORIGINAL_ARGS=("$@")

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/linux"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.0"
FEATURE="gtk-backend"
CATEGORY="all"
declare -a EXAMPLE_FILTERS=()
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

usage() {
  cat <<'EOF'
Usage: scripts/capture_linux_screenshots.sh [options]

Captures GTK4 native screenshots for native-gui-rs examples.

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name> [name ...]          Capture specific examples (repeatable; names
                                       may follow one flag and override --category)
  --output-dir <path>                  Output directory (default: docs/screenshots/linux)
  --delay <seconds>                    Settle delay after the example window appears (default: 2.0)
  --xvfb-args <args>                   Args passed to xvfb-run when re-executing headless
  -h, --help                           Show this help message

Requires xvfb-run (the script refuses to capture on a live desktop), xdotool or
wmctrl (to locate the example's own window by PID), and imagemagick (import) or
scrot (to capture that window).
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
      # Names may follow one flag (`--example a b c`) or repeat
      # (`--example a --example b`); the next option ends the list.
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
    --xvfb-args)
      read -r -a XVFB_ARGS <<< "$2"
      shift 2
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

# Xvfb is required: a live desktop can leak the editor/terminal into a capture.
# Re-exec inside xvfb-run when available; refuse to continue when it is not.
if [[ -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NGRS_SCREENSHOT_UNDER_XVFB=1
    if [[ "${#ORIGINAL_ARGS[@]}" -gt 0 ]]; then
      exec xvfb-run "${XVFB_ARGS[@]}" "$0" "${ORIGINAL_ARGS[@]}"
    fi
    exec xvfb-run "${XVFB_ARGS[@]}" "$0"
  fi
  echo "Refusing to capture: xvfb-run was not found and this script is not running under Xvfb." >&2
  echo "Install xvfb (e.g. 'sudo apt-get install -y xvfb') so captures cannot pick up the live desktop." >&2
  exit 1
fi

if [[ -z "${DISPLAY:-}" ]]; then
  echo "Running under Xvfb but DISPLAY is not set. Refusing to capture." >&2
  exit 1
fi

mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"
mkdir -p "${LOG_DIR}"

# The lane log appends a dated run header (B-494): a failed run leaves durable
# evidence instead of overwriting the previous run's record.
{
  echo ""
  echo "=== run $(date -u '+%Y-%m-%d %H:%M:%S UTC') ==="
  echo "lane: Xvfb (DISPLAY=${DISPLAY:-<xvfb>}) renderer GSK_RENDERER=${GSK_RENDERER:-cairo} GTK_THEME=${GTK_THEME:-Adwaita}"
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

export GTK_THEME="${GTK_THEME:-Adwaita}"

# Xvfb has no GPU: without these GTK4 fails EGL/zink driver probing and never
# maps a window, so window discovery times out on every example.
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"

# Window discovery: the example's own window is located by PID, mirroring
# scripts/capture_windows_screenshots.ps1. Without a discovery tool the script
# fails instead of saving a whole-desktop screenshot.
if command -v xdotool >/dev/null 2>&1; then
  WINDOW_TOOL="xdotool"
elif command -v wmctrl >/dev/null 2>&1; then
  WINDOW_TOOL="wmctrl"
else
  echo "Refusing to capture: neither xdotool nor wmctrl is installed, so the example's own" >&2
  echo "window cannot be located. Install one (e.g. 'sudo apt-get install -y xdotool')." >&2
  exit 1
fi

if command -v import >/dev/null 2>&1; then
  SCREENSHOT_TOOL="import"
elif command -v scrot >/dev/null 2>&1; then
  SCREENSHOT_TOOL="scrot"
else
  echo "No window-capable screenshot tool found. Install imagemagick (import) or scrot." >&2
  exit 1
fi

WINDOW_TIMEOUT="15"

declare -a examples=()

if [[ "${#EXAMPLE_FILTERS[@]}" -gt 0 ]]; then
  # Explicit names override --category. An unknown name fails loudly instead
  # of silently producing a partial or empty batch.
  for example in "${EXAMPLE_FILTERS[@]}"; do
    if [[ ! -f "${ROOT_DIR}/examples/${example}.rs" ]]; then
      echo "Unknown example: ${example} (no examples/${example}.rs)" >&2
      exit 1
    fi
    examples+=("${example}")
  done
else
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "widgets" ]]; then
    while IFS= read -r f; do examples+=("$f"); done < <(find "${ROOT_DIR}/examples" -maxdepth 1 -type f -name 'gui_widget_*.rs' -printf '%f\n' | sed 's/\.rs$//' | sort)
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in gui_todo_board gui_file_manager gui_notepad gui_calculator gui_wysiwyg_editor gui_controls_lab gui_preferences gui_wizard gui_paint gui_photo_gallery gui_showcase; do
      if [[ -f "${ROOT_DIR}/examples/${app}.rs" ]]; then
        examples+=("${app}")
      fi
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "demos" ]]; then
    for demo in gui_multi_widget gui_spin_control gui_declarative_demo gui_event_dispatch gui_menu_example gui_vulkan_paint gui_background_tasks gui_taborder gui_keyboard gui_access gui_artprov; do
      if [[ -f "${ROOT_DIR}/examples/${demo}.rs" ]]; then
        examples+=("${demo}")
      fi
    done
  fi
fi

if [[ "${#examples[@]}" -eq 0 ]]; then
  echo "No matching examples found to capture." >&2
  exit 1
fi

echo "Capturing screenshots for ${#examples[@]} examples into ${OUTPUT_DIR} using ${SCREENSHOT_TOOL}."

# Return the decimal window id of the largest visible window owned by the
# given PID, or an empty string. Mirrors FindWindowForProcess in
# scripts/capture_windows_screenshots.ps1 (never the foreground window).
largest_window_for_pid() {
  local pid="$1"
  local best="" best_area=0 wid geometry width height area

  if [[ "${WINDOW_TOOL}" == "xdotool" ]]; then
    while IFS= read -r wid; do
      [[ -n "${wid}" ]] || continue
      if ! geometry="$(xdotool getwindowgeometry --shell "${wid}" 2>/dev/null)"; then
        continue
      fi
      width="$(printf '%s\n' "${geometry}" | sed -n 's/^WIDTH=//p')"
      height="$(printf '%s\n' "${geometry}" | sed -n 's/^HEIGHT=//p')"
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
    done < <(xdotool search --onlyvisible --pid "${pid}" 2>/dev/null || true)
  else
    # wmctrl -lG columns: id desktop pid x y width height client title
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
        best=$((wid))
      fi
    done < <(wmctrl -lG 2>/dev/null || true)
  fi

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

# Capture exactly the located window (never the root window).
capture_window() {
  local wid="$1"
  local output_file="$2"
  local hex_wid
  hex_wid="$(printf '0x%x' "${wid}")"
  case "${SCREENSHOT_TOOL}" in
    import)
      import -window "${hex_wid}" "${output_file}"
      ;;
    scrot)
      local geometry x y width height
      if [[ "${WINDOW_TOOL}" == "xdotool" ]]; then
        geometry="$(xdotool getwindowgeometry --shell "${wid}")"
      else
        geometry="$(wmctrl -lG 2>/dev/null | awk -v id="${hex_wid}" '$1 == id { print "X=" $4 "\nY=" $5 "\nWIDTH=" $6 "\nHEIGHT=" $7 }')"
      fi
      x="$(printf '%s\n' "${geometry}" | sed -n 's/^X=//p')"
      y="$(printf '%s\n' "${geometry}" | sed -n 's/^Y=//p')"
      width="$(printf '%s\n' "${geometry}" | sed -n 's/^WIDTH=//p')"
      height="$(printf '%s\n' "${geometry}" | sed -n 's/^HEIGHT=//p')"
      if [[ ! "${x}" =~ ^-?[0-9]+$ || ! "${y}" =~ ^-?[0-9]+$ || ! "${width}" =~ ^[0-9]+$ || ! "${height}" =~ ^[0-9]+$ ]]; then
        return 1
      fi
      if [[ "${WINDOW_TOOL}" == "xdotool" ]]; then
        xdotool windowraise "${wid}" >/dev/null 2>&1 || true
      fi
      # Capture only the located window's screen area.
      scrot -a "${x},${y},${width},${height}" "${output_file}"
      ;;
    *)
      return 1
      ;;
  esac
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

failures=0

# GALLERY-038/B-513: example categories come from
# scripts/update_screenshot_gallery.py (the gallery's source of truth) so a new
# application example lands in `apps/` without a second, drifting list here.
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

# GALLERY-021/B-450: `gui_photo_gallery` scans a folder pinned through
# `NGRS_GALLERY_FOLDER`; fill it with the project's own committed captures
# (scripts/seed_gallery_fixture.py) so the Linux cell shows real native-gui-rs
# UI instead of synthetic swatches. XDG homes are pinned under target/ so
# persisted ratings and settings stay out of the real profile.
GALLERY_FIXTURE_DIR="${ROOT_DIR}/target/capture-samples/b243-samples"
GALLERY_APPDATA_DIR="${ROOT_DIR}/target/capture-appdata"
prepare_gallery_fixture() {
  rm -rf "${GALLERY_FIXTURE_DIR}"
  mkdir -p "${GALLERY_FIXTURE_DIR}" "${GALLERY_APPDATA_DIR}/data" "${GALLERY_APPDATA_DIR}/config"
  python3 "${ROOT_DIR}/scripts/seed_gallery_fixture.py" \
    --screenshots "${ROOT_DIR}/docs/screenshots" \
    --dest "${GALLERY_FIXTURE_DIR}"
}

for example in "${examples[@]}"; do
  if [[ "${EXAMPLE_CATEGORY[${example}]:-widget}" == "application" ]]; then
    dest_file="${OUTPUT_DIR}/apps/${example}.png"
  else
    dest_file="${OUTPUT_DIR}/widgets/${example}.png"
  fi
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

  # Launch the binary directly so its PID owns the window we capture. The
  # subshell keeps the working directory at the repo root and 'exec' keeps the
  # PID identical to the example process.
  outcome "[run] ${exe}"
  (
    cd "${ROOT_DIR}"
    export NGRS_AUTO_OPEN_FILE_CHOOSER="${auto_open_file_chooser}"
    # GTK4 carries its own input-method handling; a host GTK_IM_MODULE (fcitx
    # and friends) only produces 'No IM module matching' noise in every
    # capture log (B-494).
    unset GTK_IM_MODULE
    exec env "${gallery_env[@]}" "${exe}"
  ) >>"${log_file}" 2>&1 &
  app_pid=$!

  if ! wid="$(wait_for_window "${app_pid}")"; then
    outcome "[fail] ${example}: no visible example window within ${WINDOW_TIMEOUT}s (see ${log_file})"
    failures=$((failures + 1))
    graceful_stop "${app_pid}"
    wait "${app_pid}" >/dev/null 2>&1 || true
    continue
  fi

  sleep "${STARTUP_DELAY}"

  if capture_window "${wid}" "${dest_file}"; then
    outcome "[ok] ${dest_file} (window ${wid})"
  else
    outcome "[fail] ${example}: capture of window ${wid} failed"
    failures=$((failures + 1))
  fi

  graceful_stop "${app_pid}"
  wait "${app_pid}" >/dev/null 2>&1 || true
done

# Update cross-platform matrix gallery and manifest
if command -v python3 >/dev/null 2>&1; then
  echo "Updating cross-platform screenshot gallery..."
  python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
elif command -v python >/dev/null 2>&1; then
  echo "Updating cross-platform screenshot gallery..."
  python "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
fi

outcome "Linux capture finished with ${failures} failures."
exit "${failures}"
