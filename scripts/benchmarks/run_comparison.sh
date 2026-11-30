#!/usr/bin/env bash
# BIZ-003 / BENCH-018 comparison runner (Linux lane, backlog B-1238).
#
# This is the Linux/macOS companion to `scripts/benchmarks/run_comparison.ps1`
# (the Windows lane). It mirrors that script's measurement protocol:
#
#   1. release binary size (the executable the protocol launches),
#   2. time-to-window: median of `--runs` cold launches, measured from process
#      start until a visible top-level window with a non-empty title is owned
#      by the launched process id,
#   3. post-show working set: current (VmRSS) + peak (VmHWM) sampled 3 s after
#      the window appears (same sampling delay as scripts/measure_memory.sh).
#
# Every framework that cannot be exercised is reported as `not-run` with a
# reason - never estimated. The output is a per-lane `comparison.json` with
# explicit host metadata. Cells from different OS lanes are explicitly marked
# not comparable: run-to-window and memory depend on the OS display path,
# scheduler, allocator, and system runtimes.
#
# The Linux lane requires an X11-capable display and `xdotool` (preferred) or
# `wmctrl`; use `xvfb-run -a` for an unattended/headless verification run.
# The macOS lane is scripts/benchmarks/run_comparison_macos.py, invoked from
# this script on Darwin with a Cocoa/Quartz (CGWindowList) window observer.
#
# Usage:
#   bash scripts/benchmarks/run_comparison.sh [options]
#
#   --runs N              cold launches for time-to-window (default 5)
#   --skip-build          re-measure existing release artifacts
#   --output-dir DIR      lane output directory (default target/bench-comparison/<lane>)
#   --target LIST         comma-separated subset of: native-gui,egui,iced,tauri
#   --profile NAME        host-profile label; `auto` (default) records the
#                         assessment from the observed load metadata
#   --profile-file FILE   quiesced-runner profile JSON to record and use for
#                         the assessment thresholds
#   --lane NAME           lane override; only linux-gtk is implemented here
#   -h, --help            show this help
#
# Examples:
#   bash scripts/benchmarks/run_comparison.sh --target native-gui
#   xvfb-run -a bash scripts/benchmarks/run_comparison.sh \
#       --target native-gui --runs 5 --output-dir target/bench-comparison/linux-gtk
#   bash scripts/benchmarks/run_comparison.sh \
#       --profile-file docs/benchmarks/quiesced-runner-profile.example.json

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

usage() {
    sed -n '2,79p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

RUNS=5
SKIP_BUILD=0
OUTPUT_DIR=""
TARGET_FILTER=""
PROFILE_NAME="auto"
PROFILE_FILE=""
LANE_OVERRIDE=""

while (($#)); do
    case "$1" in
        --runs)
            RUNS="${2:?--runs needs a value}"
            shift 2
            ;;
        --runs=*)
            RUNS="${1#*=}"
            shift
            ;;
        --skip-build)
            SKIP_BUILD=1
            shift
            ;;
        --output-dir)
            OUTPUT_DIR="${2:?--output-dir needs a value}"
            shift 2
            ;;
        --output-dir=*)
            OUTPUT_DIR="${1#*=}"
            shift
            ;;
        --target)
            TARGET_FILTER="${2:?--target needs a value}"
            shift 2
            ;;
        --target=*)
            TARGET_FILTER="${1#*=}"
            shift
            ;;
        --profile)
            PROFILE_NAME="${2:?--profile needs a value}"
            shift 2
            ;;
        --profile=*)
            PROFILE_NAME="${1#*=}"
            shift
            ;;
        --profile-file)
            PROFILE_FILE="${2:?--profile-file needs a value}"
            shift 2
            ;;
        --profile-file=*)
            PROFILE_FILE="${1#*=}"
            shift
            ;;
        --lane)
            LANE_OVERRIDE="${2:?--lane needs a value}"
            shift 2
            ;;
        --lane=*)
            LANE_OVERRIDE="${1#*=}"
            shift
            ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "unknown argument: $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [[ ! "$RUNS" =~ ^[1-9][0-9]*$ ]]; then
    echo "--runs must be a positive integer (got '$RUNS')" >&2
    exit 2
fi

OS_NAME="$(uname -s)"
case "$OS_NAME" in
    Linux*)
        LANE_DEFAULT="linux-gtk"
        ;;
    Darwin*)
        # Cocoa / AppKit lane. Defaults (31 launches, 3 warm-ups) live in
        # run_comparison_macos.py so this script's Linux default of 5 runs is
        # not forwarded. --skip-build, --target, and --output-dir are.
        py_cmd=(python3 "$ROOT_DIR/scripts/benchmarks/run_comparison_macos.py")
        if ((SKIP_BUILD)); then
            py_cmd+=(--skip-build)
        fi
        if [[ -n "$TARGET_FILTER" ]]; then
            py_cmd+=(--target "$TARGET_FILTER")
        fi
        if [[ -n "$OUTPUT_DIR" ]]; then
            py_cmd+=(--output-dir "$OUTPUT_DIR")
        fi
        exec "${py_cmd[@]}"
        ;;
    MINGW* | MSYS* | CYGWIN*)
        echo "Windows hosts use scripts/benchmarks/run_comparison.ps1 (the existing Windows lane)." >&2
        exit 2
        ;;
    *)
        echo "unsupported host '$OS_NAME'; the implemented comparison lane is linux-gtk" >&2
        exit 2
        ;;
