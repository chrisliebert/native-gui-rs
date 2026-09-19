#!/usr/bin/env bash
# RBE-001 formal safety evidence (backlog B-462).
#
# Runs the host-runnable lanes and writes one log per lane plus a summary:
#   miri-lib    Miri over the default-feature lib tests (core + Mock backend)
#   asan-gtk    AddressSanitizer over the gtk-backend lib tests
#   ubsan-gtk   UndefinedBehaviorSanitizer over the gtk-backend lib tests
#   lsan-gtk    LeakSanitizer over the gtk-backend lib tests
#   tsan-async  ThreadSanitizer over the async_ui (UiProxy) lib tests
#
# Lanes that need another OS report a skip note and are expected to run in
# per-OS CI jobs (win32-asan); see docs/safety-evidence.md.
#
# Usage: scripts/safety_evidence.sh [lane ...]   # default: all host lanes
# Evidence is written to target/safety-evidence/ (git-ignored) and published
# in docs/safety-evidence.md.

set -euo pipefail

cd "$(dirname "$0")/.."

OUT="target/safety-evidence"
mkdir -p "$OUT"

HOST_TRIPLE="$(rustc -vV | sed -n 's/^host: //p')"
SAN_TARGET_DIR="$OUT/target"
MIRI_TARGET_DIR="$OUT/target-miri"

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
  "$@" > "$log" 2>&1 || rc=$?
  case "$rc" in
    0) results+=("$lane: PASS"); echo "   PASS (log: $log)" ;;
    125) results+=("$lane: SKIPPED"); echo "   SKIPPED (log: $log)" ;;
    *) results+=("$lane: FAIL rc=$rc"); status=1; echo "   FAIL rc=$rc (log: $log)" ;;
  esac
}

miri_lib() {
  CARGO_TARGET_DIR="$MIRI_TARGET_DIR" cargo +nightly miri test --lib
}

gated_gtk_test() { # $1 = sanitizer
  RUSTFLAGS="-Zsanitizer=$1" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
    cargo +nightly test --target "$HOST_TRIPLE" --features gtk-backend --lib
}

asan_gtk()  { ASAN_OPTIONS="detect_leaks=0" gated_gtk_test address; }
ubsan_gtk() { gated_gtk_test undefined; }
lsan_gtk()  { gated_gtk_test leak; }

tsan_async() {
  RUSTFLAGS="-Zsanitizer=thread" CARGO_TARGET_DIR="$SAN_TARGET_DIR" \
    cargo +nightly test --target "$HOST_TRIPLE" --lib -- async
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
