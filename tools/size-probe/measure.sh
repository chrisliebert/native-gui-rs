#!/usr/bin/env bash
# Size probe runner and budget guardrail (B-826 / LEAN-P5).
# Builds the hello-button probe app in release profile with --no-default-features,
# checks binary size against committed budgets, and exits non-zero if over budget by >5%.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
python3 "$SCRIPT_DIR/measure.py" "$@"
