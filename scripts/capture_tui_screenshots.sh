#!/usr/bin/env bash
# Automated TUI (headless cell-grid) screenshot capture for native-gui.
#
# Contract: docs/design/tui-and-wasm-screenshot-contract.md (tui lane).
#
# The capture list is driven by docs/screenshots/manifest.json: every
# application, demo, and widget entry whose TUI cell is not `unsupported` is
# handed to the B-1188 headless runner. The runner spawns the real example
# binary built with `--features tui-backend`, waits for the example's
# `NATIVE_GUI_CAPTURE_READY <id> 80x24` line, rasterizes the settled 80x24 cell
# grid at 8x16 px per cell (640x384), writes the PNG, and prints exactly one
# `NATIVE_GUI_CAPTURE_WRITTEN <id> <path> 640x384` line. This script validates
# that completion line, the exit status, clean stderr, and the PNG itself; it
# never re-implements the runner or the PNG encoder.
#
# Runs are serialized with target/screenshot-capture.lock: a run that cannot
# take the lock exits 75 without writing anything. Captures default to
# docs/screenshots/tui; B-1196/B-1197/B-1198 own the committed assets, so a
# validation run should use --output-dir target/... instead.
set -euo pipefail

if (( BASH_VERSINFO[0] < 4 || (BASH_VERSINFO[0] == 4 && BASH_VERSINFO[1] < 4) )); then
  if [[ -x "/opt/homebrew/bin/bash" ]]; then
    exec "/opt/homebrew/bin/bash" "$0" "$@"
  elif [[ -x "/usr/local/bin/bash" ]]; then
    exec "/usr/local/bin/bash" "$0" "$@"
  else
    echo "Error: bash 4.4 or newer is required (found ${BASH_VERSION})." >&2
    exit 1
  fi
fi

# Ensure Homebrew, node/fnm, and cargo binaries are on PATH
for p in /opt/homebrew/bin /usr/local/bin "$HOME/.local/share/fnm/current/bin" "$HOME/.cargo/bin"; do
  if [[ -d "$p" && ":$PATH:" != *":$p:"* ]]; then
    export PATH="$p:$PATH"
  fi
done
if ! command -v python3 >/dev/null 2>&1; then
  echo "Error: python3 is required to read the manifest and validate PNG output." >&2
  exit 1
fi

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${ROOT_DIR}/docs/screenshots/manifest.json"
CANONICAL_OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/tui"
OUTPUT_DIR="${CANONICAL_OUTPUT_DIR}"
LOCK_FILE="${ROOT_DIR}/target/screenshot-capture.lock"
# The runner resolves target/debug/examples relative to its own cwd; pin the
# directory so the script works from any directory and honors CARGO_TARGET_DIR.
EXAMPLE_DIR="${NATIVE_GUI_TUI_EXAMPLE_DIR:-${CARGO_TARGET_DIR:-${ROOT_DIR}/target}/debug/examples}"

# Contract §4: fixed viewport, never varied per category or example. The
# runner's embedded font is 8x16 px per cell, so 80x24 cells is 640x384 px.
CELL_COLS=80
CELL_ROWS=24
VIEWPORT_WIDTH=$((CELL_COLS * 8))
VIEWPORT_HEIGHT=$((CELL_ROWS * 16))
VIEWPORT_TAG="${VIEWPORT_WIDTH}x${VIEWPORT_HEIGHT}"
# Contract §7 / item B-1190: a capture must be a real, non-empty PNG; the
# signature + IHDR + IDAT checks below carry the rest of the floor.
MIN_PNG_BYTES=100
SETTLE_TIMEOUT_MS="${NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS:-15000}"
AUTOCLOSE_MS="${NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS:-2000}"

DRY_RUN=0
SKIP_BUILD=0
GENERATE_GALLERY=1
declare -a CATEGORY_FILTERS=()
declare -a EXAMPLE_FILTERS=()
declare -a ALL_IDS=()
declare -a ALL_CATS=()
declare -a ALL_TUI_STATUS=()
declare -a SELECTED_IDS=()
declare -a SELECTED_CATS=()
declare -a SKIPPED_IDS=()

