#!/usr/bin/env bash
# Automated Linux (GTK4) GUI Screenshot Capture Script for Native GUI.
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
# Examples live in the native-gui-examples workspace member; keep the legacy
# top-level examples/ path as a fallback for older checkouts.
if [[ -d "${ROOT_DIR}/apps/native-gui-examples/examples" ]]; then
  EXAMPLES_DIR="${ROOT_DIR}/apps/native-gui-examples/examples"
else
  EXAMPLES_DIR="${ROOT_DIR}/examples"
fi
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/linux"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"
STARTUP_DELAY="2.0"
FEATURE="gtk-backend"

# Cargo features for one example: the WebView example also needs the opt-in
# `webview` feature (and, on Linux, the WebKitGTK 6.0 development package).
example_features() {
  if [[ "$1" == "gui_widget_webview" ]]; then
    echo "${FEATURE},webview"
  else
    echo "${FEATURE}"
  fi
}
CATEGORY="all"
PREVIEW=0
SHOWCASE=0
declare -a SHOWCASE_STEPS=()
declare -a EXAMPLE_FILTERS=()
XVFB_ARGS=(-a -s "-screen 0 1440x900x24")

usage() {
  cat <<'EOF'
Usage: scripts/capture_linux_screenshots.sh [options]

Captures GTK4 native screenshots for Native GUI examples.

Options:
  --category <all|apps|widgets|demos>  Example category to capture (default: all)
  --example <name> [name ...]          Capture specific examples (repeatable; names
                                       may follow one flag and override --category)
  --output-dir <path>                  Output directory (default: docs/screenshots/linux)
  --delay <seconds>                    Settle delay after the example window appears (default: 2.0)
  --preview                            Also open the builder preview through the View menu
                                       and capture it as <example>_preview.png (
                                       requires xdotool and a preview-capable example)
  --showcase                           Capture every action of each example's
                                       showcase tour (NATIVE_GUI_SHOWCASE_STEP) into
                                       <output-dir>/showcase/<example>/<step>.png;
                                       without --example, every example that
                                       defines a tour
  --step <id>                          Re-capture only this tour step (repeatable;
                                       implies --showcase)
  --xvfb-args <args>                   Args passed to xvfb-run when re-executing headless
  -h, --help                           Show this help message

Requires xvfb-run (the script refuses to capture on a live desktop), xdotool or
wmctrl (to locate the example's own window by PID), and imagemagick (import) or
scrot (to capture that window).

Each example runs with a fresh temporary HOME and XDG profile, removed after
the process stops. File Manager and Photo Gallery use synthetic fixtures;
Todo Board starts with its built-in sample tasks. Noncanonical --output-dir
runs keep logs there and never regenerate the canonical gallery or manifests.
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
    --preview)
      PREVIEW=1
      shift
      ;;
    --showcase)
      SHOWCASE=1
      shift
      ;;
    --step)
      if [[ $# -lt 2 ]]; then
        echo "--step requires a tour step id" >&2
        exit 1
      fi
      SHOWCASE=1
      SHOWCASE_STEPS+=("$2")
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

# Park the pointer in the corner of the virtual screen, outside every example
# window, so no capture shows a hover highlight or a pointer-position readout
# that depends on where the pointer happened to rest. XWarpPointer needs no
# XTEST support, which a bare Xvfb may not offer, and Xvfb puts the pointer back
# in the middle of the screen when the warping client disconnects, so the helper
# stays connected until this script exits.
POINTER_PARKER_PID=""
if command -v python3 >/dev/null 2>&1; then
  python3 - <<'PY' &
import ctypes
import ctypes.util
import time

x11 = ctypes.CDLL(ctypes.util.find_library("X11"))
x11.XOpenDisplay.restype = ctypes.c_void_p
x11.XOpenDisplay.argtypes = [ctypes.c_char_p]
x11.XDefaultRootWindow.restype = ctypes.c_ulong
x11.XDefaultRootWindow.argtypes = [ctypes.c_void_p]
x11.XDisplayWidth.argtypes = [ctypes.c_void_p, ctypes.c_int]
x11.XDisplayHeight.argtypes = [ctypes.c_void_p, ctypes.c_int]
x11.XWarpPointer.argtypes = [
    ctypes.c_void_p, ctypes.c_ulong, ctypes.c_ulong, ctypes.c_int, ctypes.c_int,
    ctypes.c_uint, ctypes.c_uint, ctypes.c_int, ctypes.c_int,
]
x11.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
display = x11.XOpenDisplay(None)
if not display:
    raise SystemExit("cannot open the display")
x11.XWarpPointer(
    display, 0, x11.XDefaultRootWindow(display), 0, 0, 0, 0,
    x11.XDisplayWidth(display, 0) - 1, x11.XDisplayHeight(display, 0) - 1,
)
x11.XSync(display, 0)
while True:
    time.sleep(3600)
PY
  POINTER_PARKER_PID=$!
  sleep 0.5
fi

OUTPUT_DIR="$(realpath -m "${OUTPUT_DIR}")"
CANONICAL_OUTPUT_DIR="$(realpath -m "${ROOT_DIR}/docs/screenshots/linux")"
if [[ "${OUTPUT_DIR}" != "${CANONICAL_OUTPUT_DIR}" ]]; then
  LOG_DIR="${OUTPUT_DIR}/logs"
fi

mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"
mkdir -p "${OUTPUT_DIR}/demos"
if [[ "${SHOWCASE}" -eq 1 ]]; then
  mkdir -p "${OUTPUT_DIR}/showcase"
fi
mkdir -p "${LOG_DIR}"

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

# Builder preview capture. The GTK builder's View menu is driven by
# coordinate clicks (the L6 probe technique): the View label sits near the
# left end of the window's menu bar and the popup's first item is Run Preview.
# The offsets are from the editor window's own origin - the standard Adwaita /
# C-locale metrics of the 1440x900 Xvfb frame; adjust if the theme or locale
# changes the menu metrics. Blind clicks are only sent to the examples listed
# in PREVIEW_EXAMPLES.
PREVIEW_MENU_OFFSET_X=104
PREVIEW_MENU_OFFSET_Y=15
PREVIEW_ITEM_OFFSET_X=150
PREVIEW_ITEM_OFFSET_Y=43
# Seeding a design gives the preview real content: File > New from Template >
# Dialog form. The preview window opens at (0,0) on top of the editor, so the
# editor is raised before these clicks land (see capture_preview).
PREVIEW_FILE_MENU_OFFSET_X=16
PREVIEW_FILE_MENU_OFFSET_Y=15
PREVIEW_TEMPLATE_OFFSET_X=80
PREVIEW_TEMPLATE_OFFSET_Y=225
PREVIEW_TEMPLATE_ITEM_OFFSET_X=253
PREVIEW_TEMPLATE_ITEM_OFFSET_Y=230
PREVIEW_EXAMPLES="gui_wysiwyg_editor"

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
    # Mirrors the Win32 lane's widget list. Metal canvas is
    # macOS-only, so the Linux lane cannot capture it and its cell remains
    # pending. Color and font dialogs land with GTK picker mappings.
    while IFS= read -r f; do examples+=("$f"); done < <(find "${EXAMPLES_DIR}" -maxdepth 1 -type f -name 'gui_widget_*.rs' ! -name 'gui_widget_metal_canvas.rs' -printf '%f\n' | sed 's/\.rs$//' | sort)
    # gui_dialog_confirm is widget-category but does not use the gui_widget_
    # prefix, so the glob above misses it.
    if [[ -f "${EXAMPLES_DIR}/gui_dialog_confirm.rs" ]]; then
      examples+=("gui_dialog_confirm")
    fi
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
    for app in gui_todo_board gui_file_manager gui_batch_renamer gui_text_editor gui_calculator gui_wysiwyg_editor gui_controls_lab gui_preferences gui_wizard gui_drawing_board gui_photo_gallery gui_example_browser gui_csv_editor gui_http_inspector gui_job_runner gui_log_viewer gui_markdown_editor gui_sqlite_explorer; do
      if [[ -f "${EXAMPLES_DIR}/${app}.rs" ]]; then
        examples+=("${app}")
      fi
    done
  fi
  if [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "demos" ]]; then
    for demo in gui_multi_widget gui_spin_control gui_declarative_demo gui_event_dispatch gui_menu_example gui_gpu_paint gui_background_tasks gui_taborder gui_keyboard gui_access gui_artprov gui_socket_chat gui_form_validation gui_multi_state_tabs gui_tray_icon gui_multi_select_dropdown gui_calendar_planner gui_spreadsheet gui_folder_watcher gui_process_monitor gui_download_manager; do
      if [[ -f "${EXAMPLES_DIR}/${demo}.rs" ]]; then
        examples+=("${demo}")
      fi
    done
  fi
fi

# Showcase frames the default run keeps in docs/screenshots/linux/showcase
# alongside the main shots, as "<example>:<step>". A plain run (no --showcase,
# no --example) refreshes them too, so they never go stale.
declare -a DEFAULT_SHOWCASE_FRAMES=()
if [[ "${SHOWCASE}" -eq 0 && "${#EXAMPLE_FILTERS[@]}" -eq 0 ]] \
  && [[ "${CATEGORY}" == "all" || "${CATEGORY}" == "apps" ]]; then
  DEFAULT_SHOWCASE_FRAMES=("gui_sqlite_explorer:er-diagram")
fi

if [[ "${SHOWCASE}" -eq 1 && "${#EXAMPLE_FILTERS[@]}" -eq 0 ]]; then
  # Tour-enabled examples are the ones whose entry point reads the showcase mode (common/showcase.rs).
  examples=()
  for path in "${EXAMPLES_DIR}"/gui_*.rs; do
    grep -q "showcase::mode_from_env" "${path}" || continue
    examples+=("$(basename "${path}" .rs)")
  done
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
  if [[ "${WINDOW_TOOL}" == "xdotool" ]]; then
    # GtkEntry::grab_focus selects the whole field; drop that highlight so
    # captures do not show selected text in the first focused entry.
    # Preferences opens with the tab strip focused, where End would jump to
    # the last tab, so it skips the key.
    xdotool windowactivate "${wid}" >/dev/null 2>&1 || true
    if [[ "${example:-}" != "gui_preferences" ]]; then
      xdotool key --window "${wid}" --clearmodifiers End >/dev/null 2>&1 || true
    fi
  fi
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

# Largest visible window of the PID other than the space-separated <excludes>
# list, at least 120x120 (the View menu popup is 148x108, so it can never
# win), or an empty string. Used to pick up the builder preview window
# . xdotool only.
secondary_window_for_pid() {
  local pid="$1" excludes="$2"
  local best="" best_area=0 wid geometry width height area
  while IFS= read -r wid; do
    [[ -n "${wid}" ]] || continue
    case " ${excludes} " in
      *" ${wid} "*) continue ;;
    esac
    if ! geometry="$(xdotool getwindowgeometry --shell "${wid}" 2>/dev/null)"; then
      continue
    fi
    width="$(printf '%s\n' "${geometry}" | sed -n 's/^WIDTH=//p')"
    height="$(printf '%s\n' "${geometry}" | sed -n 's/^HEIGHT=//p')"
    if [[ ! "${width}" =~ ^[0-9]+$ || ! "${height}" =~ ^[0-9]+$ ]]; then
      continue
    fi
    if [[ "${width}" -lt 120 || "${height}" -lt 120 ]]; then
      continue
    fi
    area=$((width * height))
    if [[ "${area}" -gt "${best_area}" ]]; then
      best_area="${area}"
      best="${wid}"
    fi
  done < <(xdotool search --onlyvisible --pid "${pid}" 2>/dev/null || true)
  printf '%s' "${best}"
}

