#!/usr/bin/env bash
# Verifies the screenshot manifest against the examples and the single
# Screenshot Gallery in docs/screenshot-gallery.md (plan TASK-015 /
# REQ-008). Exits non-zero on any mismatch.
#
# Checks:
#   1. every examples/gui_widget_*.rs has exactly one manifest entry (and none orphaned)
#   2. every entry has status "captured" and its PNG exists and passes the
#      content probe (scripts/check_screenshot_content.py; B-491) - a size
#      floor backstops hosts without Pillow, and the by-design empty Window
#      cell is exempt
#   3. every gui_widget_* image reference in the gallery resolves to a manifest entry
#   4. every manifest entry is referenced from the gallery
#
# Env overrides (used by tests): NGRS_MANIFEST, NGRS_GALLERY, NGRS_EXAMPLES_DIR.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${NGRS_MANIFEST:-${ROOT_DIR}/docs/screenshots/widgets/manifest.json}"
GALLERY_DOC="${NGRS_GALLERY:-${ROOT_DIR}/docs/screenshot-gallery.md}"
EXAMPLES_DIR="${NGRS_EXAMPLES_DIR:-${ROOT_DIR}/examples}"

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required to verify the manifest." >&2
  exit 1
fi

if [[ ! -f "${MANIFEST}" ]]; then
  echo "Manifest not found: ${MANIFEST}" >&2
  echo "Run scripts/capture_gui_widget_screenshots.sh first (needs xvfb + a screenshot tool)." >&2
  exit 1
fi

python3 - "${MANIFEST}" "${GALLERY_DOC}" "${EXAMPLES_DIR}" "${ROOT_DIR}" <<'PY'
import json, os, re, sys

manifest_path, gallery_path, examples_dir, root_dir = sys.argv[1:5]
sys.path.insert(0, os.path.join(root_dir, "scripts"))
from check_screenshot_content import check as content_check  # noqa: E402

errors = []

# 1. Enumerate examples on disk.
examples = sorted(
    f[:-3]
    for f in os.listdir(examples_dir)
    if f.startswith("gui_widget_") and f.endswith(".rs")
)
if not examples:
    errors.append(f"no gui_widget_*.rs examples found in {examples_dir}")

# 2. Load manifest.
try:
    with open(manifest_path) as fh:
        data = json.load(fh)
except (OSError, ValueError) as exc:
    sys.exit(f"failed to parse {manifest_path}: {exc}")

features = data.get("features", [])
if not isinstance(features, list):
    sys.exit("manifest 'features' must be a list")

by_name = {}
for entry in features:
    by_name.setdefault(entry.get("feature"), []).append(entry)

# 3. Exactly one entry per example, none orphaned.
for ex in examples:
    n = len(by_name.get(ex, []))
    if n == 0:
        errors.append(f"manifest: no entry for example {ex}")
    elif n > 1:
        errors.append(f"manifest: {n} entries for example {ex}, expected 1")
for name in by_name:
    if name not in examples:
        errors.append(f"manifest: orphan entry for unknown example {name}")

# 4. Every entry captured, PNG exists, and passes the content probe.
doc_root = os.path.dirname(gallery_path)
for entry in features:
    name = entry.get("feature")
    status = entry.get("status")
    shot = entry.get("screenshot", "")
    if status != "captured":
        errors.append(f"manifest: {name} has status {status!r}, expected 'captured'")
    png = os.path.join(doc_root, shot) if shot else ""
    if not png or not os.path.isfile(png):
        errors.append(f"manifest: {name} screenshot file missing: {shot or '(no path)'}")
    else:
        # The Window widget example is an intentionally empty window (B-344);
        # every other cell must carry real content (B-491, reconciles B-477).
        problem = content_check(png, allow_blank=(name == "gui_widget_window"))
        if problem:
            errors.append(f"manifest: {name} screenshot is {problem}: {shot}")

# 5. Every gallery reference resolves to a manifest entry; none orphaned.
gallery = open(gallery_path).read()
refs = set(
    re.findall(
        r"!\[[^\]]+\]\(screenshots/[a-z0-9_]+/(?:apps|widgets)/(gui_widget_[a-z0-9_]+)\.png\)",
        gallery,
    )
)
for ref in refs:
    if ref not in by_name:
        errors.append(f"gallery: reference to {ref} has no manifest entry")
for name in by_name:
    if name not in refs:
        errors.append(f"gallery: manifest entry {name} is not referenced in {os.path.basename(gallery_path)}")

if errors:
    print("Screenshot manifest verification FAILED:")
    for err in errors:
        print("  -", err)
    sys.exit(1)

print(f"Screenshot manifest OK: {len(examples)} features captured, gallery consistent.")
PY

# Optional golden-baseline regression check (IRB-003 / B-429). Off by default
# so hosts without a blessed store keep the previous behavior; set
# NGRS_BASELINE_LANE=<lane> (for example "linux") to compare the lane's
# captures against docs/screenshots/golden/<lane>/ (failures write artifacts
# under target/screenshot-diff/<lane>/).
if [[ -n "${NGRS_BASELINE_LANE:-}" ]]; then
  python3 "${ROOT_DIR}/scripts/compare_screenshots.py" --check --lane "${NGRS_BASELINE_LANE}"
fi
