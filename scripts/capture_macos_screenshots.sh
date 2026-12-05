#!/usr/bin/env bash
# Automated macOS (Cocoa) GUI Screenshot Capture Script for Native GUI.
# Captures native Cocoa window screenshots on macOS hosts.
#
# Every capture is window-scoped and size-validated: the saved PNG must match
# the example window's own rectangle (1x or 2x), so a whole-display grab or a
# wrong window can never land in docs/screenshots/macos/ again.
#
# Captures are also decoration-validated: the example is brought to the
# front and confirmed to own the key window before the grab, and a capture
# whose caption buttons came out neutral grey (the inactive-window look) is
# retried instead of being kept, so committed assets always show active decorations.
#
# Every launch is also bounded by the example's own autoclose hook:
# the runner exports NATIVE_GUI_<APP>_AUTOCLOSE_MS plus the shared
# NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS fallback, so an example that runs its event loop
# unattended ends by itself once the budget elapses instead of depending on
# the script's kill. The budget must stay above the capture window (window
# discovery + --delay + the extra gallery delay); --autoclose-ms tunes it.
# Examples still on the library `app::run` bootstrap have no example-level
# hook yet, ignore the variable, and are stopped by the script's TERM.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# Examples live in the native-gui-examples workspace member; keep the legacy
# top-level examples/ path as a fallback for older checkouts.
if [[ -d "${ROOT_DIR}/apps/native-gui-examples/examples" ]]; then
  EXAMPLES_DIR="${ROOT_DIR}/apps/native-gui-examples/examples"
else
  EXAMPLES_DIR="${ROOT_DIR}/examples"