# Opens the builder preview through the View menu (coordinate clicks,
# offsets from the editor's own origin) and captures the window it opens
# beside the cell as <example>_preview.png. Skipped paths - examples outside
# PREVIEW_EXAMPLES, a non-xdotool window tool, or no second window - print a
# note and never fail the capture run.
capture_preview() {
  local example="$1" app_pid="$2" main_wid="$3" cell_file="$4"
  local preview_file="${cell_file%.png}_preview.png"

  case " ${PREVIEW_EXAMPLES} " in
    *" ${example} "*) ;;
    *)
      echo "[note] ${example}: no preview menu in the preview allowlist; skipping"
      return 0
      ;;
  esac

  if [[ "${WINDOW_TOOL}" != "xdotool" ]]; then
    echo "[fail] ${example}: requested preview capture needs xdotool"
    return 1
  fi

  xdotool mousemove --window "${main_wid}" "${PREVIEW_MENU_OFFSET_X}" "${PREVIEW_MENU_OFFSET_Y}"; sleep 0.4
  xdotool click 1; sleep 1.2
  xdotool mousemove --window "${main_wid}" "${PREVIEW_ITEM_OFFSET_X}" "${PREVIEW_ITEM_OFFSET_Y}"; sleep 0.4
  xdotool click 1

  local preview_wid="" deadline=$((SECONDS + 10))
  while ((SECONDS < deadline)); do
    if ! kill -0 "${app_pid}" >/dev/null 2>&1; then break; fi
    preview_wid="$(secondary_window_for_pid "${app_pid}" "${main_wid}")"
    [[ -n "${preview_wid}" ]] && break
    sleep 0.25
  done

  if [[ -z "${preview_wid}" ]]; then
    echo "[fail] ${example}: the preview command opened no second window within 10 s"
    return 1
  fi

  # The preview opens at (0,0) on top of the editor, so the editor's menus
  # would not receive the seed clicks. Raise the editor first, then load the
  # Dialog form template: the open preview auto-syncs the document change and
  # is recreated as a new window carrying the design content.
  xdotool windowraise "${main_wid}" >/dev/null 2>&1 || true
  sleep 0.5
  xdotool mousemove --window "${main_wid}" "${PREVIEW_FILE_MENU_OFFSET_X}" "${PREVIEW_FILE_MENU_OFFSET_Y}"; sleep 0.4
  xdotool click 1; sleep 1.0
  xdotool mousemove --window "${main_wid}" "${PREVIEW_TEMPLATE_OFFSET_X}" "${PREVIEW_TEMPLATE_OFFSET_Y}"; sleep 1.0
  xdotool click 1; sleep 0.8
  xdotool mousemove --window "${main_wid}" "${PREVIEW_TEMPLATE_ITEM_OFFSET_X}" "${PREVIEW_TEMPLATE_ITEM_OFFSET_Y}"; sleep 0.4
  xdotool click 1

  # Wait for the recreated preview window (largest visible window other than
  # the editor and the first preview window); fall back to the first one if
  # the preview updated in place instead.
  local seeded_wid=""
  deadline=$((SECONDS + 10))
  while ((SECONDS < deadline)); do
    if ! kill -0 "${app_pid}" >/dev/null 2>&1; then break; fi
    seeded_wid="$(secondary_window_for_pid "${app_pid}" "${main_wid} ${preview_wid}")"
    [[ -n "${seeded_wid}" ]] && break
    sleep 0.25
  done
  [[ -n "${seeded_wid}" ]] || seeded_wid="${preview_wid}"

  sleep "${STARTUP_DELAY}"
  if capture_window "${seeded_wid}" "${preview_file}"; then
    echo "[ok] ${preview_file} (window ${seeded_wid})"
  else
    echo "[fail] ${example}: capture of the preview window failed"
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

