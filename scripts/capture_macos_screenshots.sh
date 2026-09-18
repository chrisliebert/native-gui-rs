#!/usr/bin/env bash
# Automated macOS (Cocoa) GUI Screenshot Capture Script for native-gui-rs.
# Captures native Cocoa window screenshots on macOS hosts.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/macos"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.5"
FEATURE="cocoa-backend"
CATEGORY="all"
SINGLE_EXAMPLE=""

usage() {
  cat <<'EOF'
Usage: scripts/capture_macos_screenshots.sh [options]

Captures native Cocoa window screenshots on macOS hosts.

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name>                     Capture a specific single example (e.g. gui_widget_button)
  --output-dir <path>                  Output directory (default: docs/screenshots/macos)
  --delay <seconds>                    Startup delay before screenshot (default: 2.5)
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

if [[ "${OSTYPE:-}" != darwin* ]]; then
  echo "Warning: capture_macos_screenshots.sh requires a macOS host (OSTYPE=darwin)." >&2
  echo "Current OS is '${OSTYPE:-unknown}'. Exiting." >&2
  exit 1
fi

mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"
mkdir -p "${LOG_DIR}"

declare -a examples=()

if [[ -n "${SINGLE_EXAMPLE}" ]]; then
  examples+=("${SINGLE_EXAMPLE}")
else
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "widgets" ]]; then
    for path in "${ROOT_DIR}/examples"/gui_widget_*.rs; do
      [[ -e "$path" ]] || continue
      base="$(basename "$path" .rs)"
      examples+=("$base")
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in gui_todo_board gui_file_manager gui_notepad gui_calculator gui_wysiwyg_editor gui_controls_lab gui_preferences gui_wizard gui_paint gui_photo_gallery; do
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

failures=0

for example in "${examples[@]+"${examples[@]}"}"; do
  subfolder="widgets"
  if [[ "${example}" =~ ^(gui_todo_board|gui_file_manager|gui_notepad|gui_calculator|gui_wysiwyg_editor|gui_controls_lab|gui_preferences|gui_wizard|gui_paint|gui_photo_gallery)$ ]]; then
    subfolder="apps"
  fi
  dest_file="${OUTPUT_DIR}/${subfolder}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"

  echo "[run] cargo run --features ${FEATURE} --example ${example}"
  (
    cd "${ROOT_DIR}"
    cargo run --features "${FEATURE}" --example "${example}"
  ) >"${log_file}" 2>&1 &
  app_pid=$!

  sleep "${STARTUP_DELAY}"

  if ! kill -0 "${app_pid}" >/dev/null 2>&1; then
    echo "[fail] ${example}: process exited before capture (see ${log_file})"
    failures=$((failures + 1))
    continue
  fi

  # Capture frontmost window using native screencapture
  if screencapture -l"$(osascript -e 'tell application "System Events" to get id of first window of (first process whose unix id is '"${app_pid}"')' 2>/dev/null || echo "")" -o "${dest_file}" 2>/dev/null || screencapture -m "${dest_file}"; then
    echo "[ok] ${dest_file}"
  else
    echo "[fail] ${example}: screencapture failed"
    failures=$((failures + 1))
  fi

  kill -TERM "${app_pid}" 2>/dev/null || true
  wait "${app_pid}" 2>/dev/null || true
done

# Update cross-platform matrix gallery and manifest
if command -v python3 >/dev/null 2>&1; then
  echo "Updating cross-platform screenshot gallery..."
  python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
fi

echo "macOS capture completed with ${failures} failures."
exit "${failures}"
