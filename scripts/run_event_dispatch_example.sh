#!/usr/bin/env bash
set -euo pipefail

if [[ "${OSTYPE:-}" == linux* ]]; then
  feature="gtk-backend"
  if [[ -z "${GTK_THEME:-}" ]]; then
    export GTK_THEME="Adwaita"
  fi
elif [[ "${OSTYPE:-}" == msys* || "${OSTYPE:-}" == cygwin* || "${OSTYPE:-}" == win32* || "${OS:-}" == "Windows_NT" ]]; then
  feature="windows-backend"
else
  echo "Unsupported OS for native event dispatch example."
  exit 1
fi

echo "Running: cargo run --features ${feature} --example gui_event_dispatch"
cargo run --features "${feature}" --example gui_event_dispatch
