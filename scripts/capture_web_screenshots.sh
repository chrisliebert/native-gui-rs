#!/usr/bin/env bash
# Automated Web (WASM / HTML5 DOM) screenshot capture for native-gui.
#
# Contract: docs/design/tui-and-wasm-screenshot-contract.md (web lane).
#
# The capture list is driven by docs/screenshots/manifest.json: every
# application, demo, and widget entry is mounted in bare mode at the fixed
# 1280x800 CSS-pixel viewport (device pixel ratio 1), and the PNG is clipped to
# the example's own window box (B-1550) so the image is the app, not a mostly
# empty page. The browser is asked for
# a screenshot only after the page publishes the settle signal
# window.__NATIVE_GUI_CAPTURE_READY__ === true together with its example id and
# viewport metadata. Runs are serialized with target/screenshot-capture.lock.
#
# The script stages the web shell and wasm-bindgen output under a temporary
# directory, so it never rewrites crates/native-gui-web/web. Captures default
# to docs/screenshots/web; B-1193/B-1194/B-1195 own the committed assets.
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

# Ensure Homebrew, node/fnm, cargo, and standard browser paths are on PATH
declare -a EXTRA_PATHS=(
  /opt/homebrew/bin
  /usr/local/bin
  "$HOME/.local/share/fnm/current/bin"
  "$HOME/.cargo/bin"
  "/Applications/Firefox.app/Contents/MacOS"
  "/c/Program Files/Mozilla Firefox"
  "/c/Program Files/nodejs"
)
if [[ -n "${PROGRAMFILES:-}" ]] && command -v cygpath >/dev/null 2>&1; then
  EXTRA_PATHS+=("$(cygpath -u "${PROGRAMFILES}")/Mozilla Firefox" "$(cygpath -u "${PROGRAMFILES}")/nodejs")
fi
for p in "${EXTRA_PATHS[@]}"; do
  if [[ -d "$p" && ":$PATH:" != *":$p:"* ]]; then
    export PATH="$p:$PATH"
  fi
done
PYTHON_BIN=""
for py_candidate in python3 python; do
  if command -v "${py_candidate}" >/dev/null 2>&1 && "${py_candidate}" -c "import sys" >/dev/null 2>&1; then
    PYTHON_BIN="${py_candidate}"
    break
  fi
done
if [[ -z "${PYTHON_BIN}" ]]; then
  echo "Error: python3 (or python) is required to read the manifest and serve the staged shell." >&2
  exit 1
fi
native_path() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -m "$1"
  else
    printf '%s\n' "$1"
  fi
}
posix_path() {
  if command -v cygpath >/dev/null 2>&1; then
    cygpath -u "$1"
  else
    printf '%s\n' "$1"
  fi
}
LOCK_DIR_OWNED=0

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${ROOT_DIR}/docs/screenshots/manifest.json"
WEB_DIR="${ROOT_DIR}/crates/native-gui-web/web"
CANONICAL_OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/web"
OUTPUT_DIR="${CANONICAL_OUTPUT_DIR}"
LOCK_FILE="${ROOT_DIR}/target/screenshot-capture.lock"

VIEWPORT_WIDTH=1280
VIEWPORT_HEIGHT=800
VIEWPORT_DPR=1
VIEWPORT_TAG="${VIEWPORT_WIDTH}x${VIEWPORT_HEIGHT}@${VIEWPORT_DPR}"
MIN_PNG_BYTES=100
SETTLE_TIMEOUT_MS="${NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS:-15000}"

DRY_RUN=0
SKIP_BUILD=0
GENERATE_GALLERY=1
declare -a CATEGORY_FILTERS=()
declare -a EXAMPLE_FILTERS=()
declare -a ALL_IDS=()
declare -a ALL_CATS=()
declare -a SELECTED_IDS=()
declare -a SELECTED_CATS=()

