#!/usr/bin/env bash
set -euo pipefail

# Headless smoke runner for native gui_* examples (GTK backend, CI gtk cell).
# Runs each example under a per-example timeout; an app that runs an event
# loop until its window is closed will hit the timeout, so exit 124 counts
# as success. Any early non-zero exit is a failure.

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
  gui_widget_text_input
  gui_widget_text_area
  gui_widget_vulkan_canvas
  gui_widget_checkbox
  gui_widget_combo_box
  gui_spin_control
  gui_widget_progress_bar
  gui_widget_data_list
  gui_widget_data_grid
  gui_widget_toolbar
  gui_widget_background_colors
  gui_widget_theme
  gui_menu_example
  gui_event_dispatch
  gui_calculator
  gui_file_manager
  gui_wysiwyg_editor
  gui_notepad
  gui_controls_lab
  gui_preferences
  gui_wizard
  gui_calendar_planner
  gui_background_tasks
  gui_download_manager
  gui_socket_chat
  gui_taborder
  gui_keyboard
  gui_access
  gui_artprov
  gui_photo_gallery
  gui_paint
)

TIMEOUT_SECONDS="${TIMEOUT_SECONDS:-20}"
KILL_AFTER_SECONDS="${KILL_AFTER_SECONDS:-5}"

if [[ "${OSTYPE:-}" == linux* ]]; then
  feature="gtk-backend"
  if [[ -z "${GTK_THEME:-}" ]]; then
    export GTK_THEME="Adwaita"
  fi
else
  echo "This runner targets the Linux GTK backend (CI gtk cell)." >&2
  exit 1
fi

# Re-exec under Xvfb when no DISPLAY is available (CI).
if [[ -z "${DISPLAY:-}" && -z "${NGRS_HEADLESS_UNDER_XVFB:-}" ]]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    export NGRS_HEADLESS_UNDER_XVFB=1
    exec xvfb-run -a "$0"
  fi
  echo "No DISPLAY set and xvfb-run not found. Install xvfb or run with a display." >&2
  exit 1
fi

failures=0

for example in "${examples[@]}"; do
  echo "[run] ${example} (timeout ${TIMEOUT_SECONDS}s, kill-after ${KILL_AFTER_SECONDS}s)"
  set +e
  timeout --signal=INT --kill-after="${KILL_AFTER_SECONDS}s" "${TIMEOUT_SECONDS}s" \
    cargo run --features "${feature}" --example "${example}" >/dev/null 2>&1
  status=$?
  set -e

  case "${status}" in
    0)   echo "[pass] ${example} (clean exit)" ;;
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
