#!/usr/bin/env bash
# Automated macOS (Cocoa) GUI Screenshot Capture Script for nrg.
# Captures native Cocoa window screenshots on macOS hosts.
#
# Every capture is window-scoped and size-validated: the saved PNG must match
# the example window's own rectangle (1x or 2x), so a whole-display grab or a
# wrong window can never land in docs/screenshots/macos/ again (B-445).
#
# Every launch is also bounded by the example's own autoclose hook (B-442):
# the runner exports NGRS_<APP>_AUTOCLOSE_MS plus the shared
# NGRS_EXAMPLE_AUTOCLOSE_MS fallback, so an example that runs its event loop
# unattended ends by itself once the budget elapses instead of depending on
# the script's kill. The budget must stay above the capture window (window
# discovery + --delay + the extra gallery delay); --autoclose-ms tunes it.
# Examples still on the library `app::run` bootstrap have no example-level
# hook yet, ignore the variable, and are stopped by the script's TERM.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Examples live in the nrg-examples workspace member; keep the legacy
# top-level examples/ path as a fallback for older checkouts.
if [[ -d "${ROOT_DIR}/apps/nrg-examples/examples" ]]; then
  EXAMPLES_DIR="${ROOT_DIR}/apps/nrg-examples/examples"
else
  EXAMPLES_DIR="${ROOT_DIR}/examples"
fi
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/macos"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.5"
FEATURE="cocoa-backend"
CATEGORY="all"
# B-442: per-example autoclose budget (ms) exported to each launch. Kept well
# above the capture window (20s discovery + 2.5s delay + 3s gallery delay).
AUTOCLOSE_MS="${NGRS_MACOS_AUTOCLOSE_MS:-45000}"
# How long the runner waits for an example to end its own run before
# stopping it, so the log shows which examples honored the hook.
SELF_EXIT_WAIT_SECONDS="3"
declare -a EXAMPLE_FILTERS=()

usage() {
  cat <<'EOF'
Usage: scripts/capture_macos_screenshots.sh [options]

Captures native Cocoa window screenshots on macOS hosts.

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name> [name ...]          Capture specific examples (repeatable; names
                                       may follow one flag and override --category)
  --output-dir <path>                  Output directory (default: docs/screenshots/macos)
  --delay <seconds>                    Startup delay before screenshot (default: 2.5)
  --autoclose-ms <ms>                  Per-example autoclose budget exported as
                                       NGRS_<APP>_AUTOCLOSE_MS (default: 45000;
                                       env NGRS_MACOS_AUTOCLOSE_MS)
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
    --autoclose-ms)
      AUTOCLOSE_MS="$2"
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

if [[ "${#EXAMPLE_FILTERS[@]}" -gt 0 ]]; then
  # Explicit names override --category. An unknown name fails loudly instead
  # of silently producing a partial or empty batch.
  for example in "${EXAMPLE_FILTERS[@]}"; do
    if [[ ! -f "${EXAMPLES_DIR}/${example}.rs" ]]; then
      echo "Unknown example: ${example} (no ${EXAMPLES_DIR}/${example}.rs)" >&2
      exit 1
    fi
    examples+=("${example}")
  done
else
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "widgets" ]]; then
    for path in "${EXAMPLES_DIR}"/gui_widget_*.rs; do
      [[ -e "$path" ]] || continue
      base="$(basename "$path" .rs)"
      examples+=("$base")
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in gui_todo_board gui_file_manager gui_notepad gui_calculator gui_wysiwyg_editor gui_controls_lab gui_preferences gui_wizard gui_paint gui_photo_gallery gui_example_browser; do
      if [[ -f "${EXAMPLES_DIR}/${app}.rs" ]]; then
        examples+=("${app}")
      fi
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "demos" ]]; then
    for demo in gui_multi_widget gui_spin_control gui_declarative_demo gui_event_dispatch gui_menu_example gui_background_tasks gui_taborder gui_keyboard gui_access gui_artprov gui_calendar_planner gui_download_manager gui_folder_watcher gui_process_monitor gui_socket_chat gui_spreadsheet; do
      if [[ -f "${EXAMPLES_DIR}/${demo}.rs" ]]; then
        examples+=("${demo}")
      fi
    done
  fi
fi

