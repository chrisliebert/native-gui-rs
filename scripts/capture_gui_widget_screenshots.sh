#!/usr/bin/env bash
# Automated Linux (GTK4) screenshot capture for every gui_widget_* example.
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

unset WAYLAND_DISPLAY
export GDK_BACKEND=x11
export GSK_RENDERER=cairo

ORIGINAL_ARGS=("$@")

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Examples live in the native-gui-examples workspace member; keep the legacy
# top-level examples/ path as a fallback for older checkouts.
if [[ -d "${ROOT_DIR}/apps/native-gui-examples/examples" ]]; then
  EXAMPLES_DIR="${ROOT_DIR}/apps/native-gui-examples/examples"
else
  EXAMPLES_DIR="${ROOT_DIR}/examples"
fi
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/linux/widgets"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.0"
FEATURE=""
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

usage() {
  cat <<'EOF'
Usage: scripts/capture_gui_widget_screenshots.sh [options]

Runs each gui_widget_* native example, captures a screenshot, and closes the app.

Options:
  --output-dir <path>     Output directory (default: docs/screenshots/linux/widgets)
  --delay <seconds>       Settle delay after the example window appears (default: 2.0)
  --feature <feature>     Explicit backend feature (only gtk-backend is supported here)
  --xvfb-args <args>      Args passed to xvfb-run when re-executing headless
  -h, --help              Show this help

Requires xvfb-run, xdotool or wmctrl, and imagemagick (import) or scrot. The
script refuses to capture on a live desktop and never saves root-window shots.
Use scripts/capture_windows_screenshots.ps1 or scripts/capture_macos_screenshots.sh
for the Windows and macOS lanes.

Examples:
  scripts/capture_gui_widget_screenshots.sh
  scripts/capture_gui_widget_screenshots.sh --output-dir docs/screenshots/linux/widgets --delay 3
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --output-dir)
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --delay)
      STARTUP_DELAY="$2"
      shift 2
      ;;
    --feature)
      FEATURE="$2"
      shift 2
      ;;
    --xvfb-args)
      XVFB_ARGS="$2"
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

if [[ -z "${FEATURE}" ]]; then
  if [[ "${OSTYPE:-}" == linux* ]]; then
    FEATURE="gtk-backend"
  elif [[ "${OSTYPE:-}" == msys* || "${OSTYPE:-}" == cygwin* || "${OSTYPE:-}" == win32* || "${OS:-}" == "Windows_NT" ]]; then
    FEATURE="windows-backend"
  elif [[ "${OSTYPE:-}" == darwin* ]]; then
    FEATURE="macos-backend"
  else
    echo "Unsupported OS for native GUI screenshot capture." >&2
    exit 1
  fi
fi

if [[ "${FEATURE}" != "gtk-backend" ]]; then
  echo "This script captures Linux/GTK4 windows only (Xvfb required, per-window capture)." >&2
  echo "Use scripts/capture_windows_screenshots.ps1 for Win32 or scripts/capture_macos_screenshots.sh for macOS." >&2
  exit 1
fi