usage() {
  cat <<'EOF'
Usage: scripts/capture_web_screenshots.sh [options]

Captures every Web (WASM) screenshot entry declared in
docs/screenshots/manifest.json, in bare mode at the contract viewport of
1280x800 CSS pixels (device pixel ratio 1). Each PNG is clipped to the
example window's bounding box inside that viewport.

Options:
  --category <all|application|demo|widget>  Capture one manifest category
                                             (aliases: apps, demos, widgets;
                                             repeatable; default: all)
  --example <id> [id ...]                    Capture specific manifest ids
                                             (repeatable; every id is validated
                                             against the manifest and category)
  --output-dir <path>                        Write captures below <path> instead
                                             of docs/screenshots/web (scratch
                                             runs never regenerate the gallery)
  --device-pixel-ratio <n>                   Device pixel ratio for a scratch run
                                             (needs --output-dir; default 1).
                                             The PNG then has n device pixels
                                             per CSS pixel, as on a high-DPI
                                             screen. The gallery is always 1.
  --dry-run                                  Print the selected manifest ids and
                                             exit without building or capturing
  --skip-build                               Use the existing wasm32 artifact and
                                             skip `cargo build`
  --no-gallery                               Do not run
                                             scripts/update_screenshot_gallery.py
                                             after a canonical capture run
  -h, --help                                 Show this help

Output paths (canonical):
  application -> docs/screenshots/web/apps/<id>.png
  demo        -> docs/screenshots/web/demos/<id>.png
  widget      -> docs/screenshots/web/widgets/<id>.png

Capture runs are serialized by an exclusive flock on
target/screenshot-capture.lock. A run that cannot take the lock exits 75.
The browser settles on window.__NATIVE_GUI_CAPTURE_READY__ === true; a fixed
sleep is never used as a substitute. Settle timeout:
NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS (default 15000).

Requires: cargo with the wasm32-unknown-unknown target, wasm-bindgen,
Node.js 22+ (global WebSocket), headless Firefox, and flock (util-linux).
NATIVE_GUI_CAPTURE_KEEP_TMP=1 keeps the staged shell and browser logs.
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
    --device-pixel-ratio)
      if [[ $# -lt 2 ]] || ! [[ "$2" =~ ^[0-9]+(\.[0-9]+)?$ ]]; then
        echo "--device-pixel-ratio needs a positive number such as 1.5 or 2" >&2
        usage >&2
        exit 1
      fi
      VIEWPORT_DPR="$2"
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

# Normalise the ratio the way JavaScript prints it ("2.0" -> "2"), since the
# page reports window.devicePixelRatio and the tags are compared as text.
VIEWPORT_DPR="$("${PYTHON_BIN}" -c 'import sys; v = float(sys.argv[1]); print(int(v) if v.is_integer() else v)' "${VIEWPORT_DPR}" | tr -d '\r')"
if [[ "${VIEWPORT_DPR}" == "0" ]]; then
  echo "Error: --device-pixel-ratio must be greater than 0." >&2
  exit 1
fi
VIEWPORT_TAG="${VIEWPORT_WIDTH}x${VIEWPORT_HEIGHT}@${VIEWPORT_DPR}"

if ! [[ "${SETTLE_TIMEOUT_MS}" =~ ^[0-9]+$ ]] || [[ "${SETTLE_TIMEOUT_MS}" -lt 1000 ]]; then
  echo "Error: NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS must be an integer >= 1000 (got '${SETTLE_TIMEOUT_MS}')." >&2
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
  local raw
  raw="$(native_path "$1")"
  local resolved
  resolved="$("${PYTHON_BIN}" - "${raw}" <<'PY' | tr -d '\r'
import os
import sys
print(os.path.abspath(sys.argv[1]))
PY
)"
  posix_path "${resolved}"
}

OUTPUT_DIR="$(normalize_path "${OUTPUT_DIR}")"
CANONICAL_OUTPUT_DIR="$(normalize_path "${CANONICAL_OUTPUT_DIR}")"
if [[ "${VIEWPORT_DPR}" != "1" && "${OUTPUT_DIR}" == "${CANONICAL_OUTPUT_DIR}" ]]; then
  echo "Error: --device-pixel-ratio ${VIEWPORT_DPR} needs --output-dir; the gallery is captured at 1." >&2
  exit 1
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/native-gui-web-capture.XXXXXX")"
KEEP_TMP="${NATIVE_GUI_CAPTURE_KEEP_TMP:-0}"
FIREFOX_PID=""
SERVER_PID=""
NODE_PID=""

