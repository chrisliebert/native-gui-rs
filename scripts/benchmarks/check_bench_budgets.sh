#!/usr/bin/env bash
# PRD section 8.3 performance-budget enforcement (backlog B-343 / DEFENSE-001b).
#
# Runs the budget-relevant Criterion benchmarks (MockBackend, headless - no
# display server needed) and fails when a measured median exceeds its PRD
# section 8.3 budget:
#
#   - a single widget-graph mutation on a 10,000-node Mock tree  < 100 us
#   - poll_event dispatch                                        < 1 ms
#
# The thresholds are enforced here (CI `bench-budgets` job), not merely
# documented in docs/benchmarks/benchmark-results.md.
#
# Usage:
#   bash scripts/benchmarks/check_bench_budgets.sh              # measure + enforce
#   bash scripts/benchmarks/check_bench_budgets.sh --parse-only FILE
#   bash scripts/benchmarks/check_bench_budgets.sh --self-test
#
# Measurement settings are deliberately short: the budgets carry ~3 orders of
# magnitude of headroom, so a scoped run is enough to prove them on a shared
# host. Medians taken under load are evidence of the margin; they are NOT
# publishable quiesced figures (see docs/benchmarks/benchmark-results.md "Reproducibility").
# The verdict is the median against the budget; the full criterion interval is
# printed so a reviewer sees the spread. Raw capture: target/bench-budget/.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT_DIR"

# id|budget_ns|human budget label
BUDGETS=(
  "mutation/set_text_on_10k_tree|100000|< 100 us (widget-graph mutation, 10k nodes)"
  "mutation/set_background_on_10k_tree|100000|< 100 us (widget-graph mutation, 10k nodes)"
  "event_dispatch/poll_empty_queue|1000000|< 1 ms (poll_event, empty queue)"
  "event_dispatch/poll_one_queued_event|1000000|< 1 ms (poll_event, one queued event)"
)
BENCH_TARGETS=(widget_creation event_dispatch)
BENCH_FILTER='mutation/(set_text_on_10k_tree|set_background_on_10k_tree)|event_dispatch/poll_(empty_queue|one_queued_event)'
MEASURE_ARGS=(--warm-up-time 0.5 --measurement-time 1 --sample-size 20 --noplot)
CAPTURE_PATH="target/bench-budget/last-run.txt"

# --- parsing ---------------------------------------------------------------

# Emits "id|lower|lunit|median|munit|upper|uunit" rows from a criterion capture.
parse_criterion_rows() {
  # Strip ANSI escapes defensively (criterion colourises on a TTY).
  sed -e 's/\x1b\[[0-9;]*[A-Za-z]//g' "$1" | awk '
    /^[A-Za-z0-9_]+[A-Za-z0-9_\/-]*[\/][A-Za-z0-9_\/-]*[ \t]*$/ { id=$1; next }
    /time:[ \t]*\[/ {
      line=$0
      sub(/.*\[/, "", line)
      sub(/\].*/, "", line)
      n=split(line, field, /[ \t]+/)
      if (n >= 6 && id != "") {
        print id "|" field[1] "|" field[2] "|" field[3] "|" field[4] "|" field[5] "|" field[6]
      }
      id=""
    }
  '
}

# value + unit -> nanoseconds (printed as a float).
to_ns() {
  local value="$1" unit="$2"
  case "$unit" in
    ns) awk -v v="$value" 'BEGIN { printf "%.3f", v }' ;;
    us | µs | μs) awk -v v="$value" 'BEGIN { printf "%.3f", v * 1000 }' ;;
    ms) awk -v v="$value" 'BEGIN { printf "%.3f", v * 1000000 }' ;;
    s) awk -v v="$value" 'BEGIN { printf "%.3f", v * 1000000000 }' ;;
    *) return 1 ;;
  esac
}

# --- checking --------------------------------------------------------------