failures=0
profile_dir=""
app_pid=""
# The File Manager capture browses a short, fixed fixture home so the
# toolbar path and breadcrumb read the same on every run instead of showing a
# truncated random mktemp name (`/tmp/native-gui-linux-capture.Bqnyw7sY`).
FILE_MANAGER_HOME="/tmp/sample-home"
file_manager_home=""

cleanup_run() {
  if [[ -n "${app_pid}" ]]; then
    graceful_stop "${app_pid}"
    wait "${app_pid}" >/dev/null 2>&1 || true
    app_pid=""
  fi
  if [[ -n "${profile_dir}" ]]; then
    # Only remove the private directory allocated by this run's mktemp.
    if [[ "${profile_dir}" != /tmp/native-gui-linux-capture.* || ! -d "${profile_dir}" || -L "${profile_dir}" ]]; then
      echo "Refusing cleanup of unexpected capture profile: ${profile_dir}" >&2
      return 1
    fi
    rm -rf -- "${profile_dir}"
    profile_dir=""
  fi
  if [[ -n "${file_manager_home}" ]]; then
    # Only remove the fixed File Manager fixture this run created.
    if [[ "${file_manager_home}" == "${FILE_MANAGER_HOME}" && -d "${file_manager_home}" && ! -L "${file_manager_home}" && -O "${file_manager_home}" ]]; then
      rm -rf -- "${file_manager_home}"
    fi
    file_manager_home=""
  fi
}
stop_pointer_parker() {
  if [[ -n "${POINTER_PARKER_PID}" ]]; then
    kill "${POINTER_PARKER_PID}" 2>/dev/null || true
    POINTER_PARKER_PID=""
  fi
}
trap 'cleanup_run; stop_pointer_parker' EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

