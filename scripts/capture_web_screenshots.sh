#!/usr/bin/env bash
# Automated Web (WASM / HTML5 DOM) screenshot capture for native-gui.
#
# Compiles crates/native-gui-web to wasm32-unknown-unknown, generates web bindings
# with wasm-bindgen, starts a local HTTP server, and captures browser screenshots
# of the Web showcase and widget demonstrations using headless Firefox.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/web"
WEB_DIR="${ROOT_DIR}/crates/native-gui-web/web"
PORT="8787"

mkdir -p "${OUTPUT_DIR}/demos"
mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"

echo "Building native-gui-web for wasm32-unknown-unknown..."
cargo build --target wasm32-unknown-unknown -p native-gui-web

WASM_BINDGEN_BIN="${HOME}/.cargo/bin/wasm-bindgen"
if ! command -v "${WASM_BINDGEN_BIN}" >/dev/null 2>&1; then
  if command -v wasm-bindgen >/dev/null 2>&1; then
    WASM_BINDGEN_BIN="wasm-bindgen"
  else
    echo "Error: wasm-bindgen CLI not found" >&2
    exit 1
  fi
fi

echo "Running wasm-bindgen..."
"${WASM_BINDGEN_BIN}" "${ROOT_DIR}/target/wasm32-unknown-unknown/debug/native_gui_web.wasm" \
  --out-dir "${WEB_DIR}/pkg" --target web

echo "Bundling wasm_base64.js for synchronous execution..."
python3 -c "import base64; data = open('${WEB_DIR}/pkg/native_gui_web_bg.wasm', 'rb').read(); b64 = base64.b64encode(data).decode('ascii'); open('${WEB_DIR}/wasm_base64.js', 'w').write(f'export const wasmBase64 = \"{b64}\";\n')"

# Start local web server
python3 -m http.server "${PORT}" --directory "${WEB_DIR}" >/dev/null 2>&1 &
SERVER_PID=$!
trap "kill -9 ${SERVER_PID} 2>/dev/null || true" EXIT

sleep 1

# List of widgets to capture
WIDGETS=(
  "gui_widget_button"
  "gui_widget_checkbox"
  "gui_widget_radio_button"
  "gui_widget_label"
  "gui_widget_link_label"
  "gui_widget_text_input"
  "gui_widget_text_area"
  "gui_widget_slider"
  "gui_widget_progress_bar"
  "gui_widget_separator"
  "gui_widget_group_box"
  "gui_widget_combo_box"
  "gui_widget_list_view"
  "gui_widget_tabs"
  "gui_widget_split_pane"
  "gui_widget_container"
  "gui_widget_window"
)

echo "Capturing Multi-Widget Web Showcase..."
firefox --headless --window-size=1200,900 \
  --screenshot="${OUTPUT_DIR}/demos/gui_multi_widget.png" \
  "http://127.0.0.1:${PORT}/index.html?example=gui_multi_widget"

# Also link / copy to widgets/gui_multi_widget.png for widget matrix coverage
cp "${OUTPUT_DIR}/demos/gui_multi_widget.png" "${OUTPUT_DIR}/widgets/gui_multi_widget.png"

for w in "${WIDGETS[@]}"; do
  echo "Capturing ${w}..."
  firefox --headless --window-size=800,600 \
    --screenshot="${OUTPUT_DIR}/widgets/${w}.png" \
    "http://127.0.0.1:${PORT}/index.html?mode=bare&example=${w}"
done

echo "Web screenshot capture complete: $(ls "${OUTPUT_DIR}/widgets" | wc -l) widget(s) and $(ls "${OUTPUT_DIR}/demos" | wc -l) demo(s) captured."
