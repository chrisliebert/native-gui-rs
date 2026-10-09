#!/usr/bin/env python3
"""Require adjacent SAFETY comments for native unsafe blocks and impls.

Every backend is scanned across its whole crate source tree
(``crates/<name>/src/**/*.rs``, sorted so the order is deterministic), not just
its ``lib.rs``: module files such as ``crates/native-gui-win32/src/tray.rs`` carry
``unsafe`` sites of their own, and another ``tray.rs``-style module must not be
able to land outside the hygiene check (B-991). When a crate's ``src``
directory is absent the checker falls back to the historical single-file
location, so the pre-crate in-tree layout keeps working.

Invoked without ``--backend`` the checker scans *every* backend (Cocoa, GTK,
Win32) and fails when any of them fails, so a backend registered in ``SOURCES``
is enforced by the existing CI step rather than waiting for a step of its own
(B-997). ``--backend <name>`` narrows the scan to one backend; ``--all`` states
the default explicitly. The rule is adjacency: the line directly above the
``unsafe`` keyword must open with ``// SAFETY:``, so a wrapped comment whose
last line continues the sentence is reported exactly like a missing one.
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from collections.abc import Callable, Sequence
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

#: backend -> (crate ``src`` directory, legacy single-file fallback)
SOURCES: dict[str, tuple[Path, Path]] = {
    "cocoa": (
        ROOT / "crates" / "native-gui-cocoa" / "src",
        ROOT / "src" / "backend" / "macos_cocoa.rs",
    ),
    "win32": (
        ROOT / "crates" / "native-gui-win32" / "src",
        ROOT / "src" / "backend" / "windows_win32.rs",
    ),
    "gtk": (
        ROOT / "crates" / "native-gui-gtk" / "src",
        ROOT / "src" / "backend" / "linux_gtk.rs",
    ),
}

#: Every backend, in the deterministic order the unnamed invocation scans them.
DEFAULT_BACKENDS: tuple[str, ...] = tuple(sorted(SOURCES))

UNSAFE_SITE = re.compile(r"\bunsafe\s*(?:\{|impl\b)")
SAFETY_COMMENT = re.compile(r"\s*//\s*SAFETY:")

CLEAN_FIXTURE = "// SAFETY: fixture comment.\nunsafe { ffi(); }\n"

ADJACENCY_CASES = (
    ("comment above block", "// SAFETY: valid.\nunsafe { call(); }\n", []),
    ("missing comment", "unsafe { call(); }\n", [1]),
    ("comment above unsafe impl", "// SAFETY: valid.\nunsafe impl Trait for Type {}\n", []),
    (
        "attribute between comment and impl",
        "#[allow(dead_code)]\nunsafe impl Trait for Type {}\n",
        [2],
    ),
    ("blank line between comment and block", "// SAFETY: valid.\n\nunsafe { call(); }\n", [3]),
    (
        "wrapped SAFETY comment above block",
        "// SAFETY: valid first line.\n// continued sentence.\nunsafe { call(); }\n",
        [3],
    ),
)


def missing_safety_comments(source: str) -> list[int]:
    lines = source.splitlines()
    return [
        index + 1
        for index, line in enumerate(lines)
        if UNSAFE_SITE.search(line)
        and (index == 0 or not SAFETY_COMMENT.match(lines[index - 1]))
    ]


def discover_sources(crate_src: Path, legacy: Path) -> list[Path]:
    """Every Rust source of one backend, in deterministic order.

    The crate tree wins when it exists; the pre-crate single file is the legacy
    fallback. An empty list means the backend has no sources at all, which
    callers treat as a failure rather than a vacuous pass.
    """
    if crate_src.is_dir():
        return sorted(path for path in crate_src.rglob("*.rs") if path.is_file())
    if legacy.is_file():
        return [legacy]
    return []


def sources_for(backend: str) -> list[Path]:
    """The sources a backend resolves to under the current tree layout."""
    crate_src, legacy = SOURCES[backend]
    return discover_sources(crate_src, legacy)


def scan_sources(sources: Sequence[Path]) -> list[tuple[Path, list[int]]]:
    """Offending sources with their missing comment lines, one entry per file."""
    offenders: list[tuple[Path, list[int]]] = []
    for source in sources:
        missing = missing_safety_comments(source.read_text(encoding="utf-8"))
        if missing:
            offenders.append((source, missing))
    return offenders


def evaluate(sources: Sequence[Path]) -> tuple[bool, list[tuple[Path, list[int]]]]:
    """Whether the scan passes, with its offenders. Discovering nothing fails."""
    offenders = scan_sources(sources)
    return bool(sources) and not offenders, offenders


def display(path: Path) -> str:
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def _write_fixture(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def _fixture_cases(record: Callable[[str, object, object], None], tmp: Path) -> None:
    """Widened-scan fixtures: multi-file trees, nesting, fallback, fail-closed."""
    src = tmp / "tree" / "src"
    nested = src / "backend" / "tray.rs"
    _write_fixture(src / "lib.rs", CLEAN_FIXTURE)
    _write_fixture(src / "backend" / "mod.rs", CLEAN_FIXTURE)
    _write_fixture(nested, "#[allow(dead_code)]\nunsafe { ffi(); }\n" + CLEAN_FIXTURE)
    legacy = tmp / "tree" / "legacy" / "windows_win32.rs"
    _write_fixture(legacy, CLEAN_FIXTURE)

    discovered = discover_sources(src, legacy)
    record(
        "multi-file discovery",
        discovered,
        sorted([src / "lib.rs", src / "backend" / "mod.rs", nested]),
    )
    record("nested module file is scanned", nested in discovered, True)
    record("crate tree wins over legacy fallback", legacy in discovered, False)
    record("only the offending file is reported", scan_sources(discovered), [(nested, [2])])
    record("multi-file scan fails", evaluate(discovered)[0], False)

    clean = tmp / "clean" / "src"
    _write_fixture(clean / "lib.rs", CLEAN_FIXTURE)
    _write_fixture(clean / "backend" / "tray.rs", CLEAN_FIXTURE)
    record("clean tree passes", evaluate(discover_sources(clean, legacy)), (True, []))

    legacy_offender = tmp / "legacy" / "windows_win32.rs"
    _write_fixture(legacy_offender, "unsafe { ffi(); }\n")
    legacy_sources = discover_sources(tmp / "absent" / "src", legacy_offender)
    record("legacy single-file fallback", legacy_sources, [legacy_offender])
    record(
        "legacy fallback still enforced",
        scan_sources(legacy_sources),
        [(legacy_offender, [1])],
    )
    record(
        "no sources discovered",
        discover_sources(tmp / "absent2" / "src", tmp / "absent2" / "legacy.rs"),
        [],
    )
    record("empty scan is not a pass", evaluate([]), (False, []))


def _repo_cases(record: Callable[[str, object, object], None]) -> None:
    """Regression guard for B-991 (whole trees) and B-997 (GTK coverage)."""
    for backend in sorted(SOURCES):
        record(f"{backend}: sources discovered", bool(sources_for(backend)), True)
    tray = ROOT / "crates" / "native-gui-win32" / "src" / "tray.rs"
    if tray.is_file():
        record(
            "win32: crates/native-gui-win32/src/tray.rs is scanned",
            tray in sources_for("win32"),
            True,
        )
    gtk_lib = ROOT / "crates" / "native-gui-gtk" / "src" / "lib.rs"
    if gtk_lib.is_file():
        record(
            "gtk: crates/native-gui-gtk/src/lib.rs is scanned",
            gtk_lib in sources_for("gtk"),
            True,
        )
    record("gtk: legacy fallback registered", SOURCES["gtk"][1].name, "linux_gtk.rs")
    record("gtk is in the default scan", "gtk" in DEFAULT_BACKENDS, True)
    record("default scan covers every backend", DEFAULT_BACKENDS, tuple(sorted(SOURCES)))


def _aggregate_cases(record: Callable[[str, object, object], None]) -> None:
    """The unnamed invocation aggregates backends: fail closed, no short-circuit."""
    checked: list[str] = []

    def stub(backend: str) -> bool:
        checked.append(backend)
        return backend != "b"

    record("one failing backend fails the run", check_all_backends(("a", "b"), stub), False)
    record("a failing first backend fails the run", check_all_backends(("b", "a"), stub), False)
    record("all-passing backends pass the run", check_all_backends(("a", "c"), stub), True)
    record("no short-circuit over backends", checked, ["a", "b", "b", "a", "a", "c"])


def self_test() -> bool:
    names: list[str] = []
    failures: list[str] = []

    def record(name: str, actual: object, expected: object) -> None:
        names.append(name)
        if actual != expected:
            failures.append(f"{name}: expected {expected!r}, got {actual!r}")

    for name, source, expected in ADJACENCY_CASES:
        record(f"adjacency: {name}", missing_safety_comments(source), expected)

    with tempfile.TemporaryDirectory() as tmp:
        _fixture_cases(record, Path(tmp))
    _repo_cases(record)
    _aggregate_cases(record)

    if failures:
        for failure in failures:
            print(f"self-test failed: {failure}", file=sys.stderr)
        return False
    print(f"SAFETY checker self-test passed ({len(names)} cases)")
    return True


def check_sources(backend: str, sources: Sequence[Path]) -> bool:
    """Report one backend file by file; any offender makes the check fail."""
    if not sources:
        print(f"{backend}: no Rust sources found to scan", file=sys.stderr)
        return False
    ok, offenders = evaluate(sources)
    offending = dict(offenders)
    for source in sources:
        label = display(source)
        missing = offending.get(source)
        if missing:
            joined = ", ".join(map(str, missing))
            print(f"{label}: missing // SAFETY: above lines {joined}")
        else:
            print(f"{label}: all unsafe blocks and impls have SAFETY comments")
    if ok:
        print(f"{backend}: {len(sources)} file(s) scanned, no missing SAFETY comments")
    else:
        print(
            f"{backend}: {len(offenders)} of {len(sources)} file(s) missing SAFETY comments",
            file=sys.stderr,
        )
    return ok


def check_backend(backend: str) -> bool:
    return check_sources(backend, sources_for(backend))


def check_all_backends(
    backends: Sequence[str] | None = None,
    check: Callable[[str], bool] = check_backend,
) -> bool:
    """Report every backend; the check passes only when all of them pass.

    No short-circuit: an offender in one backend must not hide offenders in the
    backends that follow it.
    """
    passed = True
    for backend in backends if backends is not None else DEFAULT_BACKENDS:
        passed = check(backend) and passed
    return passed


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true", help="run the checker's fixtures")
    scope = parser.add_mutually_exclusive_group()
    scope.add_argument(
        "--backend",
        choices=tuple(DEFAULT_BACKENDS),
        help="scan one backend only",
    )
    scope.add_argument(
        "--all",
        action="store_true",
        help="scan every backend (the default when --backend is omitted)",
    )
    args = parser.parse_args()
    if args.self_test:
        return 0 if self_test() else 1
    if args.all or args.backend is None:
        return 0 if check_all_backends() else 1
    return 0 if check_backend(args.backend) else 1


if __name__ == "__main__":
    raise SystemExit(main())
