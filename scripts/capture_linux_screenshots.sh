#!/usr/bin/env bash
# Automated Linux (GTK4) GUI Screenshot Capture Script for native-gui-rs.
# Captures native GTK4 screenshots for widgets, applications, and demos.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/linux"
LEGACY_WIDGET_DIR="${ROOT_DIR}/docs/screenshots/widgets"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.0"
FEATURE="gtk-backend"
CATEGORY="all"
SINGLE_EXAMPLE=""
XVFB_ARGS="-a -s -screen 0 1440x900x24"

usage() {
  cat <<'EOF'
Usage: scripts/capture_linux_screenshots.sh [options]

Captures GTK4 native screenshots for native-gui-rs examples.

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name>                     Capture a specific single example (e.g. gui_todo_board)
  --output-dir <path>                  Output directory (default: docs/screenshots/linux)
  --delay <seconds>                    Startup delay before screenshot (default: 2.0)
  --xvfb-args <args>                   Args passed to xvfb-run when in headless mode
  -h, --help                           Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --category)
      CATEGORY="$2"
      shift 2
      ;;
    --example)
      SINGLE_EXAMPLE="$2"
      shift 2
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

if [[ -z "${DISPLAY:-}" && -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NGRS_SCREENSHOT_UNDER_XVFB=1
    exec xvfb-run ${XVFB_ARGS} "$0" --category "${CATEGORY}" --example "${SINGLE_EXAMPLE}" --output-dir "${OUTPUT_DIR}" --delay "${STARTUP_DELAY}"
  fi
  echo "No DISPLAY set and xvfb-run not found. Install xvfb or run with a display." >&2
  exit 1
fi

mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"
mkdir -p "${LEGACY_WIDGET_DIR}"
mkdir -p "${LOG_DIR}"

export GTK_THEME="${GTK_THEME:-Adwaita}"

if command -v import >/dev/null 2>&1; then
  SCREENSHOT_TOOL="import"
elif command -v scrot >/dev/null 2>&1; then
  SCREENSHOT_TOOL="scrot"
elif command -v gnome-screenshot >/dev/null 2>&1; then
  SCREENSHOT_TOOL="gnome-screenshot"
else
  echo "No screenshot tool found. Install imagemagick (import), scrot, or gnome-screenshot." >&2
  exit 1
fi

declare -a examples=()

if [[ -n "${SINGLE_EXAMPLE}" ]]; then
  examples+=("${SINGLE_EXAMPLE}")
else
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "widgets" ]]; then
    while IFS= read -r f; do examples+=("$f"); done < <(find "${ROOT_DIR}/examples" -maxdepth 1 -type f -name 'gui_widget_*.rs' -printf '%f\n' | sed 's/\.rs$//' | sort)
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in gui_todo_board gui_file_manager gui_notepad gui_calculator gui_wysiwyg_editor gui_controls_lab gui_preferences; do
      if [[ -f "${ROOT_DIR}/examples/${app}.rs" ]]; then
        examples+=("${app}")
      fi
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "demos" ]]; then
    for demo in gui_multi_widget gui_spin_control gui_declarative_demo gui_event_dispatch gui_menu_example gui_vulkan_paint gui_background_tasks; do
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

capture_screenshot() {
  local output_file="$1"
  case "${SCREENSHOT_TOOL}" in
    import)
      import -window root "${output_file}"
      ;;
    scrot)
      scrot "${output_file}"
      ;;
    gnome-screenshot)
      gnome-screenshot -f "${output_file}"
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

for example in "${examples[@]}"; do
  is_app=0
  if [[ "${example}" =~ ^(gui_todo_board|gui_file_manager|gui_notepad|gui_calculator|gui_wysiwyg_editor|gui_controls_lab|gui_preferences)$ ]]; then
    is_app=1
    dest_file="${OUTPUT_DIR}/apps/${example}.png"
  else
    dest_file="${OUTPUT_DIR}/widgets/${example}.png"
  fi
  legacy_file="${LEGACY_WIDGET_DIR}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"

  auto_open_file_chooser="0"
  if [[ "${example}" == "gui_widget_file_chooser_dialog" ]]; then
    auto_open_file_chooser="1"
  fi

  echo "[run] cargo run --features ${FEATURE} --example ${example}"
  (
    cd "${ROOT_DIR}"
    NGRS_AUTO_OPEN_FILE_CHOOSER="${auto_open_file_chooser}" \
      cargo run --features "${FEATURE}" --example "${example}"
  ) >"${log_file}" 2>&1 &
  app_pid=$!

  sleep "${STARTUP_DELAY}"

  if ! kill -0 "${app_pid}" >/dev/null 2>&1; then
    echo "[fail] ${example}: process exited before screenshot (see ${log_file})"
    failures=$((failures + 1))
    continue
  fi

  if capture_screenshot "${dest_file}"; then
    if [[ "${is_app}" -eq 0 ]]; then
      cp "${dest_file}" "${legacy_file}" 2>/dev/null || true
    fi
    echo "[ok] ${dest_file}"
  else
    echo "[fail] ${example}: screenshot capture failed"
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

echo "Linux capture finished with ${failures} failures."
exit "${failures}"