# Xvfb is required: a live desktop can leak the editor/terminal into a capture.
# Re-exec inside xvfb-run when available; refuse to continue when it is not.
if [[ -z "${NATIVE_GUI_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NATIVE_GUI_SCREENSHOT_UNDER_XVFB=1
    if [[ "${#ORIGINAL_ARGS[@]}" -gt 0 ]]; then
      exec xvfb-run "${XVFB_ARGS[@]}" bash "$0" "${ORIGINAL_ARGS[@]}"
    fi
    exec xvfb-run "${XVFB_ARGS[@]}" bash "$0"
  fi
  echo "Refusing to capture: xvfb-run was not found and this script is not running under Xvfb." >&2
  echo "Install xvfb (e.g. 'sudo apt-get install -y xvfb') so captures cannot pick up the live desktop." >&2
  exit 1
fi

if [[ -z "${DISPLAY:-}" ]]; then
  echo "Running under Xvfb but DISPLAY is not set. Refusing to capture." >&2
  exit 1
fi

mkdir -p "${OUTPUT_DIR}"
mkdir -p "${LOG_DIR}"

export GTK_THEME="${GTK_THEME:-Adwaita}"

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

mapfile -t examples < <(
  find "${EXAMPLES_DIR}" -maxdepth 1 -type f -name 'gui_widget_*.rs' \
    ! -name 'gui_widget_color_dialog.rs' \
    ! -name 'gui_widget_font_dialog.rs' \
    ! -name 'gui_widget_metal_canvas.rs' \
    -printf '%f\n' | sed 's/\.rs$//' | sort
)

if [[ "${#examples[@]}" -eq 0 ]]; then
  echo "No gui_widget_* examples found in examples/." >&2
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
    # wmctrl -lpG columns: id desktop pid x y width height client title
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
    done < <(wmctrl -lpG 2>/dev/null || true)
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
        geometry="$(wmctrl -lpG 2>/dev/null | awk -v id="${hex_wid}" '$1 == id { print "X=" $4 "\nY=" $5 "\nWIDTH=" $6 "\nHEIGHT=" $7 }')"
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
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.1
  done

  kill -TERM "${pid}" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 0
    fi
    sleep 0.1
  done

  kill -KILL "${pid}" >/dev/null 2>&1 || true
}

failures=0
declare -A skipped=()

for example in "${examples[@]}"; do
  output_file="${OUTPUT_DIR}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"
  # Trigger-only capture on every lane.
  auto_open_file_chooser="0"

  # The WebView example needs the opt-in `webview` feature and, on Linux, the
  # WebKitGTK 6.0 development package. Hosted CI images don't ship it, so the
  # example is skipped there rather than counted as a failure.
  features="${FEATURE}"
  if [[ "${example}" == "gui_widget_webview" ]]; then
    if ! pkg-config --exists webkitgtk-6.0 2>/dev/null; then
      echo "[skip] ${example}: webkitgtk-6.0 development package not installed"
      skipped["${example}"]=1
      continue
    fi
    features="${FEATURE},webview"
  fi

  echo "[build] cargo build --features ${features} --example ${example}"
  if ! (cd "${ROOT_DIR}" && cargo build --features "${features}" --example "${example}") >>"${log_file}" 2>&1; then
    echo "[fail] ${example}: build failed (see ${log_file})"
    failures=$((failures + 1))
    continue
  fi

  exe="${ROOT_DIR}/target/debug/examples/${example}"
  if [[ ! -x "${exe}" ]]; then
    echo "[fail] ${example}: binary not found at ${exe}"
    failures=$((failures + 1))
    continue
  fi

  # Launch the binary directly so its PID owns the window we capture. The
  # subshell keeps the working directory at the repo root and 'exec' keeps the
  # PID identical to the example process.
  echo "[run] ${exe}"
  (
    cd "${ROOT_DIR}"
    exec env NATIVE_GUI_AUTO_OPEN_FILE_CHOOSER="${auto_open_file_chooser}" "${exe}"
  ) >"${log_file}" 2>&1 &
  app_pid=$!

  if ! wid="$(wait_for_window "${app_pid}")"; then
    echo "[fail] ${example}: no visible example window within ${WINDOW_TIMEOUT}s (see ${log_file})"
    failures=$((failures + 1))
    graceful_stop "${app_pid}"
    wait "${app_pid}" >/dev/null 2>&1 || true
    continue
  fi

  sleep "${STARTUP_DELAY}"

  if capture_window "${wid}" "${output_file}"; then
    echo "[ok] ${output_file} (window ${wid})"
  else
    echo "[fail] ${example}: capture of window ${wid} failed"
    failures=$((failures + 1))
  fi

  graceful_stop "${app_pid}"
  wait "${app_pid}" >/dev/null 2>&1 || true
done

# Writes manifest.json (one entry per example) and counts missing PNGs in
# manifest_failures. Kept as a function so CI tooling can exercise it standalone.
write_manifest() {
  local manifest="${OUTPUT_DIR}/manifest.json"
  manifest_failures=0
  local entries=()
  local example png status
  for example in "${examples[@]}"; do
    png="${OUTPUT_DIR}/${example}.png"
    if [[ -s "${png}" ]]; then
      status="captured"
    elif [[ -n "${skipped[${example}]:-}" ]]; then
      status="skipped"
    else
      status="missing"
      manifest_failures=$((manifest_failures + 1))
    fi
    entries+=("$(printf '    {\n      "feature": "%s",\n      "screenshot": "screenshots/linux/widgets/%s.png",\n      "status": "%s"\n    }' \
      "${example}" "${example}" "${status}")")
  done
  {
    echo '{'
    echo '  "features": ['
    local i=0
    local total=${#entries[@]}
    local entry
    for entry in "${entries[@]}"; do
      printf '%s' "${entry}"
      if [[ $((i + 1)) -lt "${total}" ]]; then
        echo ','
      else
        echo
      fi
      i=$((i + 1))
    done
    echo '  ]'
    echo '}'
  } > "${manifest}"
  echo "Wrote screenshot manifest: ${manifest}"
}

write_manifest

if [[ "${failures}" -gt 0 ]]; then
  echo "Completed with ${failures} failures." >&2
  exit 1
fi

if [[ "${manifest_failures}" -gt 0 ]]; then
  echo "Completed: ${manifest_failures} feature(s) missing captured screenshots." >&2
  exit 1
fi

echo "All gui_widget screenshots captured successfully."