esac

LANE="${LANE_OVERRIDE:-$LANE_DEFAULT}"
if [[ "$LANE" != "linux-gtk" ]]; then
    echo "lane '$LANE' is not implemented on this host; only linux-gtk is available" >&2
    exit 2
fi

for tool in python3 ps uname; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        echo "missing required tool: $tool" >&2
        exit 2
    fi
done
if ((SKIP_BUILD == 0)) && ! command -v cargo >/dev/null 2>&1; then
    echo "missing required tool: cargo (or pass --skip-build)" >&2
    exit 2
fi

if [[ -z "${DISPLAY:-}" ]]; then
    cat >&2 <<'EOF'
no X display: DISPLAY is unset. The Linux lane locates the app's own window by
PID through xdotool/wmctrl, so it needs an X11 display. For an unattended run:
  xvfb-run -a bash scripts/benchmarks/run_comparison.sh --target native-gui
EOF
    exit 2
fi

if command -v xdotool >/dev/null 2>&1; then
    WINDOW_TOOL="xdotool"
elif command -v wmctrl >/dev/null 2>&1; then
    WINDOW_TOOL="wmctrl"
else
    echo "missing window-discovery tool: install xdotool (preferred) or wmctrl" >&2
    exit 2
fi

if [[ -n "$PROFILE_FILE" ]]; then
    if [[ "$PROFILE_FILE" != /* ]]; then
        PROFILE_FILE="$ROOT_DIR/$PROFILE_FILE"
    fi
    if [[ ! -f "$PROFILE_FILE" ]]; then
        echo "profile file not found: $PROFILE_FILE" >&2
        exit 2
    fi
    if ! python3 - "$PROFILE_FILE" <<'PY'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as handle:
    document = json.load(handle)
if not isinstance(document, dict):
    raise SystemExit("profile document must be a JSON object")
PY
    then
        echo "invalid profile file: $PROFILE_FILE" >&2
        exit 2
    fi
fi

if [[ -z "$OUTPUT_DIR" ]]; then
    OUTPUT_DIR="$ROOT_DIR/target/bench-comparison/$LANE"
elif [[ "$OUTPUT_DIR" != /* ]]; then
    OUTPUT_DIR="$ROOT_DIR/$OUTPUT_DIR"
fi
LOG_DIR="$OUTPUT_DIR/logs"
mkdir -p "$LOG_DIR"
RESULTS_TSV="$OUTPUT_DIR/.comparison-results.tsv"
: >"$RESULTS_TSV"

# The Linux window observer is X11-only. Force GTK/winit onto X11 (XWayland
# included) so the protocol can find the launched process's own window.
export GDK_BACKEND="${GDK_BACKEND:-x11}"
export WINIT_UNIX_BACKEND="${WINIT_UNIX_BACKEND:-x11}"

display_is_xvfb() {
    local number="${DISPLAY#:}"
    number="${number%%.*}"
    [[ "$number" =~ ^[0-9]+$ ]] || return 1
    ps -eo args= 2>/dev/null | awk -v wanted=":$number" '
        index($0, "Xvfb") > 0 {
            for (i = 1; i <= NF; i++) {
                if ($i == wanted || index($i, wanted ".") == 1) {
                    found = 1
                    exit
                }
            }
        }
        END { exit found ? 0 : 1 }
    '
}

XVFB_DETECTED=0
if display_is_xvfb; then
    XVFB_DETECTED=1
    # Xvfb has no GPU: GTK4 otherwise fails EGL/zink probing and never maps a
    # window. These are the same defaults used by the Linux capture lane.
    export GSK_RENDERER="${GSK_RENDERER:-cairo}"
    export LIBGL_ALWAYS_SOFTWARE="${LIBGL_ALWAYS_SOFTWARE:-1}"
    export GTK_THEME="${GTK_THEME:-Adwaita}"
fi

CANONICAL_TARGETS=(native-gui egui iced tauri)
SELECTED_TARGETS=()
if [[ -n "$TARGET_FILTER" ]]; then
    IFS=',' read -r -a requested <<<"$TARGET_FILTER"
    for requested_target in "${requested[@]}"; do
        [[ -n "$requested_target" ]] || continue
        known=0
        for canonical in "${CANONICAL_TARGETS[@]}"; do
            [[ "$requested_target" == "$canonical" ]] && known=1
        done
        if ((known == 0)); then
            echo "unknown target '$requested_target' (choose from: ${CANONICAL_TARGETS[*]})" >&2
            exit 2
        fi
        SELECTED_TARGETS+=("$requested_target")
    done
else
    SELECTED_TARGETS=("${CANONICAL_TARGETS[@]}")
fi
if ((${#SELECTED_TARGETS[@]} == 0)); then
    echo "--target selected no targets" >&2
    exit 2
fi

if [[ " ${SELECTED_TARGETS[*]} " == *" native-gui "* ]] && ((SKIP_BUILD == 0)); then
    if ! command -v pkg-config >/dev/null 2>&1 || ! pkg-config --exists gtk4 >/dev/null 2>&1; then
        echo "native-gui needs GTK4 development files (pkg-config --exists gtk4 failed)" >&2
        exit 2
    fi
fi

target_build_dir() {
    case "$1" in
        native-gui) printf '%s' "$ROOT_DIR" ;;
        egui) printf '%s' "$ROOT_DIR/scripts/benchmarks/apps/egui-min" ;;
        iced) printf '%s' "$ROOT_DIR/scripts/benchmarks/apps/iced-min" ;;
        tauri) printf '%s' "$ROOT_DIR/scripts/benchmarks/apps/tauri-min" ;;
        *) return 1 ;;
    esac
}

target_build_args() {
    case "$1" in
        native-gui) printf '%s' 'build --release --example gui_widget_window --features gtk-backend' ;;
        egui | iced | tauri) printf '%s' 'build --release' ;;
        *) return 1 ;;
    esac
}

target_exe_rel() {
    case "$1" in
        native-gui) printf '%s' 'target/release/examples/gui_widget_window' ;;
        egui) printf '%s' 'target/release/egui-min' ;;
        iced) printf '%s' 'target/release/iced-min' ;;
        tauri) printf '%s' 'target/release/tauri-min' ;;
        *) return 1 ;;
    esac
}

target_title() {
    case "$1" in
        native-gui) printf '%s' 'Window widget example' ;;
        egui | iced | tauri) printf '%s' 'Benchmark Comparator' ;;
        *) return 1 ;;
    esac
}

target_note() {
    case "$1" in
        native-gui) printf '%s' 'gui_widget_window example, gtk-backend feature (GTK4 controls)' ;;
        egui) printf '%s' 'eframe/egui 0.32 minimal app (glow renderer)' ;;
        iced) printf '%s' 'iced 0.14 minimal app (wgpu + tiny-skia features)' ;;
        tauri) printf '%s' 'tauri 2 minimal app, static assets embedded (custom-protocol)' ;;
        *) return 1 ;;
    esac
}

target_runtime() {
    case "$1" in
        native-gui) printf '%s' 'GTK4 + GDK/GSK system libraries (not in binary)' ;;
        egui | iced) printf '%s' 'none' ;;
        tauri) printf '%s' 'WebKitGTK (system prerequisite)' ;;
        *) return 1 ;;
    esac
}

# Returns a reason when an optional comparator cannot be exercised on this
# host; prints nothing when the target may run.
target_skip_reason() {
    case "$1" in
        tauri)
            local dependency
            for dependency in webkit2gtk-4.1 javascriptcoregtk-4.1 libsoup-3.0; do
                if ! pkg-config --exists "$dependency" >/dev/null 2>&1; then
                    printf 'system dependency missing: %s' "$dependency"
                    return 0
                fi
            done
            ;;
    esac
    return 1
}

build_target() {
    local target="$1"
    local build_dir args_line
    build_dir="$(target_build_dir "$target")"
    args_line="$(target_build_args "$target")"
    local -a build_args
    read -r -a build_args <<<"$args_line"
    echo "  building: (cd $build_dir && cargo ${build_args[*]})"
    (cd "$build_dir" && cargo "${build_args[@]}")
}

now_us() {
    if [[ -n "${EPOCHREALTIME:-}" ]]; then
        local fraction="${EPOCHREALTIME#*.}"
        printf '%s%s\n' "${EPOCHREALTIME%.*}" "${fraction:0:6}"
        return
    fi
    local value
    value="$(date +%s%6N 2>/dev/null || true)"
    if [[ "$value" =~ ^[0-9]+$ ]]; then
        printf '%s\n' "$value"
        return
    fi
    python3 -c 'import time; print(time.time_ns() // 1000)'
}

launch_app() {
    local executable="$1"
    local log_file="$2"
    shift 2
    : >"$log_file"
    if command -v setsid >/dev/null 2>&1; then
        setsid "$executable" "$@" </dev/null >"$log_file" 2>&1 &
    else
        "$executable" "$@" </dev/null >"$log_file" 2>&1 &
    fi
    APP_PID=$!
}

# Mirrors FindWindowForProcess in run_comparison.ps1: prefer an exact title
# match, fall back to the first visible non-empty window owned by the pid.
find_window_for_pid() {
    local pid="$1"
    local expected_title="$2"
    local wid name fallback=""
    if [[ "$WINDOW_TOOL" == "xdotool" ]]; then
        while IFS= read -r wid; do
            [[ -n "$wid" ]] || continue
            name="$(xdotool getwindowname "$wid" 2>/dev/null || true)"
            [[ -n "$name" ]] || continue
            if [[ "$name" == "$expected_title" ]]; then
                printf '%s\n' "$wid"
                return 0
            fi
            [[ -n "$fallback" ]] || fallback="$wid"
        done < <(xdotool search --onlyvisible --pid "$pid" 2>/dev/null || true)
        if [[ -n "$fallback" ]]; then
            printf '%s\n' "$fallback"
            return 0
        fi
        return 1
    fi
    local line _desktop window_pid _host title
    while IFS= read -r line; do
        read -r wid _desktop window_pid _host title <<<"$line"
        [[ "$window_pid" == "$pid" ]] || continue
        [[ -n "$title" ]] || continue
        if [[ "$title" == "$expected_title" ]]; then
            printf '%s\n' "$wid"
            return 0
        fi
        [[ -n "$fallback" ]] || fallback="$wid"
    done < <(wmctrl -lp 2>/dev/null || true)
    if [[ -n "$fallback" ]]; then
        printf '%s\n' "$fallback"
        return 0
    fi
    return 1
}

wait_for_window() {
    local pid="$1"
    local title="$2"
    local deadline_us="$3"
    local wid
    while :; do
        if ! kill -0 "$pid" 2>/dev/null; then
            return 1
        fi
        if wid="$(find_window_for_pid "$pid" "$title")"; then
            printf '%s\n' "$wid"
            return 0
        fi
        if (($(now_us) >= deadline_us)); then
            return 1
        fi
        sleep 0.02
    done
}

kill_app() {
    local pid="$1"
    [[ -n "$pid" ]] || return 0
    if kill -0 "$pid" 2>/dev/null; then
        kill -TERM -- "-$pid" 2>/dev/null || kill -TERM "$pid" 2>/dev/null || true
        local attempt
        for attempt in {1..20}; do
            kill -0 "$pid" 2>/dev/null || break
            sleep 0.05
        done
        kill -KILL -- "-$pid" 2>/dev/null || kill -KILL "$pid" 2>/dev/null || true
    fi
    wait "$pid" 2>/dev/null || true
}

sample_process_tree() {
    ps -eo pid=,ppid=,rss= | awk -v root="$1" '
        { pid[NR] = $1; ppid[NR] = $2; rss[NR] = $3 }
        END {
            queue[1] = root
            head = 1
            tail = 1
            count = 0
            total_kb = 0
            while (head <= tail) {
                current = queue[head++]
                for (i = 1; i <= NR; i++) {
                    if (ppid[i] == current && !(pid[i] in seen)) {
                        seen[pid[i]] = 1
                        queue[++tail] = pid[i]
                        count++
                        total_kb += rss[i]
                    }
                }
            }
            printf "%d %d\n", count, total_kb * 1024
        }
    '
}

TTW_MEDIAN_US=""
TTW_SAMPLES_US_CSV=""
TTW_ATTEMPTED=0
TTW_FOUND=0

measure_time_to_window() {
    local executable="$1"
    local title="$2"
    local runs="$3"
    local target="$4"
    local -a samples=()
    local i start_us end_us deadline_us log_file pid wid
    TTW_MEDIAN_US=""
    TTW_SAMPLES_US_CSV=""
    TTW_ATTEMPTED="$runs"
    TTW_FOUND=0
    for ((i = 1; i <= runs; i++)); do
        log_file="$LOG_DIR/$target-ttw-$i.log"
        start_us="$(now_us)"
        launch_app "$executable" "$log_file"
        pid="$APP_PID"
        deadline_us=$((start_us + 20 * 1000 * 1000))
        if wid="$(wait_for_window "$pid" "$title" "$deadline_us")"; then
            end_us="$(now_us)"
            samples+=("$((end_us - start_us))")
            unset wid
        fi
        kill_app "$pid"
    done
    TTW_FOUND="${#samples[@]}"
    if ((TTW_FOUND == 0)); then
        return 1
    fi
    TTW_MEDIAN_US="$(printf '%s\n' "${samples[@]}" | sort -n | awk '{ ordered[NR] = $1 } END { print ordered[int(NR / 2) + 1] }')"
    local IFS=,
    TTW_SAMPLES_US_CSV="${samples[*]}"
    return 0
}

WS_BYTES=""
WS_PEAK_BYTES=""
TREE_WS_BYTES=""
CHILD_COUNT=""

measure_working_set() {
    local executable="$1"
    local title="$2"
    local target="$3"
    local wants_tree="$4"
    local log_file="$LOG_DIR/$target-working-set.log"
    local start_us deadline_us pid wid rss_kb hwm_kb tree
    WS_BYTES=""
    WS_PEAK_BYTES=""
    TREE_WS_BYTES=""
    CHILD_COUNT=""
    start_us="$(now_us)"
    launch_app "$executable" "$log_file"
    pid="$APP_PID"
    deadline_us=$((start_us + 20 * 1000 * 1000))
    if ! wid="$(wait_for_window "$pid" "$title" "$deadline_us")"; then
        kill_app "$pid"
        return 1
    fi
    unset wid
    sleep 3
    if ! kill -0 "$pid" 2>/dev/null; then
        kill_app "$pid"
        return 1
    fi
    rss_kb="$(awk '$1 == "VmRSS:" { print $2; exit }' "/proc/$pid/status" 2>/dev/null || true)"
    hwm_kb="$(awk '$1 == "VmHWM:" { print $2; exit }' "/proc/$pid/status" 2>/dev/null || true)"
    if [[ ! "$rss_kb" =~ ^[0-9]+$ || ! "$hwm_kb" =~ ^[0-9]+$ ]]; then
        kill_app "$pid"
        return 1
    fi
    WS_BYTES=$((rss_kb * 1024))
    WS_PEAK_BYTES=$((hwm_kb * 1024))
    if [[ "$wants_tree" == "1" ]]; then
        tree="$(sample_process_tree "$pid")"
        CHILD_COUNT="${tree%% *}"
        TREE_WS_BYTES=$((${tree##* } + WS_BYTES))
    else
        CHILD_COUNT=0
    fi
    kill_app "$pid"
    return 0
}

record_result() {
    printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' \
        "$1" "$2" "${3:-}" "${4:-}" "${5:-}" "${6:-}" "${7:-}" \
        "${8:-}" "${9:-}" "${10:-}" "${11:-}" "$(target_note "$1")" \
        "$(target_runtime "$1")" >>"$RESULTS_TSV"
}

FAILED=0
for target in "${SELECTED_TARGETS[@]}"; do
    echo "== $target =="
    if skip_reason="$(target_skip_reason "$target")"; then
        echo "  not-run (optional comparator unavailable: $skip_reason)"
        record_result "$target" "not-run (optional comparator unavailable: $skip_reason)" \
            "" "" "" 0 0 "" "" "" "" 0
        continue
    fi
    if ((SKIP_BUILD == 0)); then
        if ! build_target "$target"; then
            echo "  build failed"
            record_result "$target" "build-failed" "" "" "" 0 0 "" "" "" "" 0
            FAILED=1
            continue
        fi
    fi
    executable="$(target_build_dir "$target")/$(target_exe_rel "$target")"
    if [[ ! -f "$executable" ]]; then
        echo "  not-run (missing exe: $executable)"
        record_result "$target" "not-run (missing exe)" "" "" "" 0 0 "" "" "" "" 0
        FAILED=1
        continue
    fi
    size_bytes="$(stat -c %s "$executable" 2>/dev/null || stat -f %z "$executable" 2>/dev/null || true)"
    title="$(target_title "$target")"
    tree_flag=0
    echo "  size=$size_bytes bytes"
    if measure_time_to_window "$executable" "$title" "$RUNS" "$target"; then
        echo "  time-to-window median=$(awk -v us="$TTW_MEDIAN_US" 'BEGIN { printf "%.1f", us / 1000 }') ms ($TTW_FOUND/$TTW_ATTEMPTED launches)"
    else
        echo "  time-to-window: window not found in any of $RUNS launches"
    fi
    if measure_working_set "$executable" "$title" "$target" "$tree_flag"; then
        echo "  working set=$(awk -v b="$WS_BYTES" 'BEGIN { printf "%.2f", b / 1048576 }') MiB, peak=$(awk -v b="$WS_PEAK_BYTES" 'BEGIN { printf "%.2f", b / 1048576 }') MiB"
    else
        echo "  working set: window not found (or process exited before the 3 s sample)"
    fi
    if ((TTW_FOUND > 0 && ${WS_BYTES:-0} > 0)); then
        status="measured"
    else
        status="window-not-found"
        FAILED=1
    fi
    record_result "$target" "$status" "$size_bytes" "$TTW_MEDIAN_US" \
        "$TTW_SAMPLES_US_CSV" "$TTW_ATTEMPTED" "$TTW_FOUND" "$WS_BYTES" \
        "$WS_PEAK_BYTES" "$TREE_WS_BYTES" "$CHILD_COUNT" 0
done

JSON_PATH="$OUTPUT_DIR/comparison.json"
python3 - "$RESULTS_TSV" "$JSON_PATH" "$LANE" "$RUNS" "$SKIP_BUILD" \
    "$PROFILE_NAME" "$PROFILE_FILE" "$WINDOW_TOOL" "$XVFB_DETECTED" <<'PY'
import datetime
import glob
import json
import os
import platform
import re
import subprocess
import sys
from pathlib import Path

results_path = Path(sys.argv[1])
output_path = Path(sys.argv[2])
lane = sys.argv[3]
runs = int(sys.argv[4])
skip_build = sys.argv[5] == "1"
profile_name_argument = sys.argv[6]
profile_file_argument = sys.argv[7]
window_tool = sys.argv[8]
xvfb_detected = sys.argv[9] == "1"

UTC_NOW = datetime.datetime.now(datetime.timezone.utc)
UTC_TEXT = UTC_NOW.strftime("%Y-%m-%d %H:%M UTC")


def read_text(path):
    try:
        return Path(path).read_text(encoding="utf-8", errors="replace").strip()
    except OSError:
        return ""


def first_line(command, timeout=5):
    try:
        completed = subprocess.run(
            command, capture_output=True, text=True, timeout=timeout, check=False
        )
    except (OSError, subprocess.SubprocessError):
        return None
    lines = completed.stdout.strip().splitlines()
    return lines[0].strip() if lines else None


def int_or_none(value):
    if value is None or value == "":
        return None
    try:
        return int(value)
    except (TypeError, ValueError):
        return None


def float_or_none(value):
    if value is None or value == "":
        return None
    try:
        return float(value)
    except (TypeError, ValueError):
        return None


def parse_os_release():
    fields = {}
    for line in read_text("/etc/os-release").splitlines():
        if "=" not in line:
            continue
        key, value = line.split("=", 1)
        fields[key] = value.strip().strip('"')
    if not fields:
        return None
    return {
        "id": fields.get("ID"),
        "version_id": fields.get("VERSION_ID"),
        "pretty_name": fields.get("PRETTY_NAME"),
    }


def cpu_model():
    for line in read_text("/proc/cpuinfo").splitlines():
        lower = line.lower()
        if lower.startswith("model name") or lower.startswith("hardware"):
            _, _, value = line.partition(":")
            value = value.strip()
            if value:
                return value
    return None


def memory_total_bytes():
    for line in read_text("/proc/meminfo").splitlines():
        if line.startswith("MemTotal:"):
            parts = line.split()
            if len(parts) >= 2 and parts[1].isdigit():
                return int(parts[1]) * 1024
    return None


def load_average():
    parts = read_text("/proc/loadavg").split()
    if len(parts) < 3:
        return None
    try:
        return {
            "one": float(parts[0]),
            "five": float(parts[1]),
            "fifteen": float(parts[2]),
        }
    except ValueError:
        return None


def pressure_cpu():
    text = read_text("/proc/pressure/cpu")
    if not text:
        return None
    for line in text.splitlines():
        if line.startswith("some "):
            values = {}
            for token in line.split()[1:]:
                if "=" in token:
                    key, value = token.split("=", 1)
                    values[key] = value
            return values
    return None


def cpu_governors():
    governors = set()
    for path in glob.glob("/sys/devices/system/cpu/cpu[0-9]*/cpufreq/scaling_governor"):
        value = read_text(path)
        if value:
            governors.add(value)
    return sorted(governors)


def smt_active():
    value = read_text("/sys/devices/system/cpu/smt/active")
    if value in {"0", "1"}:
        return value == "1"
    return None


def turbo_state():
    no_turbo = read_text("/sys/devices/system/cpu/intel_pstate/no_turbo")
    if no_turbo in {"0", "1"}:
        return "disabled" if no_turbo == "1" else "enabled"
    return "unknown"


def process_snapshot():
    try:
        completed = subprocess.run(
            ["ps", "-eo", "pid=,ppid=,comm=,%cpu=,rss="],
            capture_output=True,
            text=True,
            timeout=5,
            check=False,
        )
    except (OSError, subprocess.SubprocessError):
        return []
    processes = []
    for line in completed.stdout.splitlines():
        fields = line.split(None, 4)
        if len(fields) < 5:
            continue
        try:
            pid = int(fields[0])
            ppid = int(fields[1])
            cpu_percent = float(fields[3])
            rss_kb = int(fields[4])
        except ValueError:
            continue
        processes.append(
            {
                "pid": pid,
                "ppid": ppid,
                "comm": fields[2],
                "cpu_percent": cpu_percent,
                "rss_bytes": rss_kb * 1024,
            }
        )
    return processes


def process_count():
    try:
        return len([entry for entry in os.listdir("/proc") if entry.isdigit()])
    except OSError:
        return None


def command_line(pid):
    try:
        raw = Path(f"/proc/{pid}/cmdline").read_bytes()
    except OSError:
        return ""
    return raw.replace(b"\0", b" ").decode("utf-8", errors="replace").strip()


BENCHMARK_COMMS = {
    "cargo",
    "rustc",
    "rustdoc",
    "cargo-nextest",
    "criterion",
    "electron",
    "node",
}
BENCHMARK_COMMAND_MARKERS = (
    "scripts/benchmarks",
    "cargo build",
    "cargo test",
    "cargo bench",
    "cargo run",
    "run_comparison",
    "criterion",
)


def ancestor_pids():
    """This process and its full parent chain (the runner's own invocation)."""
    pids = set()
    pid = os.getpid()
    while pid and pid not in pids:
        pids.add(pid)
        try:
            stat = read_text(f"/proc/{pid}/stat")
            pid = int(stat.rsplit(")", 1)[1].split()[1])
        except (OSError, IndexError, ValueError):
            break
    return pids


def process_inventory():
    processes = process_snapshot()
    own_pids = ancestor_pids()
    candidates = [
        process for process in processes if process["pid"] not in own_pids
    ]
    top_cpu = sorted(
        candidates, key=lambda item: (-item["cpu_percent"], -item["rss_bytes"])
    )[:8]
    competing = []
    for process in candidates:
        command = command_line(process["pid"])
        if process["comm"].lower() in BENCHMARK_COMMS or any(
            marker in command for marker in BENCHMARK_COMMAND_MARKERS
        ):
            entry = dict(process)
            entry["command"] = command
            competing.append(entry)
    competing.sort(key=lambda item: (-item["cpu_percent"], item["pid"]))
    return {
        "process_count": process_count(),
        "other_processes": max(len(processes) - len(own_pids), 0),
        "top_cpu_processes": top_cpu,
        "competing_benchmark_process_count": len(competing),
        "competing_benchmark_processes": competing[:8],
    }


def display_metadata():
    dimensions = None
    vendor = None
    try:
        completed = subprocess.run(
            ["xdpyinfo"], capture_output=True, text=True, timeout=3, check=False
        )
        output = completed.stdout
    except (OSError, subprocess.SubprocessError):
        output = ""
    match = re.search(r"^\s*dimensions:\s*(\S+)", output, re.MULTILINE)
    if match:
        dimensions = match.group(1)
    match = re.search(r"^\s*vendor string:\s*(.+)$", output, re.MULTILINE)
    if match:
        vendor = match.group(1).strip()
    if xvfb_detected:
        server = "xvfb-x11"
    elif os.environ.get("WAYLAND_DISPLAY"):
        server = "wayland"
    elif os.environ.get("DISPLAY"):
        server = "x11"
    else:
        server = "none"
    return {
        "server": server,
        "DISPLAY": os.environ.get("DISPLAY"),
        "WAYLAND_DISPLAY": os.environ.get("WAYLAND_DISPLAY"),
        "XDG_SESSION_TYPE": os.environ.get("XDG_SESSION_TYPE"),
        "window_tool": window_tool,
        "gdk_backend": os.environ.get("GDK_BACKEND"),
        "gsk_renderer": os.environ.get("GSK_RENDERER"),
        "libgl_always_software": os.environ.get("LIBGL_ALWAYS_SOFTWARE"),
        "xvfb_detected": xvfb_detected,
        "x_dimensions": dimensions,
        "x_vendor": vendor,
    }


def parse_results():
    results = []
    if not results_path.exists():
        return results
    for line in results_path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        fields = line.split("\t")
        if len(fields) < 13:
            raise SystemExit(f"malformed result row: {line!r}")
        (
            name,
            status,
            size_bytes,
            ttw_median_us,
            ttw_samples_us,
            ttw_attempted,
            ttw_found,
            ws_bytes,
            peak_ws_bytes,
            tree_ws_bytes,
            child_count,
            note,
            runtime,
        ) = fields
        size_value = int_or_none(size_bytes)
        median_value = int_or_none(ttw_median_us)
        samples = [
            int(value)
            for value in ttw_samples_us.split(",")
            if value.strip().lstrip("-").isdigit()
        ]
        result = {
            "name": name,
            "status": status,
            "size_bytes": size_value,
            "size_mib": round(size_value / 1048576.0, 2)
            if size_value is not None
            else None,
            "time_to_window": {
                "median_ms": round(median_value / 1000.0, 1)
                if median_value is not None
                else None,
                "samples_ms": [round(value / 1000.0, 1) for value in samples],
                "launches_attempted": int_or_none(ttw_attempted),
                "launches_found": int_or_none(ttw_found),
            }
            if median_value is not None or samples
            else None,
            "working_set": {
                "working_set_bytes": int_or_none(ws_bytes),
                "peak_working_set_bytes": int_or_none(peak_ws_bytes),
                "tree_working_set_bytes": int_or_none(tree_ws_bytes),
                "child_count": int_or_none(child_count),
                "sampled_after_show_seconds": 3,
            }
            if int_or_none(ws_bytes) is not None
            else None,
            "note": note,
            "runtime": runtime,
            "lane": lane,
            "cross_os_comparable": False,
        }
        results.append(result)
    return results


def load_declared_profile():
    if not profile_file_argument:
        return None
    with open(profile_file_argument, encoding="utf-8") as handle:
        document = json.load(handle)
    if not isinstance(document, dict):
        raise SystemExit("host profile must be a JSON object")
    return document


declared_profile = load_declared_profile()
expectations = {}
if isinstance(declared_profile, dict):
    candidate = declared_profile.get("expectations")
    if isinstance(candidate, dict):
        expectations = candidate

max_load1_per_cpu = float(expectations.get("max_load1_per_cpu", 0.10))
max_competing = int(expectations.get("max_competing_benchmark_processes", 0))
required_governor = str(expectations.get("cpu_governor", "performance"))
load = load_average()
logical_processors = os.cpu_count()
load1_per_cpu = (
    round(load["one"] / logical_processors, 3)
    if load and logical_processors
    else None
)
governors = cpu_governors()
inventory = process_inventory()
reasons = []
if load1_per_cpu is None:
    reasons.append("load average unavailable")
elif load1_per_cpu > max_load1_per_cpu:
    reasons.append(
        f"load1/cpu {load1_per_cpu} exceeds {max_load1_per_cpu}"
    )
if inventory["competing_benchmark_process_count"] > max_competing:
    reasons.append(
        "competing benchmark/build processes: "
        f"{inventory['competing_benchmark_process_count']} > {max_competing}"
    )
if not governors:
    reasons.append("CPU governor unavailable")
elif required_governor and any(value != required_governor for value in governors):
    reasons.append(
        f"CPU governor {governors} is not '{required_governor}'"
    )

if not reasons:
    assessment = "quiesced"
elif (load1_per_cpu is not None and load1_per_cpu > 0.50) or (
    inventory["competing_benchmark_process_count"] > 0
):
    assessment = "loaded"
else:
    assessment = "intermediate"

recorded_label = (
    assessment if profile_name_argument == "auto" else profile_name_argument
)
profile = {
    "declared_name": declared_profile.get("name") if declared_profile else None,
    "declared_source": profile_file_argument or None,
    "recorded_label": recorded_label,
    "assessment": assessment,
    "assessment_reasons": reasons,
    "thresholds": {
        "max_load1_per_cpu": max_load1_per_cpu,
        "max_competing_benchmark_processes": max_competing,
        "cpu_governor": required_governor,
    },
    "observed": {
        "load_average": load,
        "load1_per_cpu": load1_per_cpu,
        "logical_processors": logical_processors,
        "cpu_governors": governors,
        "smt_active": smt_active(),
        "turbo_state": turbo_state(),
        "cpu_pressure_some": pressure_cpu(),
        "process_count": inventory["process_count"],
        "other_processes": inventory["other_processes"],
        "competing_benchmark_process_count": inventory[
            "competing_benchmark_process_count"
        ],
        "competing_benchmark_processes": inventory[
            "competing_benchmark_processes"
        ],
        "top_cpu_processes": inventory["top_cpu_processes"],
        "display": display_metadata(),
        "captured_at_utc": UTC_TEXT,
    },
    "note": (
        "Wall-clock cells are advisory unless assessment is 'quiesced'; "
        "the assessment is derived from observed load, not from the label."
    ),
}

host = {
    "lane": lane,
    "hostname": platform.node() or None,
    "os": platform.system(),
    "os_release": parse_os_release(),
    "kernel": platform.release(),
    "arch": platform.machine(),
    "cpu_model": cpu_model(),
    "logical_processors": logical_processors,
    "memory_total_bytes": memory_total_bytes(),
    "rustc": first_line(["rustc", "--version"]),
    "cargo": first_line(["cargo", "--version"]),
    "load_average": load,
    "load1_per_cpu": load1_per_cpu,
    "cpu_governors": governors,
    "smt_active": smt_active(),
    "turbo_state": turbo_state(),
    "cpu_pressure_some": pressure_cpu(),
    "process_count": inventory["process_count"],
    "other_processes": inventory["other_processes"],
    "top_cpu_processes": inventory["top_cpu_processes"],
    "competing_benchmark_process_count": inventory[
        "competing_benchmark_process_count"
    ],
    "competing_benchmark_processes": inventory["competing_benchmark_processes"],
    "display": display_metadata(),
    "captured_at_utc": UTC_TEXT,
    "profile": profile,
}

document = {
    "schema": "native-gui-bench-comparison/v1",
    "lane": lane,
    "generated_at_utc": UTC_TEXT,
    "host": host,
    "protocol": {
        "release_build": True,
        "build_skipped": skip_build,
        "cold_launches": runs,
        "time_to_window": (
            "median of cold launches from process start until the app's own "
            "visible top-level window appears (discovered by process id)"
        ),
        "working_set": (
            "VmRSS sampled 3 s after the window appears; peak is VmHWM; "
            "child tree is summed RSS when a target requests it"
        ),
        "working_set_sample_delay_seconds": 3,
        "window_timeout_seconds": 20,
        "window_discovery": f"{window_tool} by process id on X11",
        "source_script": "scripts/benchmarks/run_comparison.sh",
        "windows_sibling": "scripts/benchmarks/run_comparison.ps1",
    },
    "comparability": {
        "within_lane": "comparable",
        "across_os": "not-comparable",
        "cross_os_note": (
            "Do not combine linux-gtk, macos-cocoa, or Windows cells into one "
            "series. OS scheduling, display/compositor path, allocator, and "
            "system runtimes differ enough that cross-OS differences are not "
            "measurements of framework cost."
        ),
        "cell_labels": {"cross_os_comparable": False},
    },
    "results": parse_results(),
}

output_path.parent.mkdir(parents=True, exist_ok=True)
output_path.write_text(json.dumps(document, indent=2) + "\n", encoding="utf-8")
PY

echo
echo "wrote $JSON_PATH"
echo "logs: $LOG_DIR"
if ((FAILED)); then
    echo "one or more selected targets did not produce both a time-to-window median and a 3 s working-set sample" >&2
    exit 1
fi
exit 0