usage() {
  cat <<'EOF'
Usage: scripts/capture_tui_screenshots.sh [options]

Captures every TUI screenshot entry declared in
docs/screenshots/manifest.json at the contract viewport of 80x24 cells
(rasterized by the headless runner to 640x384 px).

Options:
  --category <all|application|demo|widget>  Capture one manifest category
                                             (aliases: apps, demos, widgets;
                                             repeatable; default: all)
  --example <id> [id ...]                    Capture specific manifest ids
                                             (repeatable; every id is validated
                                             against the manifest and category)
  --output-dir <path>                        Write captures below <path> instead
                                             of docs/screenshots/tui (scratch
                                             runs never regenerate the gallery)
  --dry-run                                  Print the selected manifest ids and
                                             exit without building or capturing
  --skip-build                               Use the existing example binaries
                                             in NATIVE_GUI_TUI_EXAMPLE_DIR
                                             (default target/debug/examples)
                                             instead of building them with
                                             `--features tui-backend`
  --no-gallery                               Do not run
                                             scripts/update_screenshot_gallery.py
                                             after a canonical capture run
  -h, --help                                 Show this help

Output paths (canonical):
  application -> docs/screenshots/tui/apps/<id>.png
  demo        -> docs/screenshots/tui/demos/<id>.png
  widget      -> docs/screenshots/tui/widgets/<id>.png

Manifest entries whose TUI status is `unsupported` are skipped: the contract
(§8.4) gives them no PNG. Every other entry is captured, including cells that
are still `in-development` (those are the cells a capture promotes).

Capture runs are serialized by an exclusive flock on
target/screenshot-capture.lock. A run that cannot take the lock exits 75.
The runner settles on `NATIVE_GUI_CAPTURE_READY` from the real example; a
fixed sleep is never used as a substitute. Settle timeout:
NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS (default 15000).

Requires: cargo, flock (util-linux), timeout (coreutils), and python3.
NATIVE_GUI_CAPTURE_KEEP_TMP=1 keeps the per-id logs under /tmp.
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --category)
      if [[ $# -lt 2 ]]; then
        echo "--category needs a value" >&2
        usage >&2
        exit 1
      fi
      CATEGORY_FILTERS+=("$2")
      shift 2
      ;;
    --example)
      shift
      added=0
      # Names may follow one flag (`--example a b c`) or repeat
      # (`--example a --example b`); the next option ends the list.
      while [[ $# -gt 0 && "$1" != -* ]]; do
        EXAMPLE_FILTERS+=("$1")
        added=$((added + 1))
        shift
      done
      if [[ "${added}" -eq 0 ]]; then
        echo "--example needs at least one example id" >&2
        usage >&2
        exit 1
      fi
      ;;
    --output-dir)
      if [[ $# -lt 2 ]]; then
        echo "--output-dir needs a path" >&2
        usage >&2
        exit 1
      fi
      OUTPUT_DIR="$2"
      shift 2
      ;;
    --dry-run)
      DRY_RUN=1
      shift
      ;;
    --skip-build)
      SKIP_BUILD=1
      shift
      ;;
    --no-gallery)
      GENERATE_GALLERY=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Unknown argument: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if ! [[ "${SETTLE_TIMEOUT_MS}" =~ ^[0-9]+$ ]] || [[ "${SETTLE_TIMEOUT_MS}" -lt 1000 ]]; then
  echo "Error: NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS must be an integer >= 1000 (got '${SETTLE_TIMEOUT_MS}')." >&2
  exit 1
fi
if ! [[ "${AUTOCLOSE_MS}" =~ ^[0-9]+$ ]] || [[ "${AUTOCLOSE_MS}" -lt 100 ]]; then
  echo "Error: NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS must be an integer >= 100 (got '${AUTOCLOSE_MS}')." >&2
  exit 1
fi

# Map the requested categories to manifest category ids. "all" expands to every
# category the manifest can contain.
declare -a WANT_CATS=()
if [[ "${#CATEGORY_FILTERS[@]}" -eq 0 ]]; then
  WANT_CATS=("application" "demo" "widget")
else
  for requested in "${CATEGORY_FILTERS[@]}"; do
    case "${requested}" in
      all)
        WANT_CATS+=("application" "demo" "widget")
        ;;
      application|apps)
        WANT_CATS+=("application")
        ;;
      demo|demos)
        WANT_CATS+=("demo")
        ;;
      widget|widgets)
        WANT_CATS+=("widget")
        ;;
      *)
        echo "Unknown --category '${requested}' (expected all, application, demo, or widget)." >&2
        exit 1
        ;;
    esac
  done
