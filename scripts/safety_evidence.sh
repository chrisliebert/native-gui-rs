#!/usr/bin/env bash
# RBE-001 formal safety evidence (backlog B-462).
#
# Runs the host-runnable lanes and writes one log per lane plus a summary:
#   miri-lib    Miri over the default-feature lib tests (core + Mock backend)
#   asan-gtk    AddressSanitizer over the gtk-backend lib tests
#   ubsan-gtk   documented skip: rustc has no UBSan; UB coverage comes from Miri
#   lsan-gtk    LeakSanitizer over the gtk-backend lib tests
#   tsan-async  ThreadSanitizer over the async_ui (UiProxy) lib tests
#
# Lanes that need another OS report a skip note and are expected to run in
# per-OS CI jobs (win32-asan); see docs/safety-evidence.md.
#
# Lanes use cargo-nextest when it is installed (process-per-test isolation and
# parallelism; the CI runner has it) and fall back to serial cargo invocations
# otherwise. LANE_TIMEOUT (default 3600 s) caps every lane.
#
# Usage: scripts/safety_evidence.sh [lane ...]   # default: all host lanes
# Evidence is written to target/safety-evidence/ (git-ignored) and published
# in docs/safety-evidence.md.

set -euo pipefail

cd "$(dirname "$0")/.."

# rustup/cargo tools can live outside the interactive PATH (AGENTS.md gotcha);
# make the cargo home bin directory visible for `cargo nextest` discovery.
export PATH="${CARGO_HOME:-$HOME/.cargo}/bin:$PATH"

OUT="target/safety-evidence"
mkdir -p "$OUT"

HOST_TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
SAN_TARGET_DIR="$OUT/target"
MIRI_TARGET_DIR="$OUT/target-miri"

# GTK lanes need a display server: use the live session when one is present
# (as the XFCE4 capture lane does), otherwise fall back to xvfb-run (as CI
# does), otherwise the lane is skipped with a note.
declare -a DISPLAY_CMD=()
if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ]; then
  if command -v xvfb-run >/dev/null 2>&1; then
    DISPLAY_CMD=(xvfb-run -a)
  fi
fi

{
  echo "host: $HOST_TRIPLE"
  echo "stable: $(rustc -V)"
  echo "nightly: $(cargo +nightly -V)"
  echo "miri: $(cargo +nightly miri -V 2>/dev/null || echo 'not installed')"
} > "$OUT/toolchain.txt"

lanes=("$@")
if [ "${#lanes[@]}" -eq 0 ]; then
  lanes=(miri-lib asan-gtk ubsan-gtk lsan-gtk tsan-async)
fi

declare -a results=()
status=0

run() {
  local lane="$1"
  shift
  local log="$OUT/$lane.log"
  echo "== lane: $lane =="
  local rc=0
  "$@" < /dev/null > "$log" 2>&1 || rc=$?
  case "$rc" in
    0) results+=("$lane: PASS"); echo "   PASS (log: $log)" ;;
    125) results+=("$lane: SKIPPED"); echo "   SKIPPED (log: $log)" ;;
    *) results+=("$lane: FAIL rc=$rc"); status=1; echo "   FAIL rc=$rc (log: $log)" ;;
  esac
}

miri_lib() {
  # cargo-miri needs `rust-src`; install it up front so it never prompts
  # interactively (stdin is /dev/null inside `run`).
  rustup +nightly component add rust-src
  if cargo nextest --version >/dev/null 2>&1; then
    # Process-per-test and in parallel; raster-heavy tests dominate the lane,
    # so LANE_TIMEOUT is the practical bound.
    CARGO_TARGET_DIR="$MIRI_TARGET_DIR" timeout "${LANE_TIMEOUT:-3600}" \
      cargo +nightly miri nextest run --lib --no-fail-fast
  else
    CARGO_TARGET_DIR="$MIRI_TARGET_DIR" timeout "${LANE_TIMEOUT:-3600}" \
      cargo +nightly miri test --lib
  fi
}