# Window discovery: the example's own window is located by PID and screencapture
# is asked for exactly that window. Discovery goes through the CoreGraphics
# window list (JXA), because System Events "id of window" returns an AX id that
# `screencapture -l` cannot use -- feeding it one made screencapture silently
# emit a whole-display grab (B-445). System Events bounds remain as a fallback,
# and every capture is validated against the window's bounds before it is kept:
# a missing window or a mismatched PNG fails loudly; the script never saves the
# desktop.
WINDOW_TIMEOUT="20"

# Print "cg <id> <x> <y> <w> <h>" (CoreGraphics window id and bounds in points)
# for the largest normal window owned by the PID, or nothing on failure.
window_info_jxa() {
  local pid="$1"
  osascript -l JavaScript -e '
ObjC.import("CoreGraphics");
function run(argv) {
  var pid = parseInt(argv[0], 10);
  var list = ObjC.deepUnwrap($.CGWindowListCopyWindowInfo($.kCGWindowListOptionOnScreenOnly, $.kCGNullWindowID)) || [];
  var best = null;
  for (var i = 0; i < list.length; i++) {
    var w = list[i];
    if (w.kCGWindowOwnerPID !== pid || w.kCGWindowLayer !== 0) continue;
    var b = w.kCGWindowBounds;
    if (!b || b.Width < 50 || b.Height < 50) continue;
    var area = b.Width * b.Height;
    if (!best || area > best.area) best = { id: w.kCGWindowNumber, x: b.X, y: b.Y, w: b.Width, h: b.Height, area: area };
  }
  return best ? best.id + " " + best.x + " " + best.y + " " + best.w + " " + best.h : "";
}' "${pid}" 2>/dev/null
}

# Fallback: "ax - <x> <y> <w> <h>" from System Events (needs Accessibility
# permission; the placeholder id means captures take the region path).
window_info_ax() {
  local pid="$1" out ax ay aw ah
  out="$(osascript -e "tell application \"System Events\" to tell (first process whose unix id is ${pid}) to get {position of front window, size of front window}" 2>/dev/null)" || return 1
  read -r ax ay aw ah <<<"${out//,/ }" || return 1
  [[ -n "${ah:-}" ]] || return 1
  printf 'ax - %s %s %s %s' "${ax}" "${ay}" "${aw}" "${ah}"
}

# Swift window discovery: query CoreGraphics CGWindowList directly, which
# handles CFArrayRef and NSDictionary toll-free bridging natively without
# requiring Accessibility permissions. Only on-screen windows qualify: AppKit
# can own off-screen layer-0 helper windows (a 500x500 one appears beside
# gui_spin_control's 440x252 window) that would otherwise win the largest-area
# pick and yield a blank capture (B-655).
window_info_swift() {
  local pid="$1"
  if ! command -v swift >/dev/null 2>&1; then
    return 1
  fi
  swift - "${pid}" 2>/dev/null <<'EOF'
import CoreGraphics
import Foundation

guard CommandLine.arguments.count > 1, let pid = Int(CommandLine.arguments[1]) else {
    exit(1)
}
let list = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? []
var best: (id: Int, x: Double, y: Double, w: Double, h: Double, area: Double)?
for w in list {
    if let ownerPid = w[kCGWindowOwnerPID as String] as? Int, ownerPid == pid,
       let layer = w[kCGWindowLayer as String] as? Int, layer == 0,
       let bounds = w[kCGWindowBounds as String] as? [String: Any],
       let width = bounds["Width"] as? Double, width >= 50,
       let height = bounds["Height"] as? Double, height >= 50,
       let x = bounds["X"] as? Double,
       let y = bounds["Y"] as? Double,
       let winId = w[kCGWindowNumber as String] as? Int {
        let area = width * height
        if best == nil || area > best!.area {
            best = (winId, x, y, width, height, area)
        }
    }
}
if let b = best {
    print("\(b.id) \(b.x) \(b.y) \(b.w) \(b.h)")
}
EOF
}

window_info_for_pid() {
  local info
  info="$(window_info_swift "$1")" || true
  if [[ -n "${info}" ]]; then
    printf 'cg %s' "${info}"
    return 0
  fi
  info="$(window_info_jxa "$1")" || true
  if [[ -n "${info}" ]]; then
    printf 'cg %s' "${info}"
    return 0
  fi
  info="$(window_info_ax "$1")" || true
  if [[ -n "${info}" ]]; then
    printf '%s' "${info}"
    return 0
  fi
  return 1
}

