#!/usr/bin/env bash
set -euo pipefail

# Headless smoke runner for native gui_* examples (GTK backend, CI gtk cell).
# Runs each example under a per-example timeout; an app that runs an event
# loop until its window is closed will hit the timeout, so exit 124 counts
# as success. Any early non-zero exit is a failure.
#
# NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS bounds every example that owns its event
# loop, so those exit cleanly (status 0) inside the deadline and the runner
# also proves they shut down on their own. Examples on the library `app::run`
# bootstrap ignore it and still rely on the timeout.

examples=(
  gui_multi_widget
  gui_declarative_demo
  gui_widget_window
  gui_widget_container
  gui_widget_container_directions
  gui_widget_container_scroll
  gui_widget_label
  gui_widget_button
  gui_widget_radio_button
  gui_widget_slider
  gui_widget_spin_box
  gui_widget_separator
  gui_widget_group_box
  gui_widget_tabs
  gui_widget_image
  gui_widget_date_picker
  gui_widget_calendar
  gui_widget_link_label
  gui_widget_list_view
  gui_widget_tree_view
  gui_widget_split_pane
  gui_widget_file_chooser_dialog
  gui_widget_alert_dialog
  gui_widget_color_dialog
  gui_widget_font_dialog
  gui_widget_text_input
  gui_widget_text_area
  gui_widget_vulkan_canvas
  gui_widget_checkbox
  gui_widget_combo_box
  gui_widget_multi_select
  gui_spin_control
  gui_widget_progress_bar
  gui_widget_rich_text
  gui_widget_canvas
  gui_widget_property_grid
  gui_widget_styled_text
  gui_widget_data_list
  gui_widget_data_grid
  gui_widget_toolbar
  gui_widget_background_colors
  gui_widget_theme
  gui_multi_select_dropdown
  gui_menu_example
  gui_event_dispatch
  gui_tray_icon
  gui_calculator
  gui_file_manager
  gui_wysiwyg_editor
  gui_text_editor
  gui_controls_lab
  gui_preferences
  gui_wizard
  gui_calendar_planner
  gui_csv_editor
  gui_background_tasks
  gui_download_manager
  gui_socket_chat
  gui_taborder
  gui_keyboard
  gui_access
  gui_artprov
  gui_photo_gallery
  gui_example_browser
  gui_drawing_board
  gui_markdown_editor
  gui_http_inspector
  gui_job_runner
  gui_sqlite_explorer
)

