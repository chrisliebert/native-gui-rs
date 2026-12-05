#!/usr/bin/env bash
set -euo pipefail

# Work from the repo root so the example binary path (and the examples' own
# relative asset paths) resolve the same way the documented invocation does.
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Headless walkthrough runner for the mock_* examples. Usage:
#
#   bash scripts/run_mock_widget_examples.sh [example ...]
#
# With no arguments every example below runs in order; explicit names run only
# those. Every spawned example is torn down on all exit paths - normal
# completion, a failing example, Ctrl+C, SIGTERM/HUP - so an interrupted run
# cannot leave a resident walkthrough holding its binary. The
# examples are launched as their own process (built first, then started
# directly instead of through `cargo run`), so teardown stops exactly the
# process this runner spawned.

examples=(
  mock_widget_window
  mock_widget_container
  mock_widget_label
  mock_widget_button
  mock_widget_radio_button
  mock_widget_slider
  mock_widget_spin_box
  mock_widget_separator
  mock_widget_group_box
  mock_widget_tabs
  mock_widget_image
  mock_widget_date_picker
  mock_widget_calendar
  mock_widget_link_label
  mock_widget_list_view
  mock_widget_tree_view
  mock_widget_split_pane
  mock_widget_text_input
  mock_widget_text_area
  mock_widget_vulkan_canvas
  mock_widget_metal_canvas
  mock_widget_checkbox
  mock_widget_combo_box
  mock_widget_multi_select
  mock_widget_alert_dialog
  mock_widget_color_dialog
  mock_widget_font_dialog
  mock_widget_progress_bar
  mock_widget_rich_text
  mock_widget_canvas
  mock_widget_property_grid
  mock_widget_styled_text
  mock_widget_webview
  mock_widget_data_list
  mock_widget_data_grid
  mock_widget_toolbar
  mock_widget_background_colors
  mock_widget_container_directions
  mock_widget_container_scroll
  mock_widget_file_chooser_dialog
  mock_widget_theme
  mock_multi_select_dropdown
  mock_dialog_confirm
  mock_form_validation
  mock_multi_state_tabs
  mock_todo_board
  mock_file_manager
  mock_text_editor
  mock_calculator
  mock_wysiwyg_editor
  mock_controls_lab
  mock_preferences
  mock_wizard
  mock_calendar_planner
  mock_spreadsheet
  mock_csv_editor
  mock_batch_renamer
  mock_log_viewer
  mock_folder_watcher
  mock_background_tasks
  mock_process_monitor
  mock_download_manager
  mock_socket_chat
  mock_ui_macro
  mock_i18n
  mock_taborder
  mock_keyboard
  mock_access
  mock_drawing_board
  mock_artprov
  mock_photo_gallery
  mock_example_browser
  mock_markdown_editor
  mock_http_inspector
  mock_job_runner
  mock_sqlite_explorer
  mock_dialog_confirm
  mock_form_validation
  mock_multi_state_tabs
)

# Optional scoped run: explicit example names replace the full list.
if (( $# > 0 )); then
  examples=("$@")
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
  # The WebView walkthrough needs the opt-in `webview` feature.
  features=()
  if [[ "${example}" == "mock_widget_webview" ]]; then
    features=(--features webview)
  fi
  echo "Building: cargo build ${features[*]+${features[*]} }--example ${example}"
  cargo build ${features[@]+"${features[@]}"} --example "${example}"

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

echo "All mock widget examples completed."