cleanup() {
  local status=$?
  trap - EXIT INT TERM
  if [[ -n "${NODE_PID}" ]] && kill -0 "${NODE_PID}" 2>/dev/null; then
    kill "${NODE_PID}" 2>/dev/null || true
    wait "${NODE_PID}" 2>/dev/null || true
  fi
  if [[ -n "${FIREFOX_PID}" ]] && kill -0 "${FIREFOX_PID}" 2>/dev/null; then
    kill "${FIREFOX_PID}" 2>/dev/null || true
    sleep 0.2
    kill -9 "${FIREFOX_PID}" 2>/dev/null || true
    wait "${FIREFOX_PID}" 2>/dev/null || true
  fi
  if [[ -n "${SERVER_PID}" ]] && kill -0 "${SERVER_PID}" 2>/dev/null; then
    kill "${SERVER_PID}" 2>/dev/null || true
    wait "${SERVER_PID}" 2>/dev/null || true
  fi
  if [[ "${LOCK_DIR_OWNED}" -eq 1 ]]; then
    rmdir "${LOCK_FILE}.d" 2>/dev/null || true
  fi
  if [[ "${KEEP_TMP}" == "1" ]]; then
    echo "Kept capture temp directory: ${TMP_DIR}" >&2
  else
    rm -rf "${TMP_DIR}" 2>/dev/null || true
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
"${PYTHON_BIN}" - "$(native_path "${MANIFEST}")" >"${TMP_DIR}/manifest.tsv" <<'PY'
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
    print(f"{category}\t{example_id}")
PY

while IFS=$'\t' read -r category example_id; do
  category="${category%$'\r'}"
  example_id="${example_id%$'\r'}"
  [[ -n "${category}" ]] || continue
  ALL_CATS+=("${category}")
  ALL_IDS+=("${example_id}")
done <"${TMP_DIR}/manifest.tsv"

if [[ "${#ALL_IDS[@]}" -eq 0 ]]; then
  echo "Error: manifest ${MANIFEST} did not yield any capture entries." >&2
  exit 1
fi

declare -A MANIFEST_CAT=()
for index in "${!ALL_IDS[@]}"; do
  MANIFEST_CAT["${ALL_IDS[${index}]}"]="${ALL_CATS[${index}]}"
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
# build, the browser, or any write below docs/screenshots/. A non-blocking
# failure exits 75 and never queues.
mkdir -p "${ROOT_DIR}/target"
if command -v flock >/dev/null 2>&1; then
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
else
  LOCK_DIR="${LOCK_FILE}.d"
  if ! mkdir "${LOCK_DIR}" 2>/dev/null; then
    owner="$(head -n 1 "${LOCK_FILE}" 2>/dev/null | tr -d '[:space:]' || true)"
    if [[ -n "${owner}" ]] && ! kill -0 "${owner}" 2>/dev/null; then
      rmdir "${LOCK_DIR}" 2>/dev/null || true
    fi
    if ! mkdir "${LOCK_DIR}" 2>/dev/null; then
      if [[ -n "${owner}" ]]; then
        echo "Another screenshot capture is already running (pid ${owner}); refusing to start (exit 75)." >&2
      else
        echo "Another screenshot capture is already running; refusing to start (exit 75)." >&2
      fi
      exit 75
    fi
  fi
  LOCK_DIR_OWNED=1
fi
printf '%s\n' "$$" >"${LOCK_FILE}"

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

for tool in "${PYTHON_BIN}" node cargo firefox; do
  if ! command -v "${tool}" >/dev/null 2>&1; then
    echo "Error: required tool '${tool}' was not found on PATH." >&2
    exit 1
  fi
done
NODE_MAJOR="$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null | tr -d '\r' || true)"
if [[ ! "${NODE_MAJOR}" =~ ^[0-9]+$ ]] || [[ "${NODE_MAJOR}" -lt 22 ]]; then
  echo "Error: Node.js 22 or newer is required for the WebDriver BiDi helper (found $(node --version 2>/dev/null || echo unknown))." >&2
  exit 1
fi

WASM_BINDGEN_BIN="${HOME}/.cargo/bin/wasm-bindgen"
if [[ ! -x "${WASM_BINDGEN_BIN}" ]]; then
  if command -v wasm-bindgen >/dev/null 2>&1; then
    WASM_BINDGEN_BIN="$(command -v wasm-bindgen)"
  else
    echo "Error: wasm-bindgen CLI not found (looked in ${HOME}/.cargo/bin and PATH)." >&2
    exit 1
  fi
fi

mkdir -p "${OUTPUT_DIR}/apps" "${OUTPUT_DIR}/demos" "${OUTPUT_DIR}/widgets"

STAGE_DIR="${TMP_DIR}/web"
WASM_PATH="${ROOT_DIR}/target/wasm32-unknown-unknown/debug/native_gui_web.wasm"
mkdir -p "${STAGE_DIR}/pkg"

if [[ "${SKIP_BUILD}" -eq 1 ]]; then
  if [[ ! -f "${WASM_PATH}" ]]; then
    echo "Error: --skip-build requested but ${WASM_PATH} does not exist." >&2
    exit 1
  fi
  echo "Skipping cargo build; using the existing wasm32 artifact."
else
  echo "Building native-gui-web for wasm32-unknown-unknown..."
  cargo build --target wasm32-unknown-unknown -p native-gui-web
fi

echo "Running wasm-bindgen into the temporary capture stage..."
"${WASM_BINDGEN_BIN}" "$(native_path "${WASM_PATH}")" --out-dir "$(native_path "${STAGE_DIR}/pkg")" --target web
cp "${WEB_DIR}/index.html" "${STAGE_DIR}/index.html"
"${PYTHON_BIN}" - "$(native_path "${STAGE_DIR}/pkg/native_gui_web_bg.wasm")" "$(native_path "${STAGE_DIR}/wasm_base64.js")" <<'PY'
import base64
import sys

source, destination = sys.argv[1], sys.argv[2]
with open(source, "rb") as handle:
    encoded = base64.b64encode(handle.read()).decode("ascii")
with open(destination, "w", encoding="ascii") as handle:
    handle.write(f'export const wasmBase64 = "{encoded}";\n')
PY

free_tcp_port() {
  "${PYTHON_BIN}" - <<'PY' | tr -d '\r'
import socket

sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
sock.bind(("127.0.0.1", 0))
print(sock.getsockname()[1])
sock.close()
PY
}

PORT="$(free_tcp_port)"
DEBUG_PORT="$(free_tcp_port)"
while [[ "${DEBUG_PORT}" == "${PORT}" ]]; do
  DEBUG_PORT="$(free_tcp_port)"
done

echo "Serving the staged Web shell on http://127.0.0.1:${PORT}/ ..."
"${PYTHON_BIN}" -m http.server "${PORT}" --bind 127.0.0.1 --directory "$(native_path "${STAGE_DIR}")" \
  >"${TMP_DIR}/http.log" 2>&1 &
SERVER_PID=$!
"${PYTHON_BIN}" - "${PORT}" <<'PY'
import sys
import time
import urllib.request

port = int(sys.argv[1])
url = f"http://127.0.0.1:{port}/index.html"
deadline = time.monotonic() + 15
while time.monotonic() < deadline:
    try:
        with urllib.request.urlopen(url, timeout=0.5) as response:
            response.read(1)
        sys.exit(0)
    except Exception:
        time.sleep(0.1)
print(f"ERROR: the local web server did not become ready on port {port}", file=sys.stderr)
sys.exit(1)
PY

echo "Starting headless Firefox (WebDriver BiDi on 127.0.0.1:${DEBUG_PORT})..."
PROFILE_DIR="${TMP_DIR}/firefox-profile"
mkdir -p "${PROFILE_DIR}"
case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*)
    # Firefox on high-DPI Windows honors layout.css.devPixelsPerPx + ui.textScaleFactor
    # to guarantee exact logical viewport DPR even if browsingContext.setViewport hangs.
    dev_px="${VIEWPORT_DPR}"
    if [[ "${dev_px}" =~ ^[0-9]+$ ]]; then
      dev_px="${dev_px}.0"
    fi
    cat >"${PROFILE_DIR}/user.js" <<EOF