# Checks a criterion capture against BUDGETS; returns 0 when every budget holds.
check_capture() {
  local capture="$1"
  local rows failures=0 checked=0
  rows="$(parse_criterion_rows "$capture")"

  local entry id budget label row
  for entry in "${BUDGETS[@]}"; do
    IFS='|' read -r id budget label <<<"$entry"
    row="$(printf '%s\n' "$rows" | awk -F'|' -v id="$id" '$1 == id { print; exit }')"
    if [ -z "$row" ]; then
      printf 'FAIL  %-42s no measurement in the capture (renamed benchmark or filter drift)\n' "$id"
      failures=$((failures + 1))
      continue
    fi

    local _ lower lunit median munit upper uunit median_ns
    IFS='|' read -r _ lower lunit median munit upper uunit <<<"$row"
    if ! median_ns="$(to_ns "$median" "$munit")"; then
      printf 'FAIL  %-42s unrecognized time unit %q\n' "$id" "$munit"
      failures=$((failures + 1))
      continue
    fi

    checked=$((checked + 1))
    local verdict="PASS"
    if ! awk -v m="$median_ns" -v b="$budget" 'BEGIN { exit !(m <= b) }'; then
      verdict="FAIL"
      failures=$((failures + 1))
    fi
    printf '%-4s  %-42s median %10s %-3s  budget %-38s [%s %s .. %s %s]\n' \
      "$verdict" "$id" "$median" "$munit" "$label" "$lower" "$lunit" "$upper" "$uunit"
  done

  if [ "$failures" -ne 0 ]; then
    echo "RESULT: FAIL ($failures of ${#BUDGETS[@]} budgets exceeded or unmeasured; $checked measured)"
    return 1
  fi
  echo "RESULT: PASS (all ${#BUDGETS[@]} PRD section 8.3 budgets within threshold)"
  return 0
}

# --- measurement -----------------------------------------------------------

run_benches() {
  local out="$1"
  mkdir -p "$(dirname "$out")"
  local args=(bench --features bench)
  local target
  for target in "${BENCH_TARGETS[@]}"; do
    args+=(--bench "$target")
  done
  args+=(-- "$BENCH_FILTER" "${MEASURE_ARGS[@]}")
  echo "== PRD section 8.3 budget check: cargo ${args[*]} =="
  if ! cargo "${args[@]}" >"$out" 2>&1; then
    echo "check_bench_budgets: cargo bench failed (build or harness error); tail of the capture:" >&2
    tail -n 40 "$out" >&2 || true
    return 1
  fi
}

# --- self-test -------------------------------------------------------------

