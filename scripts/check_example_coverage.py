#!/usr/bin/env python3
"""Example coverage checker (TOOL-001, backlog B-308).

Guards the repository conventions that keep examples discoverable and runnable:

1. ``gui_widget_*`` and ``mock_widget_*`` examples come in pairs.
2. Every ``mock_*.rs`` example is wired into ``scripts/run_mock_widget_examples.sh``.
3. Every ``gui_*.rs`` example is wired into at least one native runner script.

Widget screenshot coverage is owned by ``scripts/verify_screenshot_manifest.sh``
(the capture script enumerates ``gui_widget_*.rs`` dynamically, so a name match
against it would be a false positive).

Rows that are deliberately excluded contain a documented reason in
``INTENTIONAL_EXCLUSIONS``; known gaps that still need work are listed in
``TRACKED_GAPS`` with a backlog reference. Both are reported as warnings instead
of failures.

``gui_*`` / ``mock_*`` pairs beyond the ``widget_`` family are reported as
warnings (app pairs may legitimately differ).

Usage::

    python scripts/check_example_coverage.py
    python scripts/check_example_coverage.py --json
    python scripts/check_example_coverage.py --repo-root path/to/fixture

Exit codes: 0 clean (warnings allowed), 1 coverage gaps, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

NATIVE_RUNNERS = (
    "run_widget_examples.sh",
    "run_widget_examples_headless.sh",
    "run_windows_widget_examples.ps1",
    "run_windows_widget_examples.bat",
    "run_event_dispatch_example.sh",
)
MOCK_RUNNERS = ("run_mock_widget_examples.sh",)

# Example stem -> reason it is deliberately kept out of a runner lane.
INTENTIONAL_EXCLUSIONS: dict[str, str] = {
    "gui_demo": "legacy scratch demo kept for manual checks only",
    "mock_demo": "legacy scratch demo kept for manual checks only",
    "gui_vulkan_paint": "requires the vulkan-demo feature; covered by the screenshot lanes",
    "gui_paint": "native runner wiring is owned by B-250 (PA-102)",
}

# Example stem -> known gap with a tracking reference (warns, never fails).
TRACKED_GAPS: dict[str, str] = {
    "gui_widget_background_colors": "no headless twin yet; tracked in B-311",
    "gui_widget_container_directions": "no headless twin yet; tracked in B-311",
    "gui_widget_container_scroll": "no headless twin yet; tracked in B-311",
    "gui_widget_file_chooser_dialog": "no headless twin yet; tracked in B-311",
    "gui_widget_theme": "no headless twin yet; tracked in B-311",
}


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def example_stems(examples_dir: Path, prefix: str) -> list[str]:
    return sorted(
        path.name[: -len(".rs")]
        for path in examples_dir.glob(f"{prefix}_*.rs")
        if path.is_file()
    )


def read_texts(scripts_dir: Path, names: tuple[str, ...]) -> dict[str, str]:
    texts: dict[str, str] = {}
    for name in names:
        path = scripts_dir / name
        if path.is_file():
            texts[name] = path.read_text(encoding="utf-8", errors="replace")
    return texts


def covered_by(stem: str, texts: dict[str, str]) -> list[str]:
    return [name for name, text in texts.items() if stem in text]


def check(repo: Path) -> dict:
    examples = repo / "examples"
    scripts = repo / "scripts"
    if not examples.is_dir() or not scripts.is_dir():
        raise OSError(f"expected {examples} and {scripts} to exist")

    gui = example_stems(examples, "gui")
    mock = example_stems(examples, "mock")
    gui_widget = [stem for stem in gui if stem.startswith("gui_widget_")]
    mock_widget = [stem for stem in mock if stem.startswith("mock_widget_")]

    issues: list[str] = []
    warnings: list[str] = []

    def note_or_gap(stem: str, message: str) -> None:
        if stem in INTENTIONAL_EXCLUSIONS:
            warnings.append(f"{stem}: {INTENTIONAL_EXCLUSIONS[stem]}")
        elif stem in TRACKED_GAPS:
            warnings.append(f"{stem}: {TRACKED_GAPS[stem]}")
        else:
            issues.append(message)

    # 1. widget pairs
    gui_widget_twins = {stem[len("gui_"):] for stem in gui_widget}
    mock_widget_twins = {stem[len("mock_"):] for stem in mock_widget}
    for twin in sorted(gui_widget_twins - mock_widget_twins):
        note_or_gap(f"gui_{twin}", f"missing mock twin for gui_{twin}")
    for twin in sorted(mock_widget_twins - gui_widget_twins):
        note_or_gap(f"mock_{twin}", f"missing gui twin for mock_{twin}")

    # app-pair parity is a warning only
    gui_app = {stem[len("gui_"):] for stem in gui if not stem.startswith("gui_widget_")}
    mock_app = {stem[len("mock_"):] for stem in mock if not stem.startswith("mock_widget_")}
    for twin in sorted(gui_app - mock_app):
        warnings.append(f"gui-only example pair: gui_{twin} (no mock_{twin})")
    for twin in sorted(mock_app - gui_app):
        warnings.append(f"mock-only example pair: mock_{twin} (no gui_{twin})")

    # 2. mock runner coverage
    mock_runners = read_texts(scripts, MOCK_RUNNERS)
    for stem in mock:
        if covered_by(stem, mock_runners):
            continue
        note_or_gap(stem, f"{stem} is not wired into {', '.join(MOCK_RUNNERS)}")

    # 3. native runner coverage
    native_runners = read_texts(scripts, NATIVE_RUNNERS)
    for stem in gui:
        if covered_by(stem, native_runners):
            continue
        note_or_gap(stem, f"{stem} is not wired into any native runner script")

    return {
        "examples": {"gui": len(gui), "mock": len(mock), "gui_widget": len(gui_widget)},
        "issues": issues,
        "warnings": warnings,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=None,
        help="repository root to check (default: parent of this script's directory)",
    )
    parser.add_argument("--json", action="store_true", help="print a JSON report")
    args = parser.parse_args(argv)

    repo = args.repo_root or repo_root()
    try:
        report = check(repo)
    except OSError as err:
        print(f"error: {err}", file=sys.stderr)
        return 2

    report["repo_root"] = str(repo)
    if args.json:
        print(json.dumps(report, indent=2))
    else:
        counts = report["examples"]
        print(
            f"example coverage: {counts['gui']} gui, {counts['mock']} mock, "
            f"{counts['gui_widget']} widget examples; "
            f"{len(report['issues'])} issue(s), {len(report['warnings'])} warning(s)"
        )
        for issue in report["issues"]:
            print(f"  ERROR: {issue}")
        for warning in report["warnings"]:
            print(f"  warning: {warning}")

    return 1 if report["issues"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