fi

# Deduplicate categories while preserving order.
declare -A SEEN_CAT=()
declare -a DEDUPED_CATS=()
for requested in "${WANT_CATS[@]}"; do
  if [[ -z "${SEEN_CAT[${requested}]:-}" ]]; then
    SEEN_CAT["${requested}"]=1
    DEDUPED_CATS+=("${requested}")
  fi
done
WANT_CATS=("${DEDUPED_CATS[@]}")

normalize_path() {
  python3 - "$1" <<'PY'
import os
import sys
print(os.path.abspath(sys.argv[1]))
PY
}

OUTPUT_DIR="$(normalize_path "${OUTPUT_DIR}")"
CANONICAL_OUTPUT_DIR="$(normalize_path "${CANONICAL_OUTPUT_DIR}")"
EXAMPLE_DIR="$(normalize_path "${EXAMPLE_DIR}")"

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/native-gui-tui-capture.XXXXXX")"
KEEP_TMP="${NATIVE_GUI_CAPTURE_KEEP_TMP:-0}"
CURRENT_OUTPUT=""

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  # Contract §5.3: never leave a partial frame for an interrupted id behind.
  if [[ -n "${CURRENT_OUTPUT}" ]]; then
    rm -f -- "${CURRENT_OUTPUT}" 2>/dev/null || true
  fi
  if [[ "${KEEP_TMP}" == "1" ]]; then
    echo "Kept capture temp directory: ${TMP_DIR}" >&2
  else
    rm -rf "${TMP_DIR}"
  fi
  exit "${status}"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Manifest-driven inventory. The manifest is generated output, so this script
# never hard-codes example names and never edits the manifest.
if [[ ! -f "${MANIFEST}" ]]; then
  echo "Error: manifest not found: ${MANIFEST}" >&2
  exit 1
fi
python3 - "${MANIFEST}" >"${TMP_DIR}/manifest.tsv" <<'PY'
import json
import re
import sys

path = sys.argv[1]
try:
    with open(path, encoding="utf-8") as handle:
        data = json.load(handle)
except Exception as exc:  # noqa: BLE001 - surface the real manifest error
    print(f"ERROR: cannot read {path}: {exc}", file=sys.stderr)
    sys.exit(2)

entries = data.get("entries")
if not isinstance(entries, list) or not entries:
    print(f"ERROR: {path} has no entries[]", file=sys.stderr)
    sys.exit(2)

seen = set()
for entry in entries:
    example_id = entry.get("id")
    category = entry.get("category")
    if not isinstance(example_id, str) or not re.fullmatch(r"[a-z0-9_]+", example_id):
        print(f"ERROR: invalid manifest id {example_id!r}", file=sys.stderr)
        sys.exit(2)
    if category not in ("application", "demo", "widget"):
        print(f"ERROR: unknown category {category!r} for {example_id}", file=sys.stderr)
        sys.exit(2)
    if example_id in seen:
        print(f"ERROR: duplicate manifest id {example_id}", file=sys.stderr)
        sys.exit(2)
    seen.add(example_id)
    platforms = entry.get("platforms")
    tui = platforms.get("tui") if isinstance(platforms, dict) else None
    status = tui.get("status") if isinstance(tui, dict) else None
    if not isinstance(status, str) or not status:
        status = "in-development"
    print(f"{category}\t{example_id}\t{status}")