# Wait for the example's window and print its info line. Fails fast when the
# process dies (a crashed example cannot produce a window).
wait_for_window() {
  local pid="$1" info=""
  local deadline=$((SECONDS + WINDOW_TIMEOUT))
  # Phase 1: prefer CoreGraphics window discovery so captures get a true window ID (immune to overlapping windows)
  while ((SECONDS < deadline - 2)); do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 1
    fi
    info="$(window_info_swift "${pid}")" || true
    if [[ -z "${info}" ]]; then
      info="$(window_info_jxa "${pid}")" || true
    fi
    if [[ -n "${info}" ]]; then
      printf 'cg %s' "${info}"
      return 0
    fi
    sleep 0.25
  done
  # Phase 2: fallback to Accessibility bounds if CG window was not found
  info="$(window_info_ax "${pid}")" || true
  if [[ -n "${info}" ]]; then
    printf '%s' "${info}"
    return 0
  fi
  return 1
}

# Verify the saved PNG really is the window: pixel dimensions must equal the
# window bounds at 1x or 2x (Retina), within 3%. Catches screencapture emitting
# a whole-display grab, shadow padding, or a different window.
capture_matches_window() {
  local file="$1" win_w="$2" win_h="$3" dims pw="" ph=""
  dims="$(sips -g pixelWidth -g pixelHeight "${file}" 2>/dev/null | awk '/pixelWidth/ { w = $2 } /pixelHeight/ { h = $2 } END { print w, h }')" || true
  read -r pw ph <<<"${dims}" || true
  [[ -n "${pw:-}" && -n "${ph:-}" ]] || return 1
  awk -v pw="${pw}" -v ph="${ph}" -v w="${win_w}" -v h="${win_h}" '
    BEGIN {
      rw = pw / w; rh = ph / h;
      ok_w = (rw > 0.97 && rw < 1.03) || (rw > 1.94 && rw < 2.06);
      ok_h = (rh > 0.97 && rh < 1.03) || (rh > 1.94 && rh < 2.06);
      exit !(ok_w && ok_h);
    }'
}

# Capture the example's window into $2. Sets METHOD for logging. Preferred
# path is `screencapture -l<cgid>` (the window itself, immune to anything
# overlapping it); the fallback captures the window's screen region. Both are
# validated; a failed validation deletes the file and retries the other path.
capture_window() {
  local pid="$1" dest="$2" extra_delay="${3:-0}" info kind win_id bx by bw bh rx ry rw rh
  info="$(wait_for_window "${pid}")" || return 1
  read -r kind win_id bx by bw bh <<<"${info}" || return 1
  # Let the just-shown window finish rendering before capturing its pixels.
  sleep "${STARTUP_DELAY}"
  if [[ "${extra_delay}" != "0" ]]; then
    sleep "${extra_delay}"
  fi
  rx=$(printf '%.0f' "${bx}")
  ry=$(printf '%.0f' "${by}")
  rw=$(printf '%.0f' "${bw}")
  rh=$(printf '%.0f' "${bh}")
  if [[ "${kind}" == "cg" ]]; then
    if screencapture -x -o -l"${win_id}" "${dest}" 2>/dev/null && capture_matches_window "${dest}" "${bw}" "${bh}"; then
      METHOD="window ${win_id} (${rw}x${rh}pt)"
      return 0
    fi
    rm -f "${dest}"
  fi
  if screencapture -x -o -R"${rx},${ry},${rw},${rh}" "${dest}" 2>/dev/null && capture_matches_window "${dest}" "${bw}" "${bh}"; then
    METHOD="window region ${rx},${ry},${rw}x${rh} (window id unavailable)"
    return 0
  fi
  rm -f "${dest}"
  return 1
}

failures=0

GALLERY_FIXTURE_DIR="${ROOT_DIR}/target/capture-samples/b243-samples"
GALLERY_APPDATA_DIR="${ROOT_DIR}/target/capture-appdata"
prepare_gallery_fixture() {
  rm -rf "${GALLERY_FIXTURE_DIR}"
  mkdir -p "${GALLERY_FIXTURE_DIR}" "${GALLERY_APPDATA_DIR}/macos-home/Library/Application Support"
  python3 "${ROOT_DIR}/scripts/make_gallery_samples.py" "${GALLERY_FIXTURE_DIR}"
}