# GTK lanes: gtk4-rs forbids initializing GTK from two different threads, and
# libtest runs every test on its own thread, so the `backend::linux_gtk::tests`
# cases must each run in a fresh process (CI gets the same isolation from
# nextest). Phase 1 runs everything else in one process; phase 2 loops the GTK
# tests one process each.
gtk_suite() { # $1 = sanitizer
  local san="$1" rc=0

  if cargo nextest --version >/dev/null 2>&1; then
    # nextest gives every test its own process (the isolation gtk4-rs
    # requires) and runs them in parallel.
    RUSTFLAGS="-Zsanitizer=$san" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
      "${DISPLAY_CMD[@]}" timeout "${LANE_TIMEOUT:-3600}" \
      cargo +nightly nextest run --target "$HOST_TRIPLE" --features gtk-backend --lib --no-fail-fast
    return $?
  fi

  RUSTFLAGS="-Zsanitizer=$san" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
    "${DISPLAY_CMD[@]}" cargo +nightly test --target "$HOST_TRIPLE" --features gtk-backend --lib \
    -- --skip linux_gtk::tests || rc=1

  local names
  names="$(RUSTFLAGS="-Zsanitizer=$san" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
    cargo +nightly test --target "$HOST_TRIPLE" --features gtk-backend --lib \
    -- --list --format terse | sed -n 's/: test$//p' | grep '^backend::linux_gtk::tests::' || true)"
  if [ -z "$names" ]; then
    echo "no backend::linux_gtk::tests entries listed" >&2
    return 1
  fi
  local ran=0 passed=0
  while IFS= read -r test_name; do
    ran=$((ran + 1))
    if RUSTFLAGS="-Zsanitizer=$san" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
      "${DISPLAY_CMD[@]}" cargo +nightly test --target "$HOST_TRIPLE" --features gtk-backend --lib \
      -- --exact "$test_name"; then
      passed=$((passed + 1))
    else
      rc=1
    fi
  done <<< "$names"
  echo "gtk phase 2: $passed/$ran linux_gtk tests passed (one process each)"
  return "$rc"
}

gated_gtk_test() { # $1 = sanitizer
  if [ -z "${DISPLAY:-}" ] && [ -z "${WAYLAND_DISPLAY:-}" ] && [ "${#DISPLAY_CMD[@]}" -eq 0 ]; then
    echo "no display and no xvfb-run; GTK lanes cannot run on this host" >&2
    return 125
  fi
  gtk_suite "$1"
}

asan_gtk()  { ASAN_OPTIONS="detect_leaks=0" gated_gtk_test address; }
ubsan_gtk() {
  # rustc exposes no UBSan sanitizer (`-Zsanitizer=undefined` is rejected), so
  # this lane is an explicit, documented skip. Undefined-behavior coverage
  # comes from the miri-lib lane; see docs/safety-evidence.md.
  echo "rustc has no UBSan (-Zsanitizer=undefined is not a supported sanitizer)." >&2
  echo "Undefined-behavior coverage is provided by the miri-lib lane." >&2
  return 125
}
lsan_gtk()  {
  # System-library init caches (fontconfig, Pango, GTK type registration) are
  # process-lifetime allocations the GTK stack never frees; keep the lane
  # focused on leaks whose stacks are not attributable to those libraries.
  LSAN_OPTIONS="suppressions=$PWD/scripts/lsan_suppressions.txt" gated_gtk_test leak
}

tsan_async() {
  # TSan requires an instrumented standard library; -Zbuild-std rebuilds std
  # and the dependency graph with the sanitizer (needs the rust-src component).
  rustup +nightly component add rust-src
  RUSTFLAGS="-Zsanitizer=thread" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
    timeout "${LANE_TIMEOUT:-3600}" \
    cargo +nightly test -Zbuild-std --target "$HOST_TRIPLE" --lib -- async
}

win32_asan() {
  echo "lane win32-asan is not runnable on this host ($HOST_TRIPLE)." >&2
  echo "Run the lane on a Windows nightly toolchain (see docs/safety-evidence.md)." >&2
  return 125
}

for lane in "${lanes[@]}"; do
  case "$lane" in
    miri-lib) run "$lane" miri_lib ;;
    asan-gtk) run "$lane" asan_gtk ;;
    ubsan-gtk) run "$lane" ubsan_gtk ;;
    lsan-gtk) run "$lane" lsan_gtk ;;
    tsan-async) run "$lane" tsan_async ;;
    win32-asan) run "$lane" win32_asan ;;
    *)
      echo "unknown lane: $lane" >&2
      exit 2
      ;;
  esac
done

echo
echo "== summary =="
printf '%s\n' "${results[@]}" | tee "$OUT/summary.txt"
exit "$status"