user_pref("layout.css.devPixelsPerPx", "${dev_px}");
user_pref("ui.textScaleFactor", 100);
EOF
    ;;
esac

if [[ "$(uname -s)" == "Darwin" && ! -d "$HOME/Library/Application Support/Firefox" ]]; then
  if command -v open >/dev/null 2>&1; then
    open -a Firefox 2>/dev/null || true
    sleep 2
    killall firefox 2>/dev/null || true
  fi
fi
MOZ_CRASHREPORTER_DISABLE=1 firefox --headless --no-remote --profile "$(native_path "${PROFILE_DIR}")" \
  --remote-debugging-port="${DEBUG_PORT}" about:blank >"${TMP_DIR}/firefox.log" 2>&1 &
FIREFOX_PID=$!

bidi_ready=0
for ((attempt = 0; attempt < 300; attempt++)); do
  if grep -q "WebDriver BiDi listening" "${TMP_DIR}/firefox.log" 2>/dev/null; then
    bidi_ready=1
    break
  fi
  if ! kill -0 "${FIREFOX_PID}" 2>/dev/null; then
    break
  fi
  sleep 0.1
done
if [[ "${bidi_ready}" -ne 1 ]]; then
  echo "Error: Firefox did not start its WebDriver BiDi server." >&2
  tail -n 30 "${TMP_DIR}/firefox.log" >&2 || true
  exit 1
fi

JOBS_FILE="${TMP_DIR}/jobs.tsv"
: >"${JOBS_FILE}"
for index in "${!SELECTED_IDS[@]}"; do
  example_id="${SELECTED_IDS[${index}]}"
  category="${SELECTED_CATS[${index}]}"
  subdir="$(category_dir "${category}")"
  output_path="${OUTPUT_DIR}/${subdir}/${example_id}.png"
  job_output_path="$(native_path "${output_path}")"
  if [[ "${OUTPUT_DIR}" == "${CANONICAL_OUTPUT_DIR}" ]]; then
    display_path="docs/screenshots/web/${subdir}/${example_id}.png"
  else
    display_path="${output_path}"
  fi
  url="http://127.0.0.1:${PORT}/index.html?mode=bare&example=${example_id}"
  printf '%s\t%s\t%s\t%s\n' "${example_id}" "${url}" "${job_output_path}" "${display_path}" >>"${JOBS_FILE}"
done

