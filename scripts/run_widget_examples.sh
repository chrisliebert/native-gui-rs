#!/usr/bin/env bash
set -euo pipefail

# Work from the repo root so the example binary path (and the examples' own
# relative asset paths) resolve the same way the documented invocation does.
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Interactive walkthrough runner for the native gui_* examples (gtk/win32/cocoa
# feature selection below). Usage:
#
#   bash scripts/run_widget_examples.sh [example ...]
#
# With no arguments every example below runs in order; explicit names run only
# those (scoped walkthrough). Every spawned example is torn down on all exit
# paths - normal completion, a failing example, Ctrl+C, SIGTERM/HUP - so an
# interrupted run cannot leave a resident example holding
# target/debug/examples/<name> and blocking the next link step (LNK1104
# "cannot open file"). The examples are launched as their own
# process (the binary is built first and started directly, instead of through
# `cargo run`), so teardown stops exactly the process this runner spawned.
# Diagnose leftovers on Windows with `scripts/check_stale_target_processes.ps1`
# (add -Kill to stop them); on WSL/Linux the equivalents are
# `pkill -f 'target/debug/examples'` / `fuser -k`.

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
  gui_todo_board
  gui_file_manager
  gui_batch_renamer
  gui_log_viewer
  gui_wysiwyg_editor
  gui_text_editor
  gui_controls_lab
  gui_preferences
  gui_wizard
  gui_calendar_planner
  gui_spreadsheet
  gui_csv_editor
  gui_folder_watcher
  gui_background_tasks
  gui_process_monitor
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

if [[ "${OSTYPE:-}" == linux* ]]; then
  feature="gtk-backend"
  if [[ -z "${GTK_THEME:-}" ]]; then
    export GTK_THEME="Adwaita"
  fi
elif [[ "${OSTYPE:-}" == msys* || "${OSTYPE:-}" == cygwin* || "${OSTYPE:-}" == win32* || "${OS:-}" == "Windows_NT" ]]; then
  feature="windows-backend"
elif [[ "${OSTYPE:-}" == darwin* ]]; then
  feature="cocoa-backend"
else
  echo "Unsupported OS for native widget examples."
  echo "Use 'cargo nextest run --profile ci' for headless Mock runs."
  exit 1
fi

# Cocoa and GTK have a Calendar mapping; leave it out of the default Win32
# sweep until the native control lands.
if (( $# == 0 )) && [[ "$feature" != "windows-backend" ]]; then
  examples+=(gui_widget_calendar)
fi

exe_suffix=""
case "${OSTYPE:-}" in
  msys* | cygwin* | win32*) exe_suffix=".exe" ;;
esac

# Honor an explicit cargo target dir (the WSL lanes use CARGO_TARGET_DIR).
if [[ -n "${CARGO_TARGET_DIR:-}" ]]; then
  target_dir="${CARGO_TARGET_DIR}"
else
  target_dir="target"
fi

# The example currently running. The binary is started directly (never through
# `cargo run`) so this PID is exactly the example process.
active_pid=""

# Escalating stop: INT, then TERM, then KILL.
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

# Runs on every exit path: normal end, failing example, Ctrl+C, SIGTERM/HUP.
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

for example in "${examples[@]}"; do
  echo "Building: cargo build --features ${feature} --example ${example}"
  cargo build --features "${feature}" --example "${example}"

  exe="${target_dir}/debug/examples/${example}${exe_suffix}"
  if [[ ! -x "${exe}" ]]; then
    echo "Example binary not found at ${exe} after the build." >&2
    exit 1
  fi

  echo "Running: ${exe}"
  "${exe}" &
  active_pid=$!

  set +e
  wait "${active_pid}"
  status=$?
  set -e
  active_pid=""

  if (( status != 0 )); then
    echo "Example ${example} exited with status ${status}." >&2
    exit "${status}"
  fi
done

echo "All native GUI examples completed."