PY

while IFS=$'\t' read -r category example_id tui_status; do
  [[ -n "${category}" ]] || continue
  ALL_CATS+=("${category}")
  ALL_IDS+=("${example_id}")
  ALL_TUI_STATUS+=("${tui_status}")
done <"${TMP_DIR}/manifest.tsv"

if [[ "${#ALL_IDS[@]}" -eq 0 ]]; then
  echo "Error: manifest ${MANIFEST} did not yield any capture entries." >&2
  exit 1
fi

declare -A MANIFEST_CAT=()
declare -A MANIFEST_TUI_STATUS=()
for index in "${!ALL_IDS[@]}"; do
  MANIFEST_CAT["${ALL_IDS[${index}]}"]="${ALL_CATS[${index}]}"
  MANIFEST_TUI_STATUS["${ALL_IDS[${index}]}"]="${ALL_TUI_STATUS[${index}]}"
done

category_selected() {
  local candidate
  for candidate in "${WANT_CATS[@]}"; do
    if [[ "${candidate}" == "$1" ]]; then
      return 0
    fi
  done
  return 1
}

# Contract §8.4: an unsupported capability has no PNG, so it is never captured
# or invented. Everything else (including `in-development`) is capturable.
tui_status_capturable() {
  [[ "$1" != "unsupported" ]]
}

# Validate explicit --example ids before taking the lock or writing anything.
for example_id in "${EXAMPLE_FILTERS[@]}"; do
  if [[ -z "${MANIFEST_CAT[${example_id}]:-}" ]]; then
    echo "Unknown --example '${example_id}': not present in docs/screenshots/manifest.json." >&2
    exit 1
  fi
  if ! category_selected "${MANIFEST_CAT[${example_id}]}"; then
    echo "--example '${example_id}' is category '${MANIFEST_CAT[${example_id}]}', which is not selected by --category." >&2
    exit 1
  fi
  if ! tui_status_capturable "${MANIFEST_TUI_STATUS[${example_id}]}"; then
    echo "--example '${example_id}' is 'unsupported' on the TUI lane; contract §8.4 gives it no PNG." >&2
    exit 1
  fi
done

declare -A EXAMPLE_WANTED=()
for example_id in "${EXAMPLE_FILTERS[@]}"; do
  EXAMPLE_WANTED["${example_id}"]=1
done

# Preserve manifest order; that is the only inventory order the generator sees.
for index in "${!ALL_IDS[@]}"; do
  example_id="${ALL_IDS[${index}]}"
  category="${ALL_CATS[${index}]}"
  if ! category_selected "${category}"; then
    continue
  fi
  if [[ "${#EXAMPLE_FILTERS[@]}" -gt 0 && -z "${EXAMPLE_WANTED[${example_id}]:-}" ]]; then
    continue
  fi
  if ! tui_status_capturable "${ALL_TUI_STATUS[${index}]}"; then
    SKIPPED_IDS+=("${example_id}")
    continue
  fi
  SELECTED_IDS+=("${example_id}")
  SELECTED_CATS+=("${category}")
done

if [[ "${#SELECTED_IDS[@]}" -eq 0 ]]; then
  echo "Error: no manifest entries matched the requested category/example filters." >&2
  exit 1
fi

category_dir() {
  case "$1" in
    application) echo "apps" ;;
    demo) echo "demos" ;;
    widget) echo "widgets" ;;
    *)
      echo "Error: unsupported manifest category '$1'." >&2
      return 1
      ;;
  esac
}

# Contract §6: one global capture at a time. The lock is acquired before the
# build, the runner, or any write below docs/screenshots/. A non-blocking
# failure exits 75 and never queues.
if ! command -v flock >/dev/null 2>&1; then
  echo "Error: flock is required for capture serialization (install util-linux)." >&2
  exit 1