self_test() {
  local fails=0
  tmp="$(mktemp -d)"
  trap 'rm -rf "${tmp:-}"' EXIT

  write_fixture() { cat >"$tmp/$1"; }

  write_fixture pass.txt <<'EOF'
Benchmarking event_dispatch/poll_empty_queue: Analyzing
event_dispatch/poll_empty_queue
                        time:   [20.100 ns 25.200 ns 30.300 ns]
Benchmarking event_dispatch/poll_one_queued_event: Analyzing
event_dispatch/poll_one_queued_event
                        time:   [50.100 ns 52.200 ns 60.300 ns]
Benchmarking mutation/set_background_on_10k_tree: Analyzing
mutation/set_background_on_10k_tree
                        time:   [20.100 ns 22.200 ns 24.300 ns]
Benchmarking mutation/set_text_on_10k_tree: Analyzing
mutation/set_text_on_10k_tree
                        time:   [100.100 ns 113.200 ns 130.300 ns]
EOF

  # One mutation median blows the 100 us budget, reported in us.
  write_fixture fail_threshold.txt <<'EOF'
event_dispatch/poll_empty_queue
                        time:   [20.100 ns 25.200 ns 30.300 ns]
event_dispatch/poll_one_queued_event
                        time:   [50.100 ns 52.200 ns 60.300 ns]
mutation/set_background_on_10k_tree
                        time:   [20.100 ns 22.200 ns 24.300 ns]
mutation/set_text_on_10k_tree
                        time:   [140.000 us 150.000 us 160.000 us]
EOF

  # poll_one_queued_event never ran (filter drift) - must fail loudly.
  write_fixture missing.txt <<'EOF'
event_dispatch/poll_empty_queue
                        time:   [20.100 ns 25.200 ns 30.300 ns]
mutation/set_background_on_10k_tree
                        time:   [20.100 ns 22.200 ns 24.300 ns]
mutation/set_text_on_10k_tree
                        time:   [100.100 ns 113.200 ns 130.300 ns]
EOF

  # Unknown unit on a matched row - must fail, not be silently ignored.
  write_fixture bad_unit.txt <<'EOF'
event_dispatch/poll_empty_queue
                        time:   [20.100 ns 25.200 ns 30.300 ns]
event_dispatch/poll_one_queued_event
                        time:   [50.100 ns 52.200 ns 60.300 ns]
mutation/set_background_on_10k_tree
                        time:   [20.100 ns 22.200 ns 24.300 ns]
mutation/set_text_on_10k_tree
                        time:   [100.100 wh 113.200 wh 130.300 wh]
EOF

  # ANSI colour codes must be stripped before parsing: colourise every line
  # the parser reads (IDs and time rows) of the pass fixture and re-check.
  # Built with printf/bash (no sed \x escapes) so the fixture also works
  # under BSD sed/awk.
  while IFS= read -r line; do
    case "$line" in
      *time:*) printf '\033[0;34m%s\033[0m\n' "$line" ;;
      event_dispatch/* | mutation/*) printf '\033[0;32m%s\033[0m\n' "$line" ;;
      *) printf '%s\n' "$line" ;;
    esac
  done <"$tmp/pass.txt" >"$tmp/pass_ansi.txt"

  expect() { # name capture expected_rc
    local name="$1" capture="$2" expected_rc="$3" out rc=0
    if out="$(check_capture "$capture" 2>&1)"; then rc=0; else rc=$?; fi
    if [ "$rc" -ne "$expected_rc" ]; then
      echo "self-test: $name FAILED (exit $rc, expected $expected_rc)"
      printf '%s\n' "$out"
      fails=$((fails + 1))
    else
      echo "self-test: $name ok (exit $rc)"
    fi
    LAST_OUT="$out"
  }

  expect pass "$tmp/pass.txt" 0
  [[ "$LAST_OUT" == *"RESULT: PASS"* ]] || { echo "self-test: pass fixture did not report PASS"; fails=$((fails + 1)); }

  expect fail_threshold "$tmp/fail_threshold.txt" 1
  [[ "$LAST_OUT" == *"FAIL"*"mutation/set_text_on_10k_tree"* ]] || { echo "self-test: threshold fixture did not flag the mutation"; fails=$((fails + 1)); }
  [[ "$LAST_OUT" == *"150.000 us"* ]] || { echo "self-test: threshold fixture did not print the us median"; fails=$((fails + 1)); }

  expect missing "$tmp/missing.txt" 1
  [[ "$LAST_OUT" == *"no measurement"* ]] || { echo "self-test: missing fixture did not report the gap"; fails=$((fails + 1)); }

  expect bad_unit "$tmp/bad_unit.txt" 1
  [[ "$LAST_OUT" == *"unrecognized time unit"* ]] || { echo "self-test: bad-unit fixture did not report the unit"; fails=$((fails + 1)); }

  expect pass_ansi "$tmp/pass_ansi.txt" 0

  if [ "$fails" -ne 0 ]; then
    echo "self-test: FAILED ($fails failures)"
    return 1
  fi
  echo "self-test: PASS (5/5 fixtures)"
  return 0
}

# --- entry point -----------------------------------------------------------

case "${1:-}" in
  --self-test)
    self_test
    ;;
  --parse-only)
    [ "$#" -ge 2 ] || { echo "usage: $0 --parse-only FILE" >&2; exit 2; }
    check_capture "$2"
    ;;
  "")
    run_benches "$CAPTURE_PATH"
    echo "raw capture: $CAPTURE_PATH"
    check_capture "$CAPTURE_PATH"
    ;;
  *)
    echo "usage: $0 [--self-test | --parse-only FILE]" >&2
    exit 2
    ;;
esac
