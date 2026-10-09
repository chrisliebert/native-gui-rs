#!/usr/bin/env bash
# Focused capture-profile regression tests, without GTK or canonical writes.
set -euo pipefail
ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
test_dir="$(mktemp -d /tmp/native-gui-capture-test.XXXXXXXX)"
trap 'rm -rf -- "${test_dir}"' EXIT
mkdir -p "${test_dir}/bin" "${test_dir}/target/debug/examples" "${test_dir}/operator"
export CAPTURE_TEST_DIR="${test_dir}"
export CARGO_TARGET_DIR="${test_dir}/target"
export HOME="${test_dir}/operator"
export XDG_CONFIG_HOME="${HOME}/config" XDG_DATA_HOME="${HOME}/data"
export XDG_CACHE_HOME="${HOME}/cache" XDG_STATE_HOME="${HOME}/state"
export NATIVE_GUI_SCREENSHOT_UNDER_XVFB=1 DISPLAY=:999
export NATIVE_GUI_FILE_MANAGER_FOLDER="${HOME}" NATIVE_GUI_GALLERY_FOLDER="${HOME}"
export NATIVE_GUI_BATCH_RENAMER_FOLDER="${HOME}"
printf 'operator data must not be used\n' >"${HOME}/private.txt"

cat >"${test_dir}/bin/cargo" <<'EOF'
#!/usr/bin/env bash
exit 0
EOF
cat >"${test_dir}/bin/xdotool" <<'EOF'
#!/usr/bin/env bash
case "$1" in
  search)
    /bin/sleep 0.1
    [[ "${CAPTURE_TEST_MODE:-}" != failure ]] && echo 42
    ;;
  getwindowgeometry) printf 'X=0\nY=0\nWIDTH=960\nHEIGHT=600\n' ;;
esac
EOF
cat >"${test_dir}/bin/import" <<'EOF'
#!/usr/bin/env bash
if [[ "${CAPTURE_TEST_MODE:-}" == signal ]]; then
  kill -TERM "${PPID}"
else
  printf 'scratch capture\n' >"${@: -1}"
fi
EOF
cat >"${test_dir}/bin/python3" <<'EOF'
#!/usr/bin/env bash
touch "${CAPTURE_TEST_DIR}/unexpected-generator"
echo "Scratch capture attempted canonical generation" >&2
exit 1
EOF
cp "${test_dir}/bin/python3" "${test_dir}/bin/python"
cat >"${test_dir}/target/debug/examples/gui_file_manager" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
profile="${HOME%/home}"
[[ "${profile}" == /tmp/native-gui-linux-capture.* ]]
[[ "${XDG_CONFIG_HOME}" == "${profile}/config" ]]
[[ "${XDG_DATA_HOME}" == "${profile}/data" ]]
[[ "${XDG_CACHE_HOME}" == "${profile}/cache" ]]
[[ "${XDG_STATE_HOME}" == "${profile}/state" ]]
[[ "${XDG_RUNTIME_DIR}" == "${profile}/runtime" ]]
[[ "${GSETTINGS_BACKEND}" == memory ]]
[[ ! -e "${HOME}/private.txt" ]]
[[ "$(stat -c %a "${profile}")" == 700 ]]
[[ "$(stat -c %a "${XDG_RUNTIME_DIR}")" == 700 ]]
case "$(basename "$0")" in
  gui_file_manager)
    [[ "${NATIVE_GUI_FILE_MANAGER_FOLDER}" == "${HOME}" ]]
    [[ -f "${HOME}/Documents/Notes.txt" && -f "${HOME}/Projects/Tasks.csv" ]]
    [[ "$(stat -c %Y "${HOME}/Readme.txt")" == "$(date -d '2024-01-01 00:00:00' +%s)" ]]
    ;;
  gui_todo_board)
    [[ ! -e "${XDG_DATA_HOME}/native-gui/todo-board/kanban_tasks.json" ]]
    ;;
  gui_batch_renamer)
    [[ "${NATIVE_GUI_BATCH_RENAMER_FOLDER}" == "${profile}/rename-fixture" ]]
    [[ -f "${NATIVE_GUI_BATCH_RENAMER_FOLDER}/invoice.txt" ]]
    [[ -f "${NATIVE_GUI_BATCH_RENAMER_FOLDER}/photo.txt" ]]
    [[ -f "${NATIVE_GUI_BATCH_RENAMER_FOLDER}/report.txt" ]]
    [[ ! -e "${NATIVE_GUI_BATCH_RENAMER_FOLDER}/private.txt" ]]
    ;;
