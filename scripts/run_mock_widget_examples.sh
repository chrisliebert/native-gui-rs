#!/usr/bin/env bash
set -euo pipefail

examples=(
  mock_widget_window
  mock_widget_container
  mock_widget_label
  mock_widget_button
  mock_widget_text_input
  mock_widget_text_area
  mock_widget_vulkan_canvas
  mock_widget_checkbox
  mock_widget_combo_box
  mock_widget_progress_bar
  mock_widget_data_list
  mock_widget_data_grid
)

for example in "${examples[@]}"; do
  echo "Running: cargo run --example ${example}"
  cargo run --example "${example}"
done

echo "All mock widget examples completed."