HELPER="${TMP_DIR}/capture_bidi.mjs"
cat >"${HELPER}" <<'NODE'
import { mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";

const [jobsPath, portArg, timeoutArg, widthArg, heightArg, dprArg] = process.argv.slice(2);
const port = Number(portArg);
const settleTimeoutMs = Number(timeoutArg);
const width = Number(widthArg);
const height = Number(heightArg);
const dpr = Number(dprArg);

if (![port, settleTimeoutMs, width, height, dpr].every(Number.isFinite)) {
  console.error("CAPTURE_FATAL\tinvalid helper arguments");
  process.exit(2);
}

const jobs = readFileSync(jobsPath, "utf8")
  .split("\n")
  .filter((line) => line.length > 0)
  .map((line) => {
    const [id, url, output, display] = line.split("\t");
    const job = { id, url, output, display, ok: false };
    return job;
  });

const VIEWPORT_TAG = `${width}x${height}@${dpr}`;
const MIN_PNG_BYTES = 100;
const PNG_SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
const POLL_INTERVAL_MS = 100;

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function log(line) {
  process.stdout.write(`${line}\n`);
}

function fatal(message) {
  console.error(`CAPTURE_FATAL\t${message}`);
}

function removeOutput(path) {
  try {
    rmSync(path, { force: true });
  } catch (_) {
    // Best effort: a failed capture must not leave a stale image behind.
  }
}

function validatePng(buffer, expectedWidth, expectedHeight) {
  if (buffer.length < MIN_PNG_BYTES) {
    throw new Error(`PNG is ${buffer.length} bytes, below the ${MIN_PNG_BYTES}-byte floor`);
  }
  if (buffer.length < 24 || !buffer.subarray(0, 8).equals(PNG_SIGNATURE)) {
    throw new Error("capture is not a PNG (bad signature)");
  }
  const imageWidth = buffer.readUInt32BE(16);
  const imageHeight = buffer.readUInt32BE(20);
  if (imageWidth !== expectedWidth || imageHeight !== expectedHeight) {
    throw new Error(`PNG is ${imageWidth}x${imageHeight}, expected ${expectedWidth}x${expectedHeight}`);
  }
}

class Bidi {
  constructor(socket) {
    this.socket = socket;
    this.nextId = 0;
    this.pending = new Map();
    this.closed = false;
    socket.onmessage = (event) => this.onMessage(event);
    socket.onclose = () => this.onClose();
    socket.onerror = () => {};
  }

  onMessage(event) {
    let message;
    try {
      message = JSON.parse(event.data);
    } catch (_) {
      return;
    }
    if (message.id === undefined) {
      return;
    }
    const pending = this.pending.get(message.id);
    if (!pending) {
      return;
    }
    this.pending.delete(message.id);
    clearTimeout(pending.timer);
    if (message.type === "error") {
      pending.reject(new Error(`${message.error}: ${message.message}`));
    } else {
      pending.resolve(message.result);
    }
  }

  onClose() {
    this.closed = true;
    for (const pending of this.pending.values()) {
      clearTimeout(pending.timer);
      pending.reject(new Error("WebDriver BiDi connection closed"));
    }
    this.pending.clear();
  }

  send(method, params = {}, timeoutMs = 30000) {
    if (this.closed) {
      return Promise.reject(new Error("WebDriver BiDi connection closed"));
    }
    return new Promise((resolve, reject) => {
      const id = ++this.nextId;
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`${method} timed out after ${timeoutMs} ms`));
      }, timeoutMs);
      this.pending.set(id, { resolve, reject, timer });
      try {
        this.socket.send(JSON.stringify({ id, method, params }));
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  close() {
    try {
      this.socket.close();
    } catch (_) {
      // The browser may already be gone.
    }
  }
}

async function connect(deadline) {
  let lastError = "no attempt";
  while (Date.now() < deadline) {
    try {
      const socket = await new Promise((resolve, reject) => {
        const candidate = new WebSocket(`ws://127.0.0.1:${port}/session`);
        const timer = setTimeout(() => {
          try {
            candidate.close();
          } catch (_) {
            // Ignore a close failure while rejecting.
          }
          reject(new Error("WebSocket connect timed out"));
        }, 2000);
        candidate.onopen = () => {
          clearTimeout(timer);
          resolve(candidate);
        };
        candidate.onerror = () => {
          clearTimeout(timer);
          reject(new Error("WebSocket connection error"));
        };
        candidate.onclose = () => {
          clearTimeout(timer);
          reject(new Error("WebSocket closed before open"));
        };
      });
      return new Bidi(socket);
    } catch (error) {
      lastError = error.message;
      await sleep(200);
    }
  }
  throw new Error(
    `could not connect to Firefox WebDriver BiDi on 127.0.0.1:${port} (${lastError})`,
  );
}

const STATE_EXPRESSION = `JSON.stringify({
  ready: window.__NATIVE_GUI_CAPTURE_READY__ === true,
  error: typeof window.__NATIVE_GUI_CAPTURE_ERROR__ === "string" ? window.__NATIVE_GUI_CAPTURE_ERROR__ : null,
  readyInfo: window.__NATIVE_GUI_CAPTURE_READY_INFO__ || null,
  info: window.__NATIVE_GUI_CAPTURE_INFO__ || null,
  viewportTag: window.__NATIVE_GUI_CAPTURE_VIEWPORT__ || null,
  innerWidth: window.innerWidth,
  innerHeight: window.innerHeight,
  dpr: window.devicePixelRatio,
  href: window.location.href,
  windowRect: (() => {
    const el = document.querySelector("#app-root .ng-window");
    if (!el) return null;
    const r = el.getBoundingClientRect();
    return { x: r.left, y: r.top, width: r.width, height: r.height };
  })()
})`;

// The image is clipped to the example's own window element (B-1550). The
// page still renders at the fixed contract viewport; only the white page
// around the window is left out, the same way the desktop lanes crop to the
// example's top-level window.
function windowClip(state) {
  const rect = state.windowRect;
  if (!rect || !(rect.width > 0) || !(rect.height > 0)) {
    throw new Error("the example window element (#app-root .ng-window) has no box to clip to");
  }
  const x = Math.max(0, Math.floor(rect.x));
  const y = Math.max(0, Math.floor(rect.y));
  const right = Math.min(width, Math.ceil(rect.x + rect.width));
  const bottom = Math.min(height, Math.ceil(rect.y + rect.height));
  if (right - x < 1 || bottom - y < 1) {
    throw new Error(`the example window box ${JSON.stringify(rect)} is outside the viewport`);
  }
  return { x, y, width: right - x, height: bottom - y };
}

async function readState(bidi, context) {
  const result = await bidi.send(
    "script.evaluate",
    {
      expression: STATE_EXPRESSION,
      target: { context },
      awaitPromise: false,
      resultOwnership: "none",
    },
    10000,
  );
  if (!result || result.type !== "success") {
    throw new Error(`script.evaluate failed: ${JSON.stringify(result)}`);
  }
  const value = result.result && result.result.value;
  if (typeof value !== "string") {
    throw new Error("script.evaluate did not return a JSON string");
  }
  return JSON.parse(value);
}

function validateState(state, job) {
  if (state.error) {
    throw new Error(`page reported __NATIVE_GUI_CAPTURE_ERROR__: ${state.error}`);
  }
  const info = state.info;
  const readyInfo = state.readyInfo;
  if (!info || typeof info !== "object") {
    throw new Error("window.__NATIVE_GUI_CAPTURE_INFO__ is missing");
  }
  if (!readyInfo || typeof readyInfo !== "object") {
    throw new Error("window.__NATIVE_GUI_CAPTURE_READY_INFO__ is missing");
  }
  if (info.example !== job.id) {
    throw new Error(`capture info example '${info.example}' does not match '${job.id}'`);
  }
  if (readyInfo.example !== job.id) {
    throw new Error(`ready info example '${readyInfo.example}' does not match '${job.id}'`);
  }
  if (info.width !== width || info.height !== height || info.devicePixelRatio !== dpr) {
    throw new Error(
      `capture info viewport ${info.width}x${info.height}@${info.devicePixelRatio} does not match ${VIEWPORT_TAG}`,
    );
  }
  if (readyInfo.width !== width || readyInfo.height !== height || readyInfo.devicePixelRatio !== dpr) {
    throw new Error(
      `ready info viewport ${readyInfo.width}x${readyInfo.height}@${readyInfo.devicePixelRatio} does not match ${VIEWPORT_TAG}`,
    );
  }
  if (readyInfo.fontsReady !== true) {
    throw new Error("ready info does not report fontsReady=true");
  }
  if (typeof readyInfo.emptyFrames !== "number" || readyInfo.emptyFrames < 2) {
    throw new Error(`ready info reports ${readyInfo.emptyFrames} empty frame(s); expected at least 2`);
  }
  if (state.viewportTag !== VIEWPORT_TAG) {
    throw new Error(`capture viewport tag '${state.viewportTag}' does not match '${VIEWPORT_TAG}'`);
  }
  if (state.innerWidth !== width || state.innerHeight !== height) {
    throw new Error(`browser viewport is ${state.innerWidth}x${state.innerHeight}, expected ${width}x${height}`);
  }
  if (state.dpr !== dpr) {
    throw new Error(`devicePixelRatio is ${state.dpr}, expected ${dpr}`);
  }
}

async function captureJob(bidi, context, job) {
  try {
    await bidi.send(
      "browsingContext.navigate",
      { context, url: job.url, wait: "complete" },
      30000,
    );
  } catch (error) {
    removeOutput(job.output);
    log(`CAPTURE_FAIL\t${job.id}\t${error.message}`);
    return false;
  }

  const deadline = Date.now() + settleTimeoutMs;
  let lastState = null;
  let lastError = null;

  while (Date.now() < deadline) {
    let state;
    try {
      state = await readState(bidi, context);
      lastState = state;
    } catch (error) {
      lastError = error.message;
      await sleep(POLL_INTERVAL_MS);
      continue;
    }

    if (state.error) {
      lastError = `page reported __NATIVE_GUI_CAPTURE_ERROR__: ${state.error}`;
      break;
    }

    if (state.ready === true) {
      try {
        validateState(state, job);
        const clip = windowClip(state);
        const screenshot = await bidi.send(
          "browsingContext.captureScreenshot",
          {
            context,
            origin: "viewport",
            format: { type: "image/png" },
            clip: { type: "box", x: clip.x, y: clip.y, width: clip.width, height: clip.height },
          },
          15000,
        );
        if (!screenshot || typeof screenshot.data !== "string") {
          throw new Error("captureScreenshot returned no PNG data");
        }
        const buffer = Buffer.from(screenshot.data, "base64");
        validatePng(buffer, clip.width * dpr, clip.height * dpr);
        mkdirSync(dirname(job.output), { recursive: true });
        const temporary = `${job.output}.tmp-${process.pid}`;
        writeFileSync(temporary, buffer);
        renameSync(temporary, job.output);
        job.ok = true;
        log(`CAPTURE_OK\t${job.id}\t${job.display}\t${buffer.length}\t${clip.width}x${clip.height}`);
        return true;
      } catch (error) {
        lastError = error.message;
        break;
      }
    }

    await sleep(POLL_INTERVAL_MS);
  }

  removeOutput(job.output);
  // Terminate a page that never settled before moving to the next id. The
  // shared headless browser stays up, but the hung document does not.
  try {
    await bidi.send(
      "browsingContext.navigate",
      { context, url: "about:blank", wait: "complete" },
      5000,
    );
  } catch (_) {
    // The page or browsing context may already be gone.
  }
  const reason = lastError
    ? `${lastError} (no settled frame within ${settleTimeoutMs} ms)`
    : `no settled frame within ${settleTimeoutMs} ms`;
  const state = lastState ? ` last_state=${JSON.stringify(lastState).slice(0, 400)}` : "";
  log(`CAPTURE_FAIL\t${job.id}\t${reason}${state}`);
  return false;
}

async function main() {
  const overallMs = Math.max(30000, jobs.length * (settleTimeoutMs + 20000) + 30000);
  const globalTimer = setTimeout(() => {
    fatal(`global timeout after ${jobs.length} job(s)`);
    process.exit(2);
  }, overallMs);
  globalTimer.unref();

  let bidi = null;
  let context = null;
  let ok = 0;
  let failed = 0;

  try {
    bidi = await connect(Date.now() + 20000);
    const session = await bidi.send(
      "session.new",
      { capabilities: { alwaysMatch: { browserName: "firefox" } } },
      20000,
    );
    if (!session || !session.sessionId) {
      throw new Error("session.new returned no sessionId");
    }
    const created = await bidi.send("browsingContext.create", { type: "tab" }, 20000);
    context = created && created.context;
    if (!context) {
      throw new Error("browsingContext.create returned no context");
    }
    try {
      await bidi.send(
        "browsingContext.setViewport",
        { context, viewport: { width, height }, devicePixelRatio: dpr },
        4000,
      );
    } catch (_) {
      // Fallback for Windows Firefox builds where browsingContext.setViewport hangs:
      // unmaximize via browser.setClientWindowState and calibrate chrome height to
      // match innerWidth x innerHeight with profile-configured devicePixelRatio.
      const tree = await bidi.send("browsingContext.getTree", {}, 10000);
      const entry =
        tree &&
        tree.result &&
        Array.isArray(tree.result.contexts) &&
        tree.result.contexts.find((c) => c.context === context);
      const winId = entry && entry.clientWindow;
      if (!winId) {
        throw new Error("browsingContext.setViewport failed and clientWindow is unavailable");
      }
      await bidi.send(
        "browser.setClientWindowState",
        { clientWindow: winId, state: "normal", width, height },
        10000,
      );
      const curState = await readState(bidi, context);
      const adjW = Math.max(200, width + (width - curState.innerWidth));
      const adjH = Math.max(200, height + (height - curState.innerHeight));
      await bidi.send(
        "browser.setClientWindowState",
        { clientWindow: winId, state: "normal", width: adjW, height: adjH },
        10000,
      );
    }

    for (const job of jobs) {
      const captured = await captureJob(bidi, context, job);
      if (captured) {
        ok += 1;
      } else {
        failed += 1;
      }
    }
  } catch (error) {
    fatal(error && error.message ? error.message : String(error));
    failed = jobs.length - ok;
    for (const job of jobs) {
      if (!job.ok) {
        removeOutput(job.output);
      }
    }
  } finally {
    if (bidi && context) {
      try {
        await bidi.send("browsingContext.close", { context }, 10000);
      } catch (_) {
        // The tab may already be gone.
      }
    }
    if (bidi) {
      try {
        await bidi.send("session.end", {}, 10000);
      } catch (_) {
        // The session may already be gone.
      }
      bidi.close();
    }
    clearTimeout(globalTimer);
  }

  log(`CAPTURE_SUMMARY\t${ok}\t${failed}`);
  await sleep(50);
  process.exit(failed > 0 ? 1 : 0);
}

main().catch((error) => {
  fatal(error && error.message ? error.message : String(error));
  process.exit(2);
});
NODE

NODE_LOG="${TMP_DIR}/node.log"
set +e
node "$(native_path "${HELPER}")" "$(native_path "${JOBS_FILE}")" "${DEBUG_PORT}" "${SETTLE_TIMEOUT_MS}" \
  "${VIEWPORT_WIDTH}" "${VIEWPORT_HEIGHT}" "${VIEWPORT_DPR}" > >(tee "${NODE_LOG}") 2>&1 &
NODE_PID=$!
wait "${NODE_PID}"
NODE_STATUS=$?
set -e
NODE_PID=""
# Let the tee process flush before reading the log.
sleep 0.2

declare -A CAPTURE_OK=()
declare -A CAPTURE_FAILURE=()
while IFS=$'\t' read -r tag first rest; do
  tag="${tag%$'\r'}"
  first="${first%$'\r'}"
  rest="${rest%$'\r'}"
  case "${tag}" in
    CAPTURE_OK)
      CAPTURE_OK["${first}"]=1
      ;;
    CAPTURE_FAIL)
      CAPTURE_FAILURE["${first}"]="${rest}"
      ;;
    CAPTURE_FATAL)
      echo "Capture helper fatal: ${first} ${rest}" >&2
      ;;
  esac