fi
mkdir -p "${ROOT_DIR}/target"
exec 9>>"${LOCK_FILE}"
if ! flock -n 9; then
  owner="$(head -n 1 "${LOCK_FILE}" 2>/dev/null | tr -d '[:space:]' || true)"
  if [[ -n "${owner}" ]]; then
    echo "Another screenshot capture is already running (pid ${owner}); refusing to start (exit 75)." >&2
  else
    echo "Another screenshot capture is already running; refusing to start (exit 75)." >&2
  fi
  exit 75
fi
printf '%s\n' "$$" >"${LOCK_FILE}"

if [[ "${#SKIPPED_IDS[@]}" -gt 0 ]]; then
  echo "Skipping ${#SKIPPED_IDS[@]} manifest entr(y/ies) marked unsupported on the TUI lane: ${SKIPPED_IDS[*]}"
fi

if [[ "${DRY_RUN}" -eq 1 ]]; then
  echo "Dry run: ${#SELECTED_IDS[@]} of ${#ALL_IDS[@]} manifest entries selected (${WANT_CATS[*]})."
  for index in "${!SELECTED_IDS[@]}"; do
    example_id="${SELECTED_IDS[${index}]}"
    category="${SELECTED_CATS[${index}]}"
    printf '  %-11s %s -> %s/%s/%s.png\n' \
      "${category}" "${example_id}" "${OUTPUT_DIR}" "$(category_dir "${category}")" "${example_id}"
  done
  exit 0
fi

for tool in cargo timeout; do
  if ! command -v "${tool}" >/dev/null 2>&1; then
    echo "Error: required tool '${tool}' was not found on PATH." >&2
    exit 1
  fi
done

# Build once for the whole run. The examples select the TUI backend through
# `--features tui-backend`; the runner then spawns the matching binaries.
if [[ "${SKIP_BUILD}" -eq 1 ]]; then
  echo "Skipping the example build (--skip-build); using ${EXAMPLE_DIR}."
else
  echo "Building native-gui-examples with --features tui-backend..."
  cargo build --manifest-path "${ROOT_DIR}/Cargo.toml" \
    -p native-gui-examples --examples --features tui-backend
fi

MISSING_BINARIES=0
for index in "${!SELECTED_IDS[@]}"; do
  example_id="${SELECTED_IDS[${index}]}"
  if [[ ! -f "${EXAMPLE_DIR}/${example_id}" ]]; then
    echo "Error: example binary missing: ${EXAMPLE_DIR}/${example_id}" >&2
    MISSING_BINARIES=$((MISSING_BINARIES + 1))
  fi
done
if [[ "${MISSING_BINARIES}" -gt 0 ]]; then
  echo "Error: ${MISSING_BINARIES} selected example binary/binaries are missing; build without --skip-build or set NATIVE_GUI_TUI_EXAMPLE_DIR." >&2
  exit 1
fi

# Prebuild the runner so each `cargo run` is a quiet, no-op build and the only
# stderr in a capture attempt is the runner's own (the contract treats any
# stderr line as a failed capture).
echo "Building the headless TUI capture runner..."
cargo build --quiet --manifest-path "${ROOT_DIR}/Cargo.toml" \
  -p native-gui-tui --bin tui_capture

mkdir -p "${OUTPUT_DIR}/apps" "${OUTPUT_DIR}/demos" "${OUTPUT_DIR}/widgets"

