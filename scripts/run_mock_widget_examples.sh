#!/usr/bin/env bash
set -euo pipefail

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
  mock_widget_link_label
  mock_widget_list_view
  mock_widget_tree_view
  mock_widget_split_pane
  mock_widget_text_input
  mock_widget_text_area
  mock_widget_vulkan_canvas
  mock_widget_checkbox
  mock_widget_combo_box
  mock_widget_alert_dialog
  mock_widget_progress_bar
  mock_widget_data_list
  mock_widget_data_grid
  mock_widget_toolbar
  mock_widget_background_colors
  mock_widget_container_directions
  mock_widget_container_scroll
  mock_widget_file_chooser_dialog
  mock_widget_theme
  mock_todo_board
  mock_file_manager
  mock_notepad
  mock_calculator
  mock_wysiwyg_editor
  mock_controls_lab
  mock_preferences
  mock_wizard
  mock_calendar_planner
  mock_spreadsheet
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
  mock_paint
  mock_artprov
  mock_photo_gallery
)

for example in "${examples[@]}"; do
  echo "Running: cargo run --example ${example}"
  cargo run --example "${example}"
done

echo "All mock widget examples completed."
