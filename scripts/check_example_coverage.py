#!/usr/bin/env python3
"""Example coverage checker (TOOL-001).

Guards the repository conventions that keep examples discoverable and runnable:

1. ``gui_widget_*`` and ``mock_widget_*`` examples come in pairs.
2. Every ``mock_*.rs`` example is wired into ``scripts/run_mock_widget_examples.sh``.
3. Every ``gui_*.rs`` example is wired into at least one native runner script.

Widget screenshot coverage is owned by ``scripts/verify_screenshot_manifest.sh``
(the capture script enumerates ``gui_widget_*.rs`` dynamically, so a name match
against it would be a false positive).

Rows that are deliberately excluded contain a documented reason in
``INTENTIONAL_EXCLUSIONS``; known gaps that still need work are listed in
``TRACKED_GAPS`` with a backlog reference and are reported as warnings instead
of failures.

``gui_*`` / ``mock_*`` pairs beyond the ``widget_`` family (app pairs may
legitimately differ) and ``INTENTIONAL_EXCLUSIONS`` are reported as
informational ``notes`` so CI hygiene logs distinguish expected asymmetries
from actionable ``TRACKED_GAPS`` warnings and ``ERROR`` failures.

Usage::

    python scripts/check_example_coverage.py
    python scripts/check_example_coverage.py --json
    python scripts/check_example_coverage.py --repo-root path/to/fixture
    python scripts/check_example_coverage.py --self-test

Exit codes: 0 clean (notes and warnings allowed), 1 coverage gaps, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import io
import json
import sys
import tempfile
from contextlib import redirect_stdout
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
    "gui_gpu_paint": "GPU rendering demo; covered by the screenshot lanes",
    "gui_widget_metal_canvas": "macOS Metal canvas demo; covered by the macOS screenshot lane",
    "gui_widget_webview": "needs the opt-in webview feature (and WebKitGTK on Linux); covered by the screenshot lanes and the webview_native contract",
}

# Example stem -> known gap with a tracking reference (warns, never fails).
# Widget twins are complete after the walkthroughs landed, so a paired
# `gui_widget_*` example without a `mock_widget_*` counterpart is an error
# again; add a row here only with a new tracking reference.
TRACKED_GAPS: dict[str, str] = {}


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
    examples = repo / "apps" / "native-gui-examples" / "examples"
    if not examples.is_dir():
        examples = repo / "apps" / "native-gui-examples" / "examples"
    if not examples.is_dir():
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
    notes: list[str] = []

    def note_or_gap(stem: str, message: str) -> None:
        if stem in INTENTIONAL_EXCLUSIONS:
            notes.append(f"{stem}: {INTENTIONAL_EXCLUSIONS[stem]}")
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

    # app-pair parity is informational only (app pairs may legitimately differ)
    gui_app = {stem[len("gui_"):] for stem in gui if not stem.startswith("gui_widget_")}
    mock_app = {stem[len("mock_"):] for stem in mock if not stem.startswith("mock_widget_")}
    for twin in sorted(gui_app - mock_app):
        notes.append(f"gui-only example pair: gui_{twin} (no mock_{twin})")
    for twin in sorted(mock_app - gui_app):
        notes.append(f"mock-only example pair: mock_{twin} (no gui_{twin})")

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
        "notes": notes,
    }


def _make_fixture(root: Path, example_files: list[str], native_text: str, mock_text: str) -> Path:
    examples_dir = root / "apps" / "native-gui-examples" / "examples"
    scripts_dir = root / "scripts"
    examples_dir.mkdir(parents=True, exist_ok=True)
    scripts_dir.mkdir(parents=True, exist_ok=True)
    for name in example_files:
        (examples_dir / f"{name}.rs").write_text("fn main() {}\n", encoding="utf-8")
    (scripts_dir / NATIVE_RUNNERS[0]).write_text(native_text, encoding="utf-8")
    (scripts_dir / MOCK_RUNNERS[0]).write_text(mock_text, encoding="utf-8")
    return root


def self_test() -> int:
    """Exercise clean notes, tracked warnings, missing-pair/runner errors, and JSON output."""
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)

        # 1. Clean repo fixture with app-pair asymmetry and intentional exclusion -> notes only.
        clean_repo = _make_fixture(
            tmp_path / "clean",
            ["gui_widget_button", "mock_widget_button", "gui_gpu_paint", "mock_i18n"],
            native_text="gui_widget_button\n",
            mock_text="mock_widget_button mock_i18n\n",
        )
        buf = io.StringIO()
        with redirect_stdout(buf):
            rc = main(["--repo-root", str(clean_repo)])
        assert rc == 0, f"expected clean exit 0, got {rc}: {buf.getvalue()}"
        out = buf.getvalue()
        assert "0 issue(s), 0 warning(s), 3 note(s)" in out, out
        assert "  warning:" not in out, out
        assert "  note: gui-only example pair: gui_gpu_paint (no mock_gpu_paint)" in out, out
        assert "  note: mock-only example pair: mock_i18n (no gui_i18n)" in out, out
        assert "  note: gui_gpu_paint: GPU rendering demo" in out, out

        json_buf = io.StringIO()
        with redirect_stdout(json_buf):
            rc_json = main(["--repo-root", str(clean_repo), "--json"])
        assert rc_json == 0
        payload = json.loads(json_buf.getvalue())
        assert payload["examples"] == {"gui": 2, "mock": 2, "gui_widget": 1}
        assert payload["issues"] == []
        assert payload["warnings"] == []
        assert len(payload["notes"]) == 3
        assert payload["repo_root"] == str(clean_repo)

        # 2. Unpaired widget example & unwired mock example -> ERROR + exit 1.
        broken_repo = _make_fixture(
            tmp_path / "broken",
            ["gui_widget_orphan", "mock_unwired"],
            native_text="gui_widget_orphan\n",
            mock_text="",
        )
        err_buf = io.StringIO()
        with redirect_stdout(err_buf):
            rc_err = main(["--repo-root", str(broken_repo)])
        assert rc_err == 1, f"expected exit 1, got {rc_err}"
        err_out = err_buf.getvalue()
        assert "  ERROR: missing mock twin for gui_widget_orphan" in err_out, err_out
        assert "  ERROR: mock_unwired is not wired into" in err_out, err_out

        # 3. TRACKED_GAPS stays a real warning (not downgraded to note).
        TRACKED_GAPS["gui_widget_orphan"] = "B-9999 pending twin"
        try:
            gap_buf = io.StringIO()
            with redirect_stdout(gap_buf):
                rc_gap = main(["--repo-root", str(broken_repo)])
            assert rc_gap == 1  # mock_unwired still errors
            gap_out = gap_buf.getvalue()
            assert "  warning: gui_widget_orphan: B-9999 pending twin" in gap_out, gap_out
        finally:
            TRACKED_GAPS.pop("gui_widget_orphan", None)

    print("check_example_coverage self-test: passed (3 fixture suites)")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=None,
        help="repository root to check (default: parent of this script's directory)",
    )
    parser.add_argument("--json", action="store_true", help="print a JSON report")
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="run fixture self-tests for notes, tracked warnings, errors, and JSON schema",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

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
            f"{len(report['issues'])} issue(s), {len(report['warnings'])} warning(s), "
            f"{len(report['notes'])} note(s)"
        )
        for issue in report["issues"]:
            print(f"  ERROR: {issue}")
        for warning in report["warnings"]:
            print(f"  warning: {warning}")
        for note in report["notes"]:
            print(f"  note: {note}")

    return 1 if report["issues"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
