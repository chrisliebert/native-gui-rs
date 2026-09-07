#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/widgets"
STARTUP_DELAY="2.0"
FEATURE=""
XVFB_ARGS="-a -s -screen 0 1440x900x24"

usage() {
  cat <<'EOF'
Usage: scripts/capture_gui_widget_screenshots.sh [options]

Runs each gui_widget_* native example, captures a screenshot, and closes the app.

Options:
  --output-dir <path>     Output directory (default: docs/screenshots/widgets)
  --delay <seconds>       Startup delay before screenshot (default: 2.0)
  --feature <feature>     Explicit backend feature (gtk-backend|windows-backend)
  --xvfb-args <args>      Args passed to xvfb-run when auto-enabling headless mode
  -h, --help              Show this help

Examples:
  scripts/capture_gui_widget_screenshots.sh
  scripts/capture_gui_widget_screenshots.sh --output-dir docs/screenshots/widgets --delay 3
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

if [[ "${FEATURE}" == "gtk-backend" && -z "${DISPLAY:-}" && -z "${NGRS_SCREENSHOT_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NGRS_SCREENSHOT_UNDER_XVFB=1
    exec xvfb-run ${XVFB_ARGS} "$0" --output-dir "${OUTPUT_DIR}" --delay "${STARTUP_DELAY}" --feature "${FEATURE}"
  fi
  echo "No DISPLAY set and xvfb-run not found. Install xvfb or run with a display." >&2
  exit 1
fi

mkdir -p "${OUTPUT_DIR}"

if [[ "${FEATURE}" == "gtk-backend" ]]; then
  export GTK_THEME="${GTK_THEME:-Adwaita}"
fi

if command -v import >/dev/null 2>&1; then
  SCREENSHOT_TOOL="import"
elif command -v scrot >/dev/null 2>&1; then
  SCREENSHOT_TOOL="scrot"
elif command -v gnome-screenshot >/dev/null 2>&1; then
  SCREENSHOT_TOOL="gnome-screenshot"
else
  echo "No screenshot tool found. Install one of: imagemagick (import), scrot, gnome-screenshot." >&2
  exit 1
fi

mapfile -t examples < <(find "${ROOT_DIR}/examples" -maxdepth 1 -type f -name 'gui_widget_*.rs' -printf '%f\n' | sed 's/\.rs$//' | sort)

if [[ "${#examples[@]}" -eq 0 ]]; then
  echo "No gui_widget_* examples found in examples/." >&2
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

write_manifest() {
  local manifest_file="${OUTPUT_DIR}/manifest.json"
  local entries=()
  local entry=""
  local status=""

  for example in "${examples[@]}"; do
    if [[ -f "${OUTPUT_DIR}/${example}.png" ]]; then
      status="captured"
    else
      status="missing"
    fi
    entry="    { \"feature\": \"${example}\", \"screenshot\": \"screenshots/widgets/${example}.png\", \"status\": \"${status}\" }"
    entries+=("${entry}")
  done

  {
    echo "{"
    echo "  \"features\": ["
    if [[ "${#entries[@]}" -gt 0 ]]; then
      local last=$(( ${#entries[@]} - 1 ))
      for i in "${!entries[@]}"; do
        if [[ "$i" -eq "$last" ]]; then
          printf '%s\n' "${entries[$i]}"
        else
          printf '%s,\n' "${entries[$i]}"
        fi
      done
    fi
    echo "  ]"
    echo "}"
  } > "${manifest_file}"
  echo "[manifest] wrote ${manifest_file} (${#entries[@]} features)"
}

failures=0

for example in "${examples[@]}"; do
  output_file="${OUTPUT_DIR}/${example}.png"
  log_file="${OUTPUT_DIR}/${example}.log"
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

  if capture_screenshot "${output_file}"; then
    echo "[ok] ${output_file}"
  else
    echo "[fail] ${example}: screenshot capture failed"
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
    else
      status="missing"
      manifest_failures=$((manifest_failures + 1))
    fi
    entries+=("$(printf '    {\n      "feature": "%s",\n      "screenshot": "screenshots/widgets/%s.png",\n      "status": "%s"\n    }' \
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