done <"${NODE_LOG}"

CAPTURED=0
FAILED=0
declare -a FAILURE_LINES=()
for index in "${!SELECTED_IDS[@]}"; do
  example_id="${SELECTED_IDS[${index}]}"
  category="${SELECTED_CATS[${index}]}"
  subdir="$(category_dir "${category}")"
  output_path="${OUTPUT_DIR}/${subdir}/${example_id}.png"
  if [[ -z "${CAPTURE_OK[${example_id}]:-}" ]]; then
    reason="${CAPTURE_FAILURE[${example_id}]:-no CAPTURE_OK record from the browser helper}"
    FAILURE_LINES+=("${example_id}: ${reason}")
    FAILED=$((FAILED + 1))
    continue
  fi
  if [[ ! -f "${output_path}" ]]; then
    FAILURE_LINES+=("${example_id}: helper reported success but ${output_path} is missing")
    FAILED=$((FAILED + 1))
    continue
  fi
  bytes="$(wc -c <"${output_path}" 2>/dev/null || echo 0)"
  bytes="$(printf '%s' "${bytes}" | tr -d '[:space:]')"
  if [[ -z "${bytes}" ]] || [[ "${bytes}" -lt "${MIN_PNG_BYTES}" ]]; then
    FAILURE_LINES+=("${example_id}: ${output_path} is ${bytes:-0} bytes, below the ${MIN_PNG_BYTES}-byte floor")
    FAILED=$((FAILED + 1))
    continue
  fi
  CAPTURED=$((CAPTURED + 1))
done

echo "Web capture finished: ${CAPTURED} captured, ${FAILED} failed."
if [[ "${FAILED}" -gt 0 ]]; then
  echo "Failed captures:" >&2
  for line in "${FAILURE_LINES[@]}"; do
    echo "  FAIL ${line}" >&2
  done
  if [[ -s "${TMP_DIR}/firefox.log" ]]; then
    echo "Firefox log tail:" >&2
    tail -n 20 "${TMP_DIR}/firefox.log" >&2 || true
  fi
fi

if [[ "${OUTPUT_DIR}" == "${CANONICAL_OUTPUT_DIR}" ]]; then
  if [[ "${GENERATE_GALLERY}" -eq 1 ]]; then
    echo "Updating the cross-platform screenshot gallery and manifest..."
    if ! "${PYTHON_BIN}" "$(native_path "${ROOT_DIR}/scripts/update_screenshot_gallery.py")"; then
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
if [[ "${NODE_STATUS}" -ne 0 ]]; then
  echo "Error: the browser helper exited with status ${NODE_STATUS}." >&2
  exit 1
fi
exit 0
