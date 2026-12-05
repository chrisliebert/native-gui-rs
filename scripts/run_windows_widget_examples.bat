@echo off
setlocal enabledelayedexpansion

for %%E in (
  gui_widget_window
  gui_widget_container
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
  gui_widget_background_colors
  gui_widget_theme
  gui_multi_select_dropdown
  gui_calculator
  gui_text_editor
  gui_controls_lab
  gui_preferences
  gui_wizard
  gui_calendar_planner
  gui_csv_editor
  gui_background_tasks
  gui_taborder
  gui_keyboard
  gui_access
  gui_artprov
  gui_photo_gallery
  gui_example_browser
  gui_drawing_board
) do (
  echo Running: cargo run --features windows-backend --example %%E
  cargo run --features windows-backend --example %%E
  if errorlevel 1 exit /b 1
)

echo All Windows widget examples completed.