fi
DEFAULT_OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/macos"
OUTPUT_DIR="${DEFAULT_OUTPUT_DIR}"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.5"
FEATURE="cocoa-backend"
CATEGORY="all"
LIST_ONLY="0"
# Capture one screenshot per documented action (showcase tour step)
# instead of one launch screenshot per example.
SHOWCASE="0"
SHOWCASE_STEPS=()
# Per-example autoclose budget (ms) exported to each launch. Kept well
# above the capture window (20s discovery + 2.5s delay + 3s gallery delay).
AUTOCLOSE_MS="${NATIVE_GUI_MACOS_AUTOCLOSE_MS:-45000}"
# How long the runner waits for an example to end its own run before
# stopping it, so the log shows which examples honored the hook.
SELF_EXIT_WAIT_SECONDS="3"
# How long to keep re-asserting key-window ownership before a capture,
# and how many attempts a capture gets when the window came out inactive.
KEY_WINDOW_TIMEOUT="5"
DECORATION_RETRIES="3"
# Where the lane stages its own copy of each freshly built example binary.
CAPTURE_BIN_DIR="${ROOT_DIR}/target/capture-macos/bin"
SKIP_BUILD="0"
ALLOW_INACTIVE="${NATIVE_GUI_ALLOW_INACTIVE:-0}"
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
  --skip-build                         Skip compiling examples before capture (requires pre-built binaries)
  --allow-inactive                     Keep captures even if window decorations are inactive (e.g. locked screen)
  --autoclose-ms <ms>                  Per-example autoclose budget exported as
                                       NATIVE_GUI_<APP>_AUTOCLOSE_MS (default: 45000;
                                       env NATIVE_GUI_MACOS_AUTOCLOSE_MS)
  --list                               Print the examples this run would capture
                                       (one per line) and exit
  --showcase                           Capture every action of each example's
                                       showcase tour (NATIVE_GUI_SHOWCASE_STEP) into
                                       <output-dir>/showcase/<example>/<step>.png;
                                       without --example, every example that
                                       defines a tour
  --step <id>                          Re-capture only this tour step (repeatable;
                                       implies --showcase)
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
    --skip-build)
      SKIP_BUILD="1"
      shift
      ;;
    --allow-inactive)
      ALLOW_INACTIVE="1"
      shift
      ;;
    --autoclose-ms)
      AUTOCLOSE_MS="$2"
      shift 2
      ;;
    --list)
      LIST_ONLY="1"
      shift
      ;;
    --showcase)
      SHOWCASE="1"
      shift
      ;;
    --step)
      if [[ $# -lt 2 ]]; then
        echo "--step requires a tour step id" >&2
        exit 1
      fi
      SHOWCASE="1"
      SHOWCASE_STEPS+=("$2")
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
mkdir -p "${OUTPUT_DIR}/demos"
if [[ "${SHOWCASE}" == "1" ]]; then mkdir -p "${OUTPUT_DIR}/showcase"; fi
mkdir -p "${LOG_DIR}"
mkdir -p "${CAPTURE_BIN_DIR}"

declare -a examples=()

# Category rosters mirror the `EXAMPLE_METADATA` categories in
# `scripts/update_screenshot_gallery.py`: "application" entries are stored under
# `apps/`, widgets and demos under `widgets/`. Keeping the rosters complete is
# what lets `--category all` cover every example.
APP_EXAMPLES=(
  gui_batch_renamer gui_calculator gui_controls_lab gui_csv_editor gui_example_browser
  gui_file_manager gui_http_inspector gui_job_runner gui_log_viewer gui_markdown_editor
  gui_text_editor gui_drawing_board gui_photo_gallery gui_preferences gui_sqlite_explorer
  gui_todo_board gui_wizard gui_wysiwyg_editor
)
DEMO_EXAMPLES=(
  gui_access gui_artprov gui_background_tasks gui_calendar_planner gui_declarative_demo
  gui_download_manager gui_event_dispatch gui_folder_watcher gui_form_validation
  gui_gpu_paint gui_keyboard gui_menu_example gui_multi_state_tabs gui_multi_widget
  gui_process_monitor gui_socket_chat gui_spin_control gui_spreadsheet gui_taborder gui_tray_icon
)
# Widget-category examples that the `gui_widget_*` glob does not reach.
EXTRA_WIDGET_EXAMPLES=(gui_dialog_confirm)
# `gui_widget_vulkan_canvas` needs the separate `vulkan-demo` feature and has no Cocoa surface, so
# `update_screenshot_gallery.py` records it as `unsupported` on macOS; the
# lane skips it rather than reporting a permanent failure.
MACOS_UNSUPPORTED_EXAMPLES=(gui_widget_vulkan_canvas)

# Cargo features for one example: the WebView example also needs the opt-in
# `webview` feature (and, on Linux, the WebKitGTK 6.0 development package).
example_features() {
  if [[ "$1" == "gui_widget_webview" ]]; then
    echo "${FEATURE},webview"
  else
    echo "${FEATURE}"
  fi
}

# True when the argument is one of the macOS-unsupported examples.
is_unsupported_example() {
  local candidate="$1" skipped
  for skipped in "${MACOS_UNSUPPORTED_EXAMPLES[@]}"; do
    [[ "${candidate}" == "${skipped}" ]] && return 0
  done
  return 1
}

# True when the argument is an "application"-category example (stored in apps/).
is_application_example() {
  local candidate="$1" app
  for app in "${APP_EXAMPLES[@]}"; do
    [[ "${candidate}" == "${app}" ]] && return 0
  done
  return 1
}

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
      is_unsupported_example "${base}" && continue
      examples+=("${base}")
    done
    for base in "${EXTRA_WIDGET_EXAMPLES[@]}"; do
      [[ -f "${EXAMPLES_DIR}/${base}.rs" ]] || continue
      examples+=("${base}")
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in "${APP_EXAMPLES[@]}"; do
      [[ -f "${EXAMPLES_DIR}/${app}.rs" ]] || continue
      examples+=("${app}")
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "demos" ]]; then
    for demo in "${DEMO_EXAMPLES[@]}"; do
      [[ -f "${EXAMPLES_DIR}/${demo}.rs" ]] || continue
      examples+=("${demo}")
    done
  fi
fi