prepare_profile() {
  profile_dir="$(mktemp -d /tmp/native-gui-linux-capture.XXXXXXXX)"
  mkdir -p "${profile_dir}"/{home,config,data,cache,state,runtime}
  chmod 700 "${profile_dir}/runtime"
  profile_env=(
    "HOME=${profile_dir}/home"
    "XDG_CONFIG_HOME=${profile_dir}/config"
    "XDG_DATA_HOME=${profile_dir}/data"
    "XDG_CACHE_HOME=${profile_dir}/cache"
    "XDG_STATE_HOME=${profile_dir}/state"
    "XDG_RUNTIME_DIR=${profile_dir}/runtime"
    "GSETTINGS_BACKEND=memory"
  )
}

prepare_file_manager_fixture() {
  local fixture="${FILE_MANAGER_HOME}"
  if [[ -e "${fixture}" || -L "${fixture}" ]]; then
    if [[ -d "${fixture}" && ! -L "${fixture}" && -O "${fixture}" ]]; then
      rm -rf -- "${fixture}"
    else
      echo "Refusing to reuse unexpected File Manager fixture: ${fixture}" >&2
      return 1
    fi
  fi
  mkdir -m 700 "${fixture}"
  file_manager_home="${fixture}"
  mkdir -p "${fixture}/Documents" "${fixture}/Projects"
  printf 'Synthetic screenshot sample. No personal files.\n' >"${fixture}/Readme.txt"
  printf 'Example project notes.\n' >"${fixture}/Documents/Notes.txt"
  printf 'task,status\nExample task,Done\n' >"${fixture}/Projects/Tasks.csv"
  find "${fixture}" -exec touch -t 202401010000.00 {} +
}

