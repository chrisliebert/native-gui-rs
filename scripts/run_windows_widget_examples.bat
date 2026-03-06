@echo off
setlocal enabledelayedexpansion

for %%E in (
  gui_widget_window
  gui_widget_container
  gui_widget_container_scroll
  gui_widget_label
  gui_widget_button
  gui_widget_text_input
  gui_widget_text_area
  gui_widget_vulkan_canvas
  gui_widget_checkbox
  gui_widget_combo_box
  gui_spin_control
  gui_widget_progress_bar
  gui_widget_data_list
  gui_widget_data_grid
  gui_widget_background_colors
  gui_calculator
) do (
  echo Running: cargo run --features windows-backend --example %%E
  cargo run --features windows-backend --example %%E
  if errorlevel 1 exit /b 1
)

echo All Windows widget examples completed.