if [[ "${SHOWCASE}" == "1" && "${#EXAMPLE_FILTERS[@]}" -eq 0 ]]; then
  # Tour-enabled examples are the ones whose entry point reads the showcase
  # mode (common/showcase.rs).
  examples=()
  for path in "${EXAMPLES_DIR}"/gui_*.rs; do
    grep -q "showcase::mode_from_env" "${path}" || continue
    examples+=("$(basename "${path}" .rs)")
  done
fi

if [[ "${LIST_ONLY}" == "1" ]]; then
  printf '%s\n' "${examples[@]+"${examples[@]}"}"
  exit 0
fi

# Window discovery: the example's own window is located by PID and screencapture
# is asked for exactly that window. Discovery goes through the CoreGraphics
# window list (JXA), because System Events "id of window" returns an AX id that
# `screencapture -l` cannot use -- feeding it one made screencapture silently
# emit a whole-display grab. System Events bounds remain as a fallback,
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
# pick and yield a blank capture.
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

# Verify that a candidate AX region is not covered by another process's layer-0
# on-screen window before taking a desktop-scoped `screencapture -R` fallback
# (occluded AX grabs otherwise capture IDE/browser pixels).
window_rect_is_occluded() {
  local pid="$1" rx="$2" ry="$3" rw="$4" rh="$5"
  if command -v swift >/dev/null 2>&1; then
    swift - "${pid}" "${rx}" "${ry}" "${rw}" "${rh}" 2>/dev/null <<'EOF'
import CoreGraphics
import Foundation

guard CommandLine.arguments.count >= 6,
      let pid = Int(CommandLine.arguments[1]),
      let rx = Double(CommandLine.arguments[2]),
      let ry = Double(CommandLine.arguments[3]),
      let rw = Double(CommandLine.arguments[4]),
      let rh = Double(CommandLine.arguments[5]) else {
    exit(0)
}
let target = CGRect(x: rx, y: ry, width: rw, height: rh)
let list = CGWindowListCopyWindowInfo(.optionOnScreenOnly, kCGNullWindowID) as? [[String: Any]] ?? []
for w in list {
    guard let ownerPid = w[kCGWindowOwnerPID as String] as? Int else { continue }
    if ownerPid == pid {
        // Reached target process's frontmost window in z-order: nothing above it
        exit(0)
    }
    guard let layer = w[kCGWindowLayer as String] as? Int, layer == 0,
          let bounds = w[kCGWindowBounds as String] as? [String: Any],
          let width = bounds["Width"] as? Double, width >= 50,
          let height = bounds["Height"] as? Double, height >= 50,
          let x = bounds["X"] as? Double,
          let y = bounds["Y"] as? Double else { continue }
    let other = CGRect(x: x, y: y, width: width, height: height)
    let inter = target.intersection(other)
    if !inter.isNull && (inter.width * inter.height) > (target.width * target.height * 0.05) {
        // Occluded by another layer-0 window above the target
        exit(2)
    }
}
exit(0)
EOF
    local rc=$?
    if [[ "${rc}" -eq 2 ]]; then
      return 0
    fi
    return 1
  fi
  return 1
}

