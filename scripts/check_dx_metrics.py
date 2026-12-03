#!/usr/bin/env python3
"""DX acceptance-metric checker (DX-008, backlog B-262).

Guards the section-8 acceptance metrics from
``native-gui-docs/spikes/app-authoring-dx-research.md`` in the-native-contract that are cheap and deterministic to
check:

1. A new app's entry point contains zero ``#[cfg(...)]`` lines.
2. The app core contains zero ``.expect(``, zero ``match UiEvent``, and zero
   ``widget_id ==`` comparisons.
3. The tutorial's first sample stays within the ~30-line budget (blank
   separator lines excluded, matching the tutorial's own counting) and carries
   no platform ``#[cfg]``.
4. ``starter-template/`` declares the crates.io ``1.0`` dependency, then renders
   (project placeholder + path dependency to this checkout for deterministic
   local verification),
   builds with default features, and — with ``--run`` — executes the headless
   Mock path and prints its banner.

The DX-008 surfaces themselves are checked too: the cookbook keeps its recipe
sections and the examples index keeps the authoring before/after entry.

Usage::

    python scripts/check_dx_metrics.py             # static checks
    python scripts/check_dx_metrics.py --cargo     # + render and cargo check
    python scripts/check_dx_metrics.py --run       # + cargo run (implies --cargo)
    python scripts/check_dx_metrics.py --json
    python scripts/check_dx_metrics.py --repo-root path/to/fixture

Exit codes: 0 clean (warnings allowed), 1 metric violation, 2 usage or I/O
error.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

PROJECT_PLACEHOLDER = "{{project-name}}"
PROJECT_NAME = "starter-check"
TUTORIAL_SAMPLE_BUDGET = 30
MOCK_BANNER = "built on the Mock backend"

# Heading that must stay in `docs/guides/cookbook.md` for DX-008's recipe coverage.
COOKBOOK_SECTIONS = (
    "## Dialogs",
    "## Menus",
    "## Persistence",
    "## Background work",
    "## Theming",
)
EXAMPLES_INDEX_SECTION = "## Authoring styles: before and after"

MAIN_RS = Path("starter-template/src/main.rs")
MANIFEST = Path("starter-template/Cargo.toml")
NATIVE_GUI_GIT_URL = "https://github.com/chrisliebert/native-gui-rs"
NATIVE_GUI_VERSIONS = frozenset({"1.0", "1.0.0"})
TUTORIAL = Path("docs/guides/tutorial.md")
COOKBOOK = Path("docs/guides/cookbook.md")
EXAMPLES_INDEX = Path("docs/examples-index.md")

DEPENDENCY_PIN = re.compile(
    r'^(?P<pkg>native-gui|native-gui-rs)\s*=\s*\{(?P<body>[^}]+)\}',
    re.MULTILINE,
)


def cfg_attribute_lines(text: str) -> list[str]:
    """Lines that actually open a `#[cfg(...)]` attribute.

    Line-based on purpose: doc comments legitimately mention `#[cfg]` in prose
    (the starter template's header says "no `#[cfg]`"), and a substring scan
    would flag that text.
    """
    return [line.strip() for line in text.splitlines() if line.strip().startswith("#[cfg")]


def scan_entry_point(text: str) -> list[str]:
    """Metric 1 + 2: the starter entry point and its app core stay platform-free."""
    issues: list[str] = []
    if cfg_attribute_lines(text):
        issues.append(f"{MAIN_RS}: entry point contains a #[cfg(...)] attribute")
    for pattern, label in (
        (".expect(", "`.expect(`"),
        ("match UiEvent", "`match UiEvent`"),
        ("widget_id ==", "`widget_id ==`"),
    ):
        if pattern in text:
            issues.append(f"{MAIN_RS}: app core contains {label}")
    if (
        "use native_gui::prelude::*;" not in text
        and "use native_gui::prelude::*;" not in text
    ):
        issues.append(f"{MAIN_RS}: entry point does not use the DX-008 prelude")
    return issues


def first_rust_sample(markdown: str) -> str | None:
    """Return the first ```rust fenced block, or None when it is missing.

    Info strings such as ``rust,no_run`` count; the tutorial's first sample
    uses that tag so doctests compile the app without opening a window.
    """
    match = re.search(r"```rust[^\n]*\n(.*?)\n```", markdown, re.DOTALL)
    return match.group(1) if match else None


def count_code_lines(sample: str) -> int:
    """Tutorial counting rule: non-blank lines (comments count, blanks do not)."""
    return sum(1 for line in sample.splitlines() if line.strip())


def scan_tutorial(markdown: str) -> list[str]:
    """Metric 3: the first sample stays inside the line budget and cfg-free."""
    issues: list[str] = []
    sample = first_rust_sample(markdown)
    if sample is None:
        issues.append(f"{TUTORIAL}: no ```rust sample found")
        return issues
    lines = count_code_lines(sample)
    if lines > TUTORIAL_SAMPLE_BUDGET:
        issues.append(
            f"{TUTORIAL}: first sample is {lines} code lines "
            f"(budget {TUTORIAL_SAMPLE_BUDGET})"
        )
    if cfg_attribute_lines(sample):
        issues.append(f"{TUTORIAL}: first sample contains a #[cfg(...)] attribute")
    return issues


def scan_surfaces(cookbook: str, examples_index: str) -> list[str]:
    """DX-008 surface checks: cookbook recipes and the examples-index before/after entry."""
    issues: list[str] = []
    for heading in COOKBOOK_SECTIONS:
        if heading not in cookbook:
            issues.append(f"{COOKBOOK}: missing recipe section {heading!r}")
    if EXAMPLES_INDEX_SECTION not in examples_index:
        issues.append(f"{EXAMPLES_INDEX}: missing {EXAMPLES_INDEX_SECTION!r} section")
    return issues


def scan_manifest(text: str) -> list[str]:
    """Validate the real dependency before local rendering can mask its source."""
    try:
        manifest = tomllib.loads(text)
    except tomllib.TOMLDecodeError as err:
        return [f"{MANIFEST}: invalid TOML: {err}"]
    dep = manifest.get("dependencies", {}).get("native-gui") or manifest.get(
        "dependencies", {}
    ).get("native-gui-rs")
    issues: list[str] = []
    if isinstance(dep, str):
        if dep not in NATIVE_GUI_VERSIONS:
            issues.append(f"{MANIFEST}: native-gui must use version = \"1.0\"")
        issues.append(f"{MANIFEST}: native-gui must set default-features = false")
        return issues
    if not isinstance(dep, dict):
        return [f"{MANIFEST}: native-gui must use version = \"1.0\" from crates.io"]
    if dep.get("version") not in NATIVE_GUI_VERSIONS:
        issues.append(f"{MANIFEST}: native-gui must use version = \"1.0\"")
    if "git" in dep or "path" in dep:
        issues.append(f"{MANIFEST}: native-gui must use the crates.io version, not a git or path source")
    if "registry" in dep:
        issues.append(f"{MANIFEST}: native-gui must use the default crates.io registry")
    if dep.get("default-features") is not False:
        issues.append(f"{MANIFEST}: native-gui must set default-features = false")
    return issues


def render_manifest(text: str, repo_root: Path) -> str:
    """Substitute the project placeholder and point the crates.io dependency at this checkout."""
    try:
        parsed_toml = tomllib.loads(text)
    except tomllib.TOMLDecodeError:
        parsed_toml = {}
    issues = scan_manifest(text)
    if issues:
        raise ValueError(" / ".join(issues))
    rendered = text.replace(PROJECT_PLACEHOLDER, PROJECT_NAME)

    def local_dependency(pkg: str, dep: dict) -> dict:
        facade_dir = Path(repo_root) / "crates" / "native-gui"
        target_path = facade_dir if facade_dir.is_dir() else Path(repo_root) / "crates" / "native-gui"
        return {
            "path": target_path.resolve().as_posix(),
            **{
                key: value
                for key, value in dep.items()
                if key not in {"git", "version", "rev", "branch", "tag"}
            },
        }

    def _replace_dep(match: re.Match[str]) -> str:
        pkg = match.group("pkg")
        dep = tomllib.loads(f"dep = {{{match.group('body')}}}")["dep"]
        body = ", ".join(
            f"{key} = {json.dumps(value)}"
            for key, value in local_dependency(pkg, dep).items()
        )
        return f"{pkg} = {{ {body} }}"

    def _replace_section(match: re.Match[str]) -> str:
        return match.group(1) + DEPENDENCY_PIN.sub(
            _replace_dep, match.group(2), count=1
        )

    rendered = re.sub(
        r"^(\[dependencies\][^\S\n]*\n)(.*?)(?=^\[|\Z)",
        _replace_section,
        rendered,
        flags=re.MULTILINE | re.DOTALL,
    )

    def _replace_table(match: re.Match[str]) -> str:
        pkg = match.group("pkg")
        dep = tomllib.loads(match.group("body"))
        body = "\n".join(
            f"{key} = {json.dumps(value)}"
            for key, value in local_dependency(pkg, dep).items()
        )
        return f"[dependencies.{pkg}]\n{body}\n\n"

    return re.sub(
        r"^\[dependencies\.(?P<pkg>native-gui|native-gui-rs)\][^\S\n]*\n"
        r"(?P<body>.*?)(?=^\[|\Z)",
        _replace_table,
        rendered,
        flags=re.MULTILINE | re.DOTALL,
    )


def render_template(repo_root: Path, dest: Path) -> Path:
    """Copy `starter-template/` into `dest` and render placeholders + dependency."""
    template = repo_root / "starter-template"
    shutil.copytree(template, dest, dirs_exist_ok=True)
    cargo_toml = dest / "Cargo.toml"
    cargo_toml.write_text(
        render_manifest(cargo_toml.read_text(encoding="utf-8"), repo_root),
        encoding="utf-8",
    )
    main_rs = dest / "src" / "main.rs"
    main_rs.write_text(
        main_rs.read_text(encoding="utf-8").replace(PROJECT_PLACEHOLDER, PROJECT_NAME),
        encoding="utf-8",
    )
    return dest


def run_cargo(dest: Path, args: list[str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        ["cargo", *args],
        cwd=dest,
        capture_output=True,
        text=True,
    )


def check_static(repo_root: Path) -> tuple[list[str], list[str]]:
    """Run the file-based checks; returns (issues, warnings)."""
    issues: list[str] = []
    warnings: list[str] = []
    main_rs = repo_root / MAIN_RS
    tutorial = repo_root / TUTORIAL
    cookbook = repo_root / COOKBOOK
    examples_index = repo_root / EXAMPLES_INDEX

    manifest = repo_root / MANIFEST
    for path in (main_rs, manifest, tutorial, cookbook, examples_index):
        if not path.exists():
            issues.append(f"missing required file: {path.relative_to(repo_root)}")
    if issues:
        return issues, warnings

    issues += scan_entry_point(main_rs.read_text(encoding="utf-8"))
    issues += scan_manifest(manifest.read_text(encoding="utf-8"))
    issues += scan_tutorial(tutorial.read_text(encoding="utf-8"))
    issues += scan_surfaces(
        cookbook.read_text(encoding="utf-8"),
        examples_index.read_text(encoding="utf-8"),
    )
    return issues, warnings


def check_cargo(repo_root: Path, *, run: bool) -> tuple[list[str], list[str]]:
    """Render the template and verify it builds (and optionally runs) on Mock."""
    issues: list[str] = []
    warnings: list[str] = []
    issues += scan_manifest((repo_root / MANIFEST).read_text(encoding="utf-8"))
    if issues:
        return issues, warnings
    if shutil.which("cargo") is None:
        issues.append("cargo not found: cannot verify the rendered starter template")
        return issues, warnings

    with tempfile.TemporaryDirectory(prefix="native-gui-starter-") as tmp:
        dest = render_template(repo_root, Path(tmp) / "starter-check")
        checked = run_cargo(dest, ["check"])
        if checked.returncode != 0:
            tail = (checked.stderr or checked.stdout).strip().splitlines()[-5:]
            issues.append(
                "rendered starter template fails `cargo check`: " + " / ".join(tail)
            )
            return issues, warnings
        if not run:
            warnings.append(
                "template build verified; `cargo run` skipped (pass --run for the "
                "headless Mock execution)"
            )
            return issues, warnings
        executed = run_cargo(dest, ["run"])
        if executed.returncode != 0 or MOCK_BANNER not in executed.stdout:
            tail = (executed.stderr or executed.stdout).strip().splitlines()[-5:]
            issues.append(
                "rendered starter template does not run on Mock: " + " / ".join(tail)
            )
    return issues, warnings


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--repo-root",
        type=Path,
        default=Path(__file__).resolve().parent.parent,
        help="repository root (defaults to the checker's parent directory)",
    )
    parser.add_argument(
        "--cargo",
        action="store_true",
        help="render starter-template and run `cargo check` with default features",
    )
    parser.add_argument(
        "--run",
        action="store_true",
        help="also run the rendered template and assert the Mock banner",
    )
    parser.add_argument("--json", action="store_true", help="print a JSON report")
    args = parser.parse_args(argv)

    repo_root: Path = args.repo_root
    if not (repo_root / "starter-template").is_dir():
        print(f"error: {repo_root} does not contain starter-template/", file=sys.stderr)
        return 2

    try:
        issues, warnings = check_static(repo_root)
        if args.cargo or args.run:
            cargo_issues, cargo_warnings = check_cargo(repo_root, run=args.run)
            issues += cargo_issues
            warnings += cargo_warnings
        else:
            warnings.append(
                "template cargo verification skipped (pass --cargo or --run)"
            )
    except OSError as err:
        print(f"error: {err}", file=sys.stderr)
        return 2

    if args.json:
        print(
            json.dumps(
                {"repo_root": str(repo_root), "issues": issues, "warnings": warnings},
                indent=2,
            )
        )
    else:
        print(
            f"dx metrics: 4 checks, {len(issues)} issue(s), {len(warnings)} warning(s)"
        )
        for issue in issues:
            print(f"  ERROR: {issue}")
        for warning in warnings:
            print(f"  warning: {warning}")

    return 1 if issues else 0


if __name__ == "__main__":
    raise SystemExit(main())