# Validate the captured PNG: signature, IHDR shape/dimensions, at least one
# non-empty IDAT, and a non-trivial byte size. The runner performs its own
# validation; this is the capture script's independent floor so a truncated or
# wrong-size file can never be mistaken for evidence.
validate_png() {
  python3 - "$1" "${VIEWPORT_WIDTH}" "${VIEWPORT_HEIGHT}" "${MIN_PNG_BYTES}" <<'PY'
import struct
import sys

path, expected_width, expected_height, minimum = sys.argv[1:5]
expected_width = int(expected_width)
expected_height = int(expected_height)
minimum = int(minimum)

try:
    with open(path, "rb") as handle:
        data = handle.read()
except OSError as exc:
    print(f"cannot read capture: {exc}", file=sys.stderr)
    sys.exit(1)

if len(data) < minimum:
    print(f"capture is {len(data)} bytes, below the {minimum}-byte floor", file=sys.stderr)
    sys.exit(1)
if data[:8] != b"\x89PNG\r\n\x1a\n":
    print("capture is not a PNG (bad signature)", file=sys.stderr)
    sys.exit(1)
if len(data) < 33 or data[12:16] != b"IHDR":
    print("capture PNG does not start with an IHDR chunk", file=sys.stderr)
    sys.exit(1)

width, height = struct.unpack(">II", data[16:24])
if (width, height) != (expected_width, expected_height):
    print(
        f"capture PNG is {width}x{height}, expected {expected_width}x{expected_height}",
        file=sys.stderr,
    )
    sys.exit(1)
if data[24] != 8 or data[25] != 6:
    print(
        f"capture PNG is not RGBA8 (bit depth {data[24]}, color type {data[25]})",
        file=sys.stderr,
    )
    sys.exit(1)

position = 8
saw_idat = False
while position + 8 <= len(data):
    length = struct.unpack(">I", data[position : position + 4])[0]
    chunk_type = data[position + 4 : position + 8]
    payload_start = position + 8
    payload_end = payload_start + length
    if payload_end + 4 > len(data):
        print(f"capture PNG is truncated in chunk {chunk_type!r}", file=sys.stderr)
        sys.exit(1)
    if chunk_type == b"IDAT" and length > 0:
        saw_idat = True
    position = payload_end + 4
    if chunk_type == b"IEND":
        break

if not saw_idat:
    print("capture PNG has no non-empty IDAT chunk", file=sys.stderr)
    sys.exit(1)
PY
}

# Bounded wall clock around each cargo run. The runner enforces the settle
# timeout itself; this only guards against a runner that never returns.
TUI_CAPTURE_TIMEOUT_MS="${NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS:-${SETTLE_TIMEOUT_MS}}"
if ! [[ "${TUI_CAPTURE_TIMEOUT_MS}" =~ ^[0-9]+$ ]] || [[ "${TUI_CAPTURE_TIMEOUT_MS}" -lt 1000 ]]; then
  echo "Error: NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS must be an integer >= 1000 (got '${TUI_CAPTURE_TIMEOUT_MS}')." >&2
  exit 1
fi
WALL_TIMEOUT_S=$(( (TUI_CAPTURE_TIMEOUT_MS + 999) / 1000 + 60 ))

CAPTURED=0
FAILED=0
declare -a FAILURE_LINES=()