prepare_batch_renamer_fixture() {
  local fixture="${profile_dir}/rename-fixture"
  mkdir -p "${fixture}"
  printf 'Synthetic invoice fixture.\n' >"${fixture}/invoice.txt"
  printf 'Synthetic photo fixture.\n' >"${fixture}/photo.txt"
  printf 'Synthetic report fixture.\n' >"${fixture}/report.txt"
  touch -t 202401010000.00 "${fixture}" "${fixture}"/*.txt
}

# GALLERY-021: `gui_photo_gallery` scans a folder pinned through
# `NATIVE_GUI_GALLERY_FOLDER`; seed the same deterministic sample set the
# Windows and macOS lanes use (scripts/make_gallery_samples.py) so
# the Linux cell shows the gallery instead of the empty-library state and
# the "Sample N" captions use the same smooth font. Fixtures and persisted
# settings are private per run.
prepare_gallery_fixture() {
  GALLERY_FIXTURE_DIR="${profile_dir}/sample-photos"
  mkdir -p "${GALLERY_FIXTURE_DIR}"
  python3 "${ROOT_DIR}/scripts/make_gallery_samples.py" "${GALLERY_FIXTURE_DIR}"
}

for example in "${examples[@]}"; do
  if [[ "${example}" =~ ^(gui_todo_board|gui_file_manager|gui_batch_renamer|gui_text_editor|gui_calculator|gui_wysiwyg_editor|gui_controls_lab|gui_preferences|gui_wizard|gui_drawing_board|gui_photo_gallery|gui_example_browser|gui_csv_editor|gui_http_inspector|gui_job_runner|gui_log_viewer|gui_markdown_editor|gui_sqlite_explorer)$ ]]; then
    dest_file="${OUTPUT_DIR}/apps/${example}.png"
  elif [[ "${example}" == "gui_gpu_paint" ]]; then
    dest_file="${OUTPUT_DIR}/demos/${example}.png"
  else
    dest_file="${OUTPUT_DIR}/widgets/${example}.png"
  fi
  log_file="${LOG_DIR}/${example}.log"

  # Capture the trigger-only state on every lane (Win/macOS already do).
  # Opening the GTK modal under Xvfb made the Linux atlas cell incomparable.
  auto_open_file_chooser="0"

  echo "[build] cargo build --features $(example_features "${example}") --example ${example}"
  if ! (cd "${ROOT_DIR}" && cargo build --features "$(example_features "${example}")" --example "${example}") >>"${log_file}" 2>&1; then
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

  # In showcase mode every tour step is its own launch, started in
  # that action's result state; otherwise one launch with no step, plus any
  # default showcase frame this example keeps.
  steps=("")
  for frame in "${DEFAULT_SHOWCASE_FRAMES[@]}"; do
    if [[ "${frame%%:*}" == "${example}" ]]; then
      steps+=("${frame#*:}")
      mkdir -p "${OUTPUT_DIR}/showcase/${example}"
    fi
  done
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
    done < <(NATIVE_GUI_SHOWCASE_LIST=1 "${exe}" 2>/dev/null)
    if [[ "${#steps[@]}" -eq 0 ]]; then
      echo "[skip] ${example}: no showcase tour (NATIVE_GUI_SHOWCASE_LIST printed nothing)"
      continue
    fi
    mkdir -p "${OUTPUT_DIR}/showcase/${example}"
  fi

  for step_id in "${steps[@]}"; do
    if [[ -n "${step_id}" ]]; then
      dest_file="${OUTPUT_DIR}/showcase/${example}/${step_id}.png"
      showcase_env=("NATIVE_GUI_SHOWCASE_STEP=${step_id}")
    else
      showcase_env=()
    fi

    prepare_profile
    fixture_env=()
    if [[ "${example}" == "gui_file_manager" ]]; then
      prepare_file_manager_fixture
      fixture_env+=(
        "NATIVE_GUI_FILE_MANAGER_FOLDER=${FILE_MANAGER_HOME}"
        "HOME=${FILE_MANAGER_HOME}"
      )
    elif [[ "${example}" == "gui_batch_renamer" ]]; then
      prepare_batch_renamer_fixture
      fixture_env+=("NATIVE_GUI_BATCH_RENAMER_FOLDER=${profile_dir}/rename-fixture")
    elif [[ "${example}" == "gui_photo_gallery" ]]; then
      prepare_gallery_fixture
      fixture_env+=("NATIVE_GUI_GALLERY_FOLDER=${GALLERY_FIXTURE_DIR}")
    elif [[ "${example}" == "gui_multi_select_dropdown" ]]; then
      # Picture the open option list (Rust/Python checked) like the
      # Win32 and TUI cells; the example starts collapsed otherwise.
      fixture_env+=("NATIVE_GUI_DROPDOWN_OPEN=1")
    fi

    # Launch the binary directly so its PID owns the window we capture. The
    # subshell keeps the working directory at the repo root and 'exec' keeps the
    # PID identical to the example process.
    echo "[run] ${exe}${step_id:+ (step ${step_id})}"
    (
      cd "${ROOT_DIR}"
      export NATIVE_GUI_AUTO_OPEN_FILE_CHOOSER="${auto_open_file_chooser}"
      if [[ "${example}" =~ ^(gui_gpu_paint|gui_todo_board|gui_download_manager|gui_socket_chat|gui_sqlite_explorer)$ ]]; then
        export NATIVE_GUI_SCREENSHOT_MODE=1
      else
        unset NATIVE_GUI_SCREENSHOT_MODE || true
      fi
      exec env "${profile_env[@]}" "${fixture_env[@]}" "${showcase_env[@]}" "${exe}"
    ) >"${log_file}" 2>&1 &
    app_pid=$!

    if ! wid="$(wait_for_window "${app_pid}")"; then
      echo "[fail] ${example}${step_id:+ (${step_id})}: no visible example window within ${WINDOW_TIMEOUT}s (see ${log_file})"
      failures=$((failures + 1))
      cleanup_run
      continue
    fi

    sleep "${STARTUP_DELAY}"

    if capture_window "${wid}" "${dest_file}"; then
      echo "[ok] ${dest_file} (window ${wid})"
    else
      echo "[fail] ${example}${step_id:+ (${step_id})}: capture of window ${wid} failed"
      failures=$((failures + 1))
    fi

    if [[ "${PREVIEW}" -eq 1 && -z "${step_id}" ]]; then
      if ! capture_preview "${example}" "${app_pid}" "${wid}" "${dest_file}"; then
        failures=$((failures + 1))
      fi
    fi

    cleanup_run
  done
done

# Update cross-platform matrix gallery and manifest
if [[ "${OUTPUT_DIR}" != "${CANONICAL_OUTPUT_DIR}" ]]; then
  echo "Scratch output: skipping canonical gallery and manifest generation."
elif command -v python3 >/dev/null 2>&1; then
  echo "Updating cross-platform screenshot gallery..."
  python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
elif command -v python >/dev/null 2>&1; then
  echo "Updating cross-platform screenshot gallery..."
  python "${ROOT_DIR}/scripts/update_screenshot_gallery.py"
fi

echo "Linux capture finished with ${failures} failures."
exit "${failures}"