# Wait for the example's window and print its info line. Fails fast when the
# process dies (a crashed example cannot produce a window).
wait_for_window() {
  local pid="$1" info="" poll=0
  local deadline=$((SECONDS + WINDOW_TIMEOUT))
  # Phase 1: nudge activation and prefer CoreGraphics window discovery so captures
  # get a true window ID (immune to overlapping windows) instead of dropping to -R.
  while ((SECONDS < deadline - 2)); do
    if ! kill -0 "${pid}" >/dev/null 2>&1; then
      return 1
    fi
    if (( poll % 4 == 0 )); then
      activate_app "${pid}" >/dev/null 2>&1 || true
    fi
    info="$(window_info_swift "${pid}")" || true
    if [[ -z "${info}" ]]; then
      info="$(window_info_jxa "${pid}")" || true
    fi
    if [[ -n "${info}" ]]; then
      printf 'cg %s' "${info}"
      return 0
    fi
    poll=$((poll + 1))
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

# A window only draws active (coloured) decorations while it is key, and a
# freshly launched example can lose activation to any other app within
# milliseconds of showing its window. `activate_app` therefore re-asserts
# frontmost status (System Events first -- the same trust path as the AX window
# fallback -- then NSRunningApplication), and `wait_for_key_window` confirms the
# example really owns the key window before the pixels are grabbed.
activate_app() {
  local pid="$1" out
  out="$(osascript 2>&1 <<APPLESCRIPT
tell application "System Events"
  set targetProcess to first process whose unix id is ${pid}
  set frontmost of targetProcess to true
end tell
return "ok"
APPLESCRIPT
)" || true
  if [[ "${out}" == "ok" ]]; then
    return 0
  fi
  # Best effort only: macOS may decline an activation request that does not come
  # from the frontmost process, in which case the confirmation loop decides.
  osascript -l JavaScript -e '
ObjC.import("AppKit");
function run(argv) {
  var app = $.NSRunningApplication.runningApplicationWithProcessIdentifier(parseInt(argv[0], 10));
  if (!app || app.isNil()) return "no-app";
  try { app.activateWithOptions($.NSApplicationActivateIgnoringOtherApps); } catch (e) {}
  return "sent";
}' "${pid}" >/dev/null 2>&1 || true
  return 0
}

# True when System Events reports the example as frontmost with a main (key)
# window focused.
key_window_confirmed() {
  local pid="$1" out
  out="$(osascript 2>&1 <<APPLESCRIPT
tell application "System Events"
  tell first process whose unix id is ${pid}
    if not frontmost then return "no-frontmost"
    set focusedWindow to value of attribute "AXFocusedWindow"
    if focusedWindow is missing value then return "no-focused-window"
    if not (value of attribute "AXMain" of focusedWindow) then return "not-main"
    return "ok"
  end tell
end tell
APPLESCRIPT
)" || true
  [[ "${out}" == "ok" ]]
}

# Re-assert activation until the example owns the key window, or the timeout
# elapses. Returns non-zero on timeout (the caller decides how loud that is).
wait_for_key_window() {
  local pid="$1" timeout="${2:-${KEY_WINDOW_TIMEOUT}}"
  local deadline=$((SECONDS + timeout))
  while (( SECONDS < deadline )); do
    activate_app "${pid}"
    if key_window_confirmed "${pid}"; then
      return 0
    fi
    sleep 0.25
  done
  return 1
}

# Classify the caption-button strip of a capture as "active" (coloured traffic
# lights), "inactive" (the neutral-grey traffic lights and pale title bar of a
# non-key window) or "unknown" (no title bar to judge, or an unreadable PNG).
# Prints "<classification> <detail>".
probe_window_decorations() {
  local file="$1"
  if ! command -v python3 >/dev/null 2>&1; then
    printf 'unknown python3-missing'
    return 0
  fi
  python3 - "${file}" <<'PY'
import struct
import sys
import zlib

# The strip that holds the caption buttons, in pixels: 240x60 covers the
# traffic lights at 1x and 2x window scales.
STRIP_W, STRIP_H = 240, 60
ACTIVE_MIN_SAT = 60
INACTIVE_MAX_SAT = 20


def top_rows(path, count):
    """Return (width, channels, [row bytes]) for the first `count` scanlines."""
    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos, idat, header = 8, bytearray(), None
    while pos + 8 <= len(data):
        length, = struct.unpack(">I", data[pos:pos + 4])
        ctype = data[pos + 4:pos + 8]
        chunk = data[pos + 8:pos + 8 + length]
        if ctype == b"IHDR":
            header = struct.unpack(">IIBBBBB", chunk)
        elif ctype == b"IDAT":
            idat += chunk
        elif ctype == b"IEND":
            break
        pos += 12 + length
    if header is None:
        return None
    width, height, depth, color, _, _, interlace = header
    # 2 = truecolour RGB (no alpha), 6 = truecolour RGBA.
    channels = {2: 3, 6: 4}.get(color)
    if depth != 8 or channels is None or interlace != 0:
        return None
    raw = zlib.decompress(bytes(idat))
    stride = width * channels
    rows, prev, offset = [], bytearray(stride), 0
    for y in range(min(count, height)):
        ftype = raw[offset]
        offset += 1
        line = bytearray(raw[offset:offset + stride])
        offset += stride
        if ftype == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif ftype == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif ftype == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif ftype == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pred = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 0xFF
        elif ftype != 0:
            return None
        rows.append(bytes(line))
        prev = line
    return width, channels, rows


loaded = top_rows(sys.argv[1], STRIP_H)
if loaded is None:
    print("unknown no-probe")
    sys.exit(0)
width, channels, rows = loaded
max_sat, opaque, total_luma = -1, 0, 0
for row in rows:
    for x in range(min(STRIP_W, width)):
        o = x * channels
        r, g, b = row[o], row[o + 1], row[o + 2]
        a = row[o + 3] if channels == 4 else 255
        if a < 200:
            continue
        opaque += 1
        total_luma += (r + g + b) / 3.0
        sat = max(r, g, b) - min(r, g, b)
        if sat > max_sat:
            max_sat = sat
if max_sat < 0:
    print("unknown no-opaque-titlebar")
elif max_sat >= ACTIVE_MIN_SAT:
    print(f"active sat={max_sat}")
elif max_sat <= INACTIVE_MAX_SAT and total_luma / opaque >= 150:
    print(f"inactive sat={max_sat}")
else:
    print(f"unknown sat={max_sat}")
PY
}

