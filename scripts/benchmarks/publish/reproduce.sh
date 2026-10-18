#!/usr/bin/env bash
# Reproduce one published benchmark cell (BENCH-021 / B-1240).
#
# Every immutable artifact is re-hashed against the bundle manifest, the local
# host is compared with the bundle's declared host, and a mismatch produces a
# `not-comparable` record instead of a misleading rerun. Pass --run to execute
# the bundle's allow-listed reproduction command when the host matches.
#
# Usage:
#   scripts/benchmarks/publish/reproduce.sh <bundle-id> [--claim <selector>]
#       [--run] [--out <evidence.json>]
#
# Examples:
#   scripts/benchmarks/publish/reproduce.sh biz-003-bare-window-2026-09-25
#   scripts/benchmarks/publish/reproduce.sh biz-003-bare-window-2026-09-25 \
#       --claim time-to-window --run --out target/reproduction.json
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"

if [[ $# -lt 1 ]]; then
  sed -n '2,16p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
  exit 2
fi

BUNDLE_ID="$1"
shift

exec python3 "${ROOT_DIR}/scripts/benchmarks/publish/reproduce.py" \
  --repo-root "${ROOT_DIR}" --bundle-id "${BUNDLE_ID}" "$@"
