#!/usr/bin/env bash
set -euo pipefail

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
  gui_todo_board
  gui_file_manager
  gui_wysiwyg_editor
  gui_notepad
  gui_controls_lab
  gui_preferences
  gui_wizard
  gui_calendar_planner
  gui_spreadsheet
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
  gui_paint
)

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

for example in "${examples[@]}"; do
  echo "Running: cargo run --features ${feature} --example ${example}"
  cargo run --features "${feature}" --example "${example}"
done

echo "All native GUI examples completed."