# Capture the example's window into $2. Sets METHOD for logging. Preferred
# path is `screencapture -l<cgid>` (the window itself, immune to anything
# overlapping it); the fallback captures the window's screen region. Both are
# validated; a failed validation deletes the file and retries the other path.
capture_window_once() {
  local pid="$1" dest="$2" extra_delay="${3:-0}" info kind win_id bx by bw bh rx ry rw rh
  info="$(wait_for_window "${pid}")" || return 1
  read -r kind win_id bx by bw bh <<<"${info}" || return 1
  # Bring the example forward while the just-shown window finishes rendering,
  # then re-assert it immediately before the grab: the second call matters,
  # because activation can be stolen during the settle delay.
  wait_for_key_window "${pid}" >/dev/null 2>&1 || true
  sleep "${STARTUP_DELAY}"
  if [[ "${extra_delay}" != "0" ]]; then
    sleep "${extra_delay}"
  fi
  if ! wait_for_key_window "${pid}" >/dev/null 2>&1; then
    KEY_WINDOW_CONFIRMED=0
    echo "[warn] ${dest##*/}: example never confirmed as the key window; capturing anyway"
  else
    KEY_WINDOW_CONFIRMED=1
  fi
  # Re-query CG window list after key-window activation & settle delay if
  # Phase 1 fell back to AX before the window became on-screen.
  if [[ "${kind}" != "cg" ]]; then
    local refreshed_info
    refreshed_info="$(window_info_for_pid "${pid}")" || true
    if [[ "${refreshed_info}" == cg\ * ]]; then
      info="${refreshed_info}"
      read -r kind win_id bx by bw bh <<<"${info}" || return 1
    fi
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
  # A region grab records whatever is on screen there, so it is only
  # trustworthy while the example is confirmed frontmost and unoccluded
  # (a covered window otherwise saved another app's pixels).
  if (( KEY_WINDOW_CONFIRMED == 0 )); then
    echo "[warn] ${dest##*/}: window-id capture unavailable and window not frontmost; refusing a region grab"
    return 1
  fi
  if window_rect_is_occluded "${pid}" "${rx}" "${ry}" "${rw}" "${rh}"; then
    echo "[warn] ${dest##*/}: window-id unavailable and AX region ${rx},${ry},${rw}x${rh} is occluded by another window; refusing region grab"
    return 1
  fi
  if screencapture -x -o -R"${rx},${ry},${rw},${rh}" "${dest}" 2>/dev/null && capture_matches_window "${dest}" "${bw}" "${bh}"; then
    METHOD="window region ${rx},${ry},${rw}x${rh} (window id unavailable)"
    return 0
  fi
  rm -f "${dest}"
  return 1
}