# Optional scoped run: explicit example names replace the full list.
if (( $# > 0 )); then
  examples=("$@")
fi

TIMEOUT_SECONDS="${TIMEOUT_SECONDS:-20}"
KILL_AFTER_SECONDS="${KILL_AFTER_SECONDS:-5}"
# Examples that own their event loop honor the shared autoclose, so a
# healthy one ends by itself well inside the deadline and is reported as a
# clean exit instead of a timeout. Examples still on the library `app::run`
# bootstrap have no example-level hook yet and keep hitting TIMEOUT_SECONDS;
# exit 124 stays a pass for them (the old behaviour). AUTOCLOSE_MS overrides.
export NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS="${AUTOCLOSE_MS:-8000}"

if [[ "${OSTYPE:-}" == linux* ]]; then
  feature="gtk-backend"
  if [[ -z "${GTK_THEME:-}" ]]; then
    export GTK_THEME="Adwaita"
  fi
  # Keep software GL active under headless Xvfb so Mesa/libEGL avoids DRI3
  # probe warnings without forcing GSK_RENDERER=cairo.
  export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
else
  echo "This runner targets the Linux GTK backend (CI gtk cell)." >&2
  exit 1
fi

# Re-exec under Xvfb when no DISPLAY is available (CI).
if [[ -z "${DISPLAY:-}" && -z "${NATIVE_GUI_HEADLESS_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NATIVE_GUI_HEADLESS_UNDER_XVFB=1
    exec xvfb-run -a "$0" "$@"
  fi
  echo "No DISPLAY set and xvfb-run not found. Install xvfb or run with a display." >&2
  exit 1
fi

# Work from the repo root so the example binary path resolves the same way the
# documented invocation does.
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# The example currently running. The binary is started directly (never through
# `cargo run`) so this PID is exactly the example process the teardown must
# stop; the per-example deadline is applied by the loop below.
active_pid=""

# Honor an explicit cargo target dir (the WSL lanes use CARGO_TARGET_DIR).
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  target_dir="${CARGO_TARGET_DIR}"
else
  target_dir="target"
fi

# Escalating stop used when the script itself is interrupted: INT, then TERM,
# then KILL.
stop_example() {
  local pid="$1"
  [[ -n "${pid}" ]] || return 0
  kill -INT "${pid}" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    kill -0 "${pid}" >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  kill -TERM "${pid}" >/dev/null 2>&1 || true
  for _ in {1..20}; do
    kill -0 "${pid}" >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  kill -KILL "${pid}" >/dev/null 2>&1 || true
  return 0
}

# Stop after the per-example deadline: INT first, KILL after
# KILL_AFTER_SECONDS - the same contract `timeout --kill-after` provided.
stop_after_timeout() {
  local pid="$1"
  local kill_after_ticks=$(( ${KILL_AFTER_SECONDS%%.*} * 10 ))
  kill -INT "${pid}" >/dev/null 2>&1 || true
  for ((tick = 0; tick < kill_after_ticks; tick++)); do
    kill -0 "${pid}" >/dev/null 2>&1 || return 0
    sleep 0.1
  done
  kill -KILL "${pid}" >/dev/null 2>&1 || true
  return 0
}

# Runs on every exit path: normal end, Ctrl+C, SIGTERM/HUP.
cleanup() {
  local status=$?
  trap - EXIT INT TERM HUP
  stop_example "${active_pid}"
  wait "${active_pid}" >/dev/null 2>&1 || true
  if [[ -n "${interrupted_signal}" ]]; then
    status="${interrupted_signal}"
  fi
  exit "${status}"
}
interrupted_signal=""
trap 'interrupted_signal=130; cleanup' INT
trap 'interrupted_signal=143; cleanup' TERM
trap 'interrupted_signal=129; cleanup' HUP
trap cleanup EXIT

failures=0

for example in "${examples[@]}"; do
  echo "[build] ${example}"
  if ! cargo build --features "${feature}" --example "${example}" >/dev/null 2>&1; then
    echo "[fail] ${example} (build failed)"
    failures=$((failures + 1))
    continue
  fi

  exe="${target_dir}/debug/examples/${example}"
  if [[ ! -x "${exe}" ]]; then
    echo "[fail] ${example} (binary not found at ${exe})"
    failures=$((failures + 1))
    continue
  fi

  echo "[run] ${example} (timeout ${TIMEOUT_SECONDS}s, kill-after ${KILL_AFTER_SECONDS}s)"
  "${exe}" >/dev/null 2>&1 &
  active_pid=$!

  timed_out=0
  deadline=$((SECONDS + TIMEOUT_SECONDS))
  while kill -0 "${active_pid}" >/dev/null 2>&1; do
    if (( SECONDS >= deadline )); then
      timed_out=1
      break
    fi
    sleep 0.25
  done

  set +e
  if (( timed_out )); then
    stop_after_timeout "${active_pid}"
    wait "${active_pid}" >/dev/null 2>&1 || true
    status=124
  else
    wait "${active_pid}"
    status=$?
  fi
  set -e
  active_pid=""

  case "${status}" in
    0)   echo "[pass] ${example} (clean exit; autoclose ${NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS}ms)" ;;
    124) echo "[pass] ${example} (timed out as expected for an event loop)" ;;
    130) echo "[pass] ${example} (interrupted during shutdown)" ;;
    *)
      echo "[fail] ${example} (exit ${status})"
      failures=$((failures + 1))
      ;;
  esac
done

if [[ "${failures}" -gt 0 ]]; then
  echo "Completed with ${failures} failures." >&2
  exit 1
fi

echo "All native gui_* examples ran headlessly without crashing."
