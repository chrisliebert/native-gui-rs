#!/usr/bin/env bash
set -euo pipefail

# Historical records, migration compatibility, the concurrent B-705/B-737/
# B-816 lanes, and explicit compatibility/tooling tests have scoped exceptions.
matches=$(git grep -n -I -E 'native-gui-rs|native_gui_rs|nativegui_rs|native_gui-rs' -- \
  ':!scripts/check_legacy_branding.sh' \
  ':!CHANGELOG.md' ':!Cargo.lock' \
  ':!docs/backlog.md' ':!docs/archive/**' ':!docs/defense/**' ':!docs/roadmaps/**' \
  ':!.agents/skills/**' ':!.github/skills/**' \
  ':!scripts/archive/**' ':!.copilot-tracking/research/**' \
  ':!book/meta/defense-*' ':!book/appendices/ap-f-book-maintenance.md' \
  ':!book/meta/polish-log.md' ':!blog/posts/**' ':!docs/decisions/rename-001-native-gui-surfaces.md' \
  ':!src/ui.rs' ':!src/events.rs' ':!src/backend/**' ':!crates/native-gui-gtk/**' \
  ':!examples/common/csv_editor/**' ':!apps/native-gui-examples/examples/common/csv_editor/**' \
  ':!tests/csv_interaction.rs' ':!apps/native-gui-examples/tests/csv_interaction.rs' \
  || true)

# Keep the real repository URL intact while checking every other occurrence.
violations=$(printf '%s\n' "$matches" |
  grep -P '(?<!https://github\.com/chrisliebert/)(?<!github\.com/chrisliebert/)native-gui-rs|native_gui_rs|nativegui_rs|native_gui-rs' |
  awk -F: '
    $1 == "README.md" && $0 ~ /formerly.*native-gui-rs/ { next }
    $1 == "tools/mcp/src/verify.rs" && $3 ~ /Compiling native-gui-rs v0\.1\.1/ { next }
    $1 == "tests/compatibility_shim.rs" && $3 ~ /^ *native_gui_rs$/ { next }
    $1 == "scripts/check_dx_metrics.py" && $0 ~ /native-gui-rs/ { next }
    $1 == "scripts/check_dx_metrics_test.py" && $0 ~ /native-gui-rs/ { next }
    $1 == "scripts/go_live_status.py" && $0 ~ /native-gui-rs/ { next }
    $1 == "starter-template/Cargo.toml" && $0 ~ /native-gui-rs/ { next }
    $1 == "starter-template/README.md" && $0 ~ /native-gui-rs/ { next }
    $1 == "tools/mcp/README.md" && $0 ~ /native-gui-rs/ { next }
    $1 == "tools/python-mcp-server/README.md" && $0 ~ /native-gui-rs/ { next }
    $1 == "docs/guides/embedding-native-gui.md" && $0 ~ /native-gui-rs/ { next }
    { print }
  ' || true)

if [[ -n "$violations" ]]; then
  printf 'Unapproved legacy branding references remain:\n%s\n' "$violations" >&2
  exit 1
fi

printf 'No unapproved legacy branding references found.\n'