# Capture with decoration validation: a window-scoped, size-validated grab whose
# caption buttons are coloured. Sets METHOD and DECORATIONS for logging; an
# inactive-window capture is re-taken (up to DECORATION_RETRIES) and never kept.
capture_window() {
  local pid="$1" dest="$2" extra_delay="${3:-0}" attempt=1 decorations=""
  METHOD=""
  DECORATIONS=""
  KEY_WINDOW_CONFIRMED=0
  while (( attempt <= DECORATION_RETRIES )); do
    if capture_window_once "${pid}" "${dest}" "${extra_delay}"; then
      decorations="$(probe_window_decorations "${dest}")"
      DECORATIONS="${decorations}"
      if [[ "${decorations}" == inactive* ]]; then
        if [[ "${ALLOW_INACTIVE}" == "1" ]]; then
          echo "[warn] ${dest##*/}: inactive window decorations (${decorations}), but ALLOW_INACTIVE=1; keeping capture"
          DECORATIONS="${decorations}"
          return 0
        fi
        echo "[retry] ${dest##*/}: inactive window decorations (${decorations}); re-activating (attempt ${attempt}/${DECORATION_RETRIES})"
      else
        DECORATIONS="${decorations}"
        return 0
      fi
    fi
    attempt=$((attempt + 1))
  done
  rm -f "${dest}"
  return 1
}

failures=0

GALLERY_FIXTURE_DIR="${ROOT_DIR}/target/capture-samples/sample-photos"
GALLERY_APPDATA_DIR="${ROOT_DIR}/target/capture-appdata"
FILE_MANAGER_FIXTURE_DIR="${FILE_MANAGER_FIXTURE_DIR:-/tmp/native-gui-fm-fixture}"
prepare_gallery_fixture() {
  rm -rf "${GALLERY_FIXTURE_DIR}"
  mkdir -p "${GALLERY_FIXTURE_DIR}" "${GALLERY_APPDATA_DIR}/macos-home/Library/Application Support"
  python3 "${ROOT_DIR}/scripts/make_gallery_samples.py" "${GALLERY_FIXTURE_DIR}"
}
prepare_file_manager_fixture() {
  rm -rf "${FILE_MANAGER_FIXTURE_DIR}"
  mkdir -p "${FILE_MANAGER_FIXTURE_DIR}/Documents" "${FILE_MANAGER_FIXTURE_DIR}/Projects"
  printf 'Synthetic screenshot sample. No personal files.\n' >"${FILE_MANAGER_FIXTURE_DIR}/Readme.txt"
  printf 'Example project notes.\n' >"${FILE_MANAGER_FIXTURE_DIR}/Documents/Notes.txt"
  printf 'task,status\nExample task,Done\n' >"${FILE_MANAGER_FIXTURE_DIR}/Projects/Tasks.csv"
  find "${FILE_MANAGER_FIXTURE_DIR}" -exec touch -t 202401010000.00 {} +
}

