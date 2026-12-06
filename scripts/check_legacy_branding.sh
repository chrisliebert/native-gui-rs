#!/usr/bin/env bash
set -euo pipefail

# Historical records, migration compatibility, and explicit compatibility/tooling tests have scoped exceptions.
matches=$(git grep -n -I -E 'native-gui-rs|native_gui_rs|nativegui_rs|native_gui-rs' -- \
  ':!scripts/check_legacy_branding.sh' \
  ':!CHANGELOG.md' ':!Cargo.lock' \
  ':!docs/backlog.md' ':!docs/backlog-archive.md' ':!docs/archive/**' ':!docs/defense/**' ':!docs/roadmaps/**' \
  ':!.agents/skills/**' ':!.github/skills/**' \
  ':!.copilot-tracking/research/**' \
  ':!book/meta/defense-*' ':!book/appendices/ap-f-book-maintenance.md' \
  ':!book/meta/polish-log.md' ':!blog/posts/**' ':!docs/decisions/rename-001-native-gui-surfaces.md' \
  ':!src/ui.rs' ':!src/events.rs' ':!src/backend/**' ':!crates/native-gui-gtk/**' \
  ':!examples/common/csv_editor/**' ':!apps/native-gui-examples/examples/common/csv_editor/**' \
  ':!tests/csv_interaction.rs' ':!apps/native-gui-examples/tests/csv_interaction.rs' \
  || true)

# Keep the real repository URL intact while checking every other occurrence.
# Use Python rather than GNU `grep -P` so macOS BSD grep never errors out or gets masked.
violations=$(printf '%s\n' "$matches" | python3 -c '
import re, sys

pattern = re.compile(
    r"(?<!https://github\.com/chrisliebert/)(?<!github\.com/chrisliebert/)(?<!raw\.githubusercontent\.com/chrisliebert/)native-gui-rs"
    r"|native_gui_rs|nativegui_rs|native_gui-rs"
)
doc_exceptions = {
    "scripts/check_dx_metrics.py",
    "scripts/check_dx_metrics_test.py",
    "scripts/go_live_status.py",
    "scripts/sync_crate_docs.py",
    "starter-template/Cargo.toml",
    "starter-template/README.md",
    "tools/mcp/README.md",
    "docs/guides/embedding-native-gui.md",
}

for raw in sys.stdin:
    line = raw.rstrip("\r\n")
    if not line or not pattern.search(line):
        continue
    parts = line.split(":", 2)
    path = parts[0] if len(parts) >= 1 else ""
    text = parts[2] if len(parts) >= 3 else ""
    if path == "README.md" and re.search(r"formerly.*native-gui-rs", line):
        continue
    if path == "tools/mcp/src/verify.rs" and re.search(r"Compiling native-gui-rs v0\.1\.1", text):
        continue
    if path == "tests/compatibility_shim.rs" and re.match(r"^ *native_gui_rs$", text):
        continue
    if path in doc_exceptions and "native-gui-rs" in line:
        continue
    print(line)
')

if [[ -n "$violations" ]]; then
  printf 'Unapproved legacy branding references remain:\n%s\n' "$violations" >&2
  exit 1
fi

printf 'No unapproved legacy branding references found.\n'