for index in "${!SELECTED_IDS[@]}"; do
  example_id="${SELECTED_IDS[${index}]}"
  category="${SELECTED_CATS[${index}]}"
  subdir="$(category_dir "${category}")"
  output_path="${OUTPUT_DIR}/${subdir}/${example_id}.png"
  if [[ "${OUTPUT_DIR}" == "${CANONICAL_OUTPUT_DIR}" ]]; then
    display_path="docs/screenshots/tui/${subdir}/${example_id}.png"
  else
    display_path="${output_path}"
  fi
  mkdir -p "$(dirname "${output_path}")"

  stdout_log="${TMP_DIR}/${example_id}.stdout.log"
  stderr_log="${TMP_DIR}/${example_id}.stderr.log"
  expected_written="NATIVE_GUI_CAPTURE_WRITTEN ${example_id} ${output_path} ${VIEWPORT_TAG}"

  # Per-example capture state, mirroring the desktop lanes: the multi-select
  # example starts collapsed unless NATIVE_GUI_DROPDOWN_OPEN=1 (B-1398; the
  # r6b review found the TUI cell pictured closed while Linux and Windows
  # were open).
  declare -a capture_env=()
  if [[ "${example_id}" == "gui_multi_select_dropdown" ]]; then
    capture_env+=("NATIVE_GUI_DROPDOWN_OPEN=1")
  fi

  echo "Capturing ${example_id} (${category}) -> ${display_path}"
  CURRENT_OUTPUT="${output_path}"
  set +e
  env "${capture_env[@]}" \
  NATIVE_GUI_TUI_EXAMPLE_DIR="${EXAMPLE_DIR}" \
  NATIVE_GUI_TUI_CAPTURE_TIMEOUT_MS="${TUI_CAPTURE_TIMEOUT_MS}" \
  NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS="${AUTOCLOSE_MS}" \
    timeout --kill-after=5 "${WALL_TIMEOUT_S}s" \
      cargo run --quiet --manifest-path "${ROOT_DIR}/Cargo.toml" \
        -p native-gui-tui --bin tui_capture -- \
        "${example_id}" "${output_path}" \
        >"${stdout_log}" 2>"${stderr_log}"
  status=$?
  set -e
  CURRENT_OUTPUT=""

  if [[ "${status}" -ne 0 ]]; then
    if [[ "${status}" -eq 124 || "${status}" -eq 137 ]]; then
      reason="runner timed out after ${WALL_TIMEOUT_S}s (exit ${status})"
    else
      reason="runner exited with status ${status}"
    fi
    if [[ -s "${stderr_log}" ]]; then
      reason="${reason}; stderr: $(tail -n 3 "${stderr_log}" | tr '\n' ' ')"
    fi
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  # Contract §5.2: any stderr line, a missing written line, or a non-zero exit
  # fails the capture. cargo is prebuilt and --quiet, so stderr here is the
  # runner's own output.
  if [[ -s "${stderr_log}" ]]; then
    reason="runner wrote to stderr: $(tail -n 3 "${stderr_log}" | tr '\n' ' ')"
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  if ! grep -Fxq -- "${expected_written}" "${stdout_log}"; then
    reason="missing completion line '${expected_written}'"
    if [[ -s "${stdout_log}" ]]; then
      reason="${reason}; stdout: $(tail -n 3 "${stdout_log}" | tr '\n' ' ')"
    fi
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  unexpected="$(grep -Fxv -- "${expected_written}" "${stdout_log}" | tr -d '[:space:]' || true)"
  if [[ -n "${unexpected}" ]]; then
    reason="runner stdout contained unexpected non-blank line(s)"
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  if [[ ! -f "${output_path}" ]]; then
    reason="runner reported success but ${output_path} is missing"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  bytes="$(wc -c <"${output_path}" 2>/dev/null || echo 0)"
  bytes="$(printf '%s' "${bytes}" | tr -d '[:space:]')"
  if [[ -z "${bytes}" ]] || [[ "${bytes}" -lt "${MIN_PNG_BYTES}" ]]; then
    reason="${output_path} is ${bytes:-0} bytes, below the ${MIN_PNG_BYTES}-byte floor"
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  if ! validation_error="$(validate_png "${output_path}" 2>&1)"; then
    reason="invalid capture: ${validation_error}"
    rm -f -- "${output_path}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi

  echo "  WROTE ${display_path} (${bytes} bytes, ${VIEWPORT_TAG})"
  CAPTURED=$((CAPTURED + 1))
done

echo "TUI capture finished: ${CAPTURED} captured, ${FAILED} failed."
if [[ "${FAILED}" -gt 0 ]]; then
  echo "Failed captures:" >&2
  for line in "${FAILURE_LINES[@]}"; do
    echo "  FAIL ${line}" >&2
  done
fi

if [[ "${OUTPUT_DIR}" == "${CANONICAL_OUTPUT_DIR}" ]]; then
  if [[ "${GENERATE_GALLERY}" -eq 1 ]]; then
    echo "Updating the cross-platform screenshot gallery and manifest..."
    if ! python3 "${ROOT_DIR}/scripts/update_screenshot_gallery.py"; then
      echo "Error: gallery/manifest regeneration failed." >&2
      exit 1
    fi
  else
    echo "Skipping gallery/manifest regeneration (--no-gallery)."
  fi
else
  echo "Scratch output directory: skipping canonical gallery and manifest regeneration."
fi

if [[ "${FAILED}" -gt 0 ]]; then
  exit 1
fi
exit 0