for example in "${examples[@]+"${examples[@]}"}"; do
  subfolder="widgets"
  if is_application_example "${example}"; then
    subfolder="apps"
  elif [[ "${example}" == "gui_gpu_paint" ]]; then
    subfolder="demos"
  fi
  dest_file="${OUTPUT_DIR}/${subfolder}/${example}.png"
  log_file="${LOG_DIR}/${example}.log"

  gallery_env=()
  extra_capture_delay="0"
  if [[ "${example}" == "gui_photo_gallery" ]]; then
    prepare_gallery_fixture
    extra_capture_delay="5"
    gallery_env=(
      "NATIVE_GUI_GALLERY_FOLDER=${GALLERY_FIXTURE_DIR}"
      "HOME=${GALLERY_APPDATA_DIR}/macos-home"
    )
  elif [[ "${example}" == "gui_file_manager" ]]; then
    prepare_file_manager_fixture
    extra_capture_delay="3"
    gallery_env=(
      "NATIVE_GUI_FILE_MANAGER_FOLDER=${FILE_MANAGER_FIXTURE_DIR}"
      "HOME=${FILE_MANAGER_FIXTURE_DIR}"
    )
  elif [[ "${example}" == "gui_download_manager" ]]; then
    extra_capture_delay="1"
  elif [[ "${example}" == "gui_socket_chat" ]]; then
    extra_capture_delay="0.5"
  elif [[ "${example}" == "gui_wysiwyg_editor" ]]; then
    rm -f "${HOME}/Library/Application Support/native-gui/wysiwyg-editor/autosave.native-gui-journal.json"* 2>/dev/null || true
  fi

  # Bound the launch with the example's own autoclose hook. The
  # app-specific name mirrors `platform_backend::autoclose_var()` (crate name
  # minus the `gui_`/`mock_` prefix, uppercased); the shared fallback covers
  # any example that reads only the generic variable. `tr` keeps the script
  # working on macOS bash 3.2, which has no `${var^^}`.
  autoclose_slug="${example#gui_}"
  autoclose_slug="${autoclose_slug#mock_}"
  autoclose_slug="$(printf '%s' "${autoclose_slug}" | tr '[:lower:]' '[:upper:]')"
  autoclose_var="NATIVE_GUI_${autoclose_slug}_AUTOCLOSE_MS"
  autoclose_env=(
    "${autoclose_var}=${AUTOCLOSE_MS}"
    "NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS=${AUTOCLOSE_MS}"
  )
  if [[ "${example}" =~ ^(gui_gpu_paint|gui_todo_board|gui_download_manager|gui_socket_chat|gui_sqlite_explorer|gui_widget_metal_canvas)$ ]]; then
    autoclose_env+=("NATIVE_GUI_SCREENSHOT_MODE=1")
  elif [[ "${example}" == "gui_multi_select_dropdown" ]]; then
    # Capture the open option list on every lane.
    autoclose_env+=("NATIVE_GUI_DROPDOWN_OPEN=1")
  fi

  if [[ "${SKIP_BUILD}" != "1" ]]; then
    echo "[build] cargo build -p native-gui-examples --features $(example_features "${example}") --example ${example}"
    if ! (cd "${ROOT_DIR}" && cargo build -p native-gui-examples --features "$(example_features "${example}")" --example "${example}") >>"${log_file}" 2>&1; then
      echo "[fail] ${example}: build failed (see ${log_file})"
      failures=$((failures + 1))
      continue
    fi
  fi

  exe="${CARGO_TARGET_DIR:-${ROOT_DIR}/target}/debug/examples/${example}"
  if [[ ! -x "${exe}" ]]; then
    echo "[fail] ${example}: binary not found at ${exe}"
    failures=$((failures + 1))
    continue
  fi

  # Stage the freshly built example before launching it: while this lane runs,
  # other lanes' `cargo test` / default-feature builds rewrite
  # target/debug/examples/* in this shared working tree. The capture runs its
  # own copy so a concurrently rebuilt binary cannot silently replace the Cocoa
  # one mid-run (a default-feature binary exits at once with the
  # native-backend hint, which the retry below detects).
  staged_exe="${CAPTURE_BIN_DIR}/${example}"

  launch_example() {
    (
      cd "${ROOT_DIR}"
      exec env "${gallery_env[@]+"${gallery_env[@]}"}" "${showcase_env[@]+"${showcase_env[@]}"}" "${autoclose_env[@]}" "${staged_exe}"
    ) >"${log_file}" 2>&1 &
    app_pid=$!
  }

  cp -f "${exe}" "${staged_exe}"

  # In showcase mode every tour step is its own launch, started in
  # that action's result state; otherwise one launch with no step.
  steps=("")
  if [[ "${SHOWCASE}" == "1" ]]; then
    steps=()
    while IFS= read -r step_id; do
      [[ -z "${step_id}" ]] && continue
      if [[ "${#SHOWCASE_STEPS[@]}" -gt 0 ]]; then
        wanted=0
        for only in "${SHOWCASE_STEPS[@]}"; do
          [[ "${only}" == "${step_id}" ]] && wanted=1
        done
        [[ "${wanted}" == "1" ]] || continue
      fi
      steps+=("${step_id}")
    done < <(NATIVE_GUI_SHOWCASE_LIST=1 "${staged_exe}" 2>/dev/null)
    if [[ "${#steps[@]}" -eq 0 ]]; then
      echo "[skip] ${example}: no showcase tour (NATIVE_GUI_SHOWCASE_LIST printed nothing)"
      continue
    fi
    mkdir -p "${OUTPUT_DIR}/showcase/${example}"
  fi

  for step_id in "${steps[@]}"; do
  showcase_env=()
  if [[ -n "${step_id}" ]]; then
    showcase_env=("NATIVE_GUI_SHOWCASE_STEP=${step_id}")
    dest_file="${OUTPUT_DIR}/showcase/${example}/${step_id}.png"
  fi

  # Launch the staged binary directly so its PID owns the window we capture.
  # The subshell keeps the working directory at the repo root and 'exec' keeps
  # the PID identical to the example process.
  echo "[run] ${exe} ${step_id:+(step ${step_id}) }(${autoclose_var}=${AUTOCLOSE_MS}, NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS=${AUTOCLOSE_MS})"
  launch_example

  # Capture exactly the located window (after it appears and settles), then
  # validate the saved pixels against the window's own size and its decorations.
  # There is deliberately no whole-display fallback: a missing window or a
  # mismatched capture is a loud failure, never a saved desktop grab.
  captured=0
  launch_attempt=1
  while (( launch_attempt <= 2 )); do
    if capture_window "${app_pid}" "${dest_file}" "${extra_capture_delay}"; then
      captured=1
      break
    fi
    kill -TERM "${app_pid}" 2>/dev/null || true
    wait "${app_pid}" 2>/dev/null || true
    if (( launch_attempt == 1 )) && grep -q "requires a native backend" "${log_file}" 2>/dev/null; then
      echo "[retry] ${example}: staged binary was rebuilt with default features; rebuilding"
      if (cd "${ROOT_DIR}" && cargo build -p native-gui-examples --features "$(example_features "${example}")" --example "${example}") >>"${log_file}" 2>&1; then
        cp -f "${exe}" "${staged_exe}"
        launch_example
        launch_attempt=$((launch_attempt + 1))
        continue
      fi
    fi
    # The window-id grab is intermittently unavailable on a fresh
    # launch; one clean relaunch recovers it without ever falling back to a
    # region grab of a covered window.
    if (( launch_attempt == 1 )); then
      echo "[retry] ${dest_file##*/}: relaunching for a second capture attempt"
      launch_example
      launch_attempt=$((launch_attempt + 1))
      continue
    fi
    break
  done
  if (( captured )); then
    echo "[ok] ${dest_file} (${METHOD}; decorations ${DECORATIONS}; key window ${KEY_WINDOW_CONFIRMED})"
  else
    if [[ "${DECORATIONS}" == inactive* ]]; then
      echo "[fail] ${example}: window decorations stayed inactive after ${DECORATION_RETRIES} attempts (${DECORATIONS}); asset not written (see ${log_file})"
    else
      echo "[fail] ${example}: no validated window capture within ${WINDOW_TIMEOUT}s (see ${log_file})"
    fi
    failures=$((failures + 1))
  fi

  # Let the example end its own run (NATIVE_GUI_<APP>_AUTOCLOSE_MS) before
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
done

# Update cross-platform matrix gallery and manifest only for canonical captures.
if [[ "${OUTPUT_DIR}" == "${DEFAULT_OUTPUT_DIR}" ]]; then
  if command -v python3 >/dev/null 2>&1; then
    echo "Updating cross-platform screenshot gallery..."
    python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
  fi
else
  echo "Scratch output dir (${OUTPUT_DIR}); skipping canonical gallery update."
fi

echo "macOS capture completed with ${failures} failures."
exit "${failures}"