esac
printf '%s\n' "${profile}" >>"${CAPTURE_TEST_DIR}/profiles"
if [[ "${CAPTURE_TEST_MODE:-}" == failure ]]; then exit 1; fi
if [[ "${CAPTURE_TEST_MODE:-}" == preview_missing ]]; then exec /bin/sleep 1; fi
exec /bin/sleep 30
EOF
cp "${test_dir}/target/debug/examples/gui_file_manager" \
  "${test_dir}/target/debug/examples/gui_todo_board"
cp "${test_dir}/target/debug/examples/gui_file_manager" \
  "${test_dir}/target/debug/examples/gui_event_dispatch"
cp "${test_dir}/target/debug/examples/gui_file_manager" \
  "${test_dir}/target/debug/examples/gui_batch_renamer"
cp "${test_dir}/target/debug/examples/gui_file_manager" \
  "${test_dir}/target/debug/examples/gui_wysiwyg_editor"
chmod +x "${test_dir}/bin/"* "${test_dir}/target/debug/examples/"*
export PATH="${test_dir}/bin:${PATH}"

assert_cleaned() {
  while IFS= read -r profile; do
    [[ ! -e "${profile}" ]] || { echo "Leaked capture profile: ${profile}" >&2; exit 1; }
  done <"${test_dir}/profiles"
}

bash "${ROOT_DIR}/scripts/capture_linux_screenshots.sh" \
  --example gui_file_manager gui_todo_board gui_event_dispatch gui_batch_renamer --delay 0 --output-dir "${test_dir}/success"
[[ "$(sort -u "${test_dir}/profiles" | wc -l)" == 4 ]]
[[ -f "${test_dir}/success/apps/gui_file_manager.png" ]]
[[ -f "${test_dir}/success/apps/gui_todo_board.png" ]]
[[ -f "${test_dir}/success/logs/gui_todo_board.log" ]]
[[ -f "${test_dir}/success/widgets/gui_event_dispatch.png" ]]
[[ -f "${test_dir}/success/apps/gui_batch_renamer.png" ]]
assert_cleaned

export CAPTURE_TEST_MODE=preview_missing
if bash "${ROOT_DIR}/scripts/capture_linux_screenshots.sh" \
  --example gui_wysiwyg_editor --preview --delay 0 --output-dir "${test_dir}/preview-missing"; then
  echo "Expected requested preview failure to fail the capture batch" >&2
  exit 1
fi
[[ -f "${test_dir}/preview-missing/apps/gui_wysiwyg_editor.png" ]]
[[ ! -f "${test_dir}/preview-missing/apps/gui_wysiwyg_editor_preview.png" ]]
assert_cleaned

export CAPTURE_TEST_MODE=failure
if bash "${ROOT_DIR}/scripts/capture_linux_screenshots.sh" \
  --example gui_todo_board --delay 0 --output-dir "${test_dir}/failure"; then
  echo "Expected failed application launch" >&2
  exit 1
fi
assert_cleaned

export CAPTURE_TEST_MODE=signal
status=0
bash "${ROOT_DIR}/scripts/capture_linux_screenshots.sh" \
  --example gui_todo_board --delay 0 --output-dir "${test_dir}/signal" || status=$?
[[ "${status}" == 143 ]]
assert_cleaned
[[ "$(cat "${HOME}/private.txt")" == 'operator data must not be used' ]]
[[ ! -e "${test_dir}/unexpected-generator" ]]
echo "PASS: fresh HOME/XDG per run, synthetic fixtures, scratch outputs, failure/signal cleanup"
