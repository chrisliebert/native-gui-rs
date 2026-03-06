#!/usr/bin/env bash
set -euo pipefail

examples=(
  gui_multi_widget
  gui_widget_window
  gui_widget_container
  gui_widget_container_directions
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
  gui_menu_example
  gui_event_dispatch
  gui_calculator
)

if [[ "${OSTYPE:-}" == linux* ]]; then
  feature="gtk-backend"
  if [[ -z "${GTK_THEME:-}" ]]; then
    export GTK_THEME="Adwaita"
  fi
elif [[ "${OSTYPE:-}" == msys* || "${OSTYPE:-}" == cygwin* || "${OSTYPE:-}" == win32* || "${OS:-}" == "Windows_NT" ]]; then
  feature="windows-backend"
else
  echo "Unsupported OS for native widget examples."
  echo "Use run_mock_widget_examples.sh for headless/mock runs."
  exit 1
fi

for example in "${examples[@]}"; do
  echo "Running: cargo run --features ${feature} --example ${example}"
  cargo run --features "${feature}" --example "${example}"
done

echo "All native GUI examples completed."