for example in "${examples[@]+"${examples[@]}"}"; do
  subfolder="widgets"
  if [[ "${example}" =~ ^(gui_todo_board|gui_file_manager|gui_notepad|gui_calculator|gui_wysiwyg_editor|gui_controls_lab|gui_preferences|gui_wizard|gui_paint|gui_photo_gallery|gui_example_browser)$ ]]; then
    subfolder="apps"
  fi
  dest_file="${OUTPUT_DIR}/${subfolder}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"

  gallery_env=()
  extra_capture_delay="0"
  if [[ "${example}" == "gui_photo_gallery" ]]; then
    prepare_gallery_fixture
    extra_capture_delay="3"
    gallery_env=(
      "NGRS_GALLERY_FOLDER=${GALLERY_FIXTURE_DIR}"
      "HOME=${GALLERY_APPDATA_DIR}/macos-home"
    )
  fi

  # B-442: bound the launch with the example's own autoclose hook. The
  # app-specific name mirrors `platform_backend::autoclose_var()` (crate name
  # minus the `gui_`/`mock_` prefix, uppercased); the shared fallback covers
  # any example that reads only the generic variable. `tr` keeps the script
  # working on macOS bash 3.2, which has no `${var^^}`.
  autoclose_slug="${example#gui_}"
  autoclose_slug="${autoclose_slug#mock_}"
  autoclose_slug="$(printf '%s' "${autoclose_slug}" | tr '[:lower:]' '[:upper:]')"
  autoclose_var="NGRS_${autoclose_slug}_AUTOCLOSE_MS"
  autoclose_env=(
    "${autoclose_var}=${AUTOCLOSE_MS}"
    "NGRS_EXAMPLE_AUTOCLOSE_MS=${AUTOCLOSE_MS}"
  )

  echo "[build] cargo build --features ${FEATURE} --example ${example}"
  if ! (cd "${ROOT_DIR}" && cargo build --features "${FEATURE}" --example "${example}") >>"${log_file}" 2>&1; then
    echo "[fail] ${example}: build failed (see ${log_file})"
    failures=$((failures + 1))
    continue
  fi

  exe="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}/debug/examples/${example}"
  if [[ ! -x "${exe}" ]]; then
    echo "[fail] ${example}: binary not found at ${exe}"
    failures=$((failures + 1))
    continue
  fi

  # Launch the binary directly so its PID owns the window we capture. The
  # subshell keeps the working directory at the repo root and 'exec' keeps the
  # PID identical to the example process.
  echo "[run] ${exe} (${autoclose_var}=${AUTOCLOSE_MS}, NGRS_EXAMPLE_AUTOCLOSE_MS=${AUTOCLOSE_MS})"
  (
    cd "${ROOT_DIR}"
    exec env "${gallery_env[@]+"${gallery_env[@]}"}" "${autoclose_env[@]}" "${exe}"
  ) >"${log_file}" 2>&1 &
  app_pid=$!

  # Capture exactly the located window (after it appears and settles), then
  # validate the saved pixels against the window's own size. There is
  # deliberately no whole-display fallback: a missing window or a mismatched
  # capture is a loud failure, never a saved desktop grab.
  METHOD=""
  if capture_window "${app_pid}" "${dest_file}" "${extra_capture_delay}"; then
    echo "[ok] ${dest_file} (${METHOD})"
  else
    echo "[fail] ${example}: no validated window capture within ${WINDOW_TIMEOUT}s (see ${log_file})"
    failures=$((failures + 1))
  fi

  # B-442: let the example end its own run (NGRS_<APP>_AUTOCLOSE_MS) before
  # the runner steps in, and say which of the two actually stopped it.
  self_exit=0
  exit_deadline=$((SECONDS + SELF_EXIT_WAIT_SECONDS))
  while kill -0 "${app_pid}" >/dev/null 2>&1; do
    if (( SECONDS >= exit_deadline )); then
      self_exit=1
      break
    fi
    sleep 0.1
  done
  if (( self_exit )); then
    echo "[exit] ${example}: stopped by the script after ${SELF_EXIT_WAIT_SECONDS}s (no example-level autoclose hook answered)"
  else
    echo "[exit] ${example}: exited on its own"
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
