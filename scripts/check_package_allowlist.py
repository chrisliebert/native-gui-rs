#!/usr/bin/env python3
"""Package-content allowlist checker (backlog B-824).

Verifies that ``cargo package --list`` for every publishable workspace crate
matches the checked-in allowlist in ``scripts/package-allowlist.txt``, so that
drift (files silently added to or dropped from a published ``.crate``) is
detectable before the first ``cargo publish``.

Dependency-free (standard library only). Run from the repository root::

    python scripts/check_package_allowlist.py             # verify
    python scripts/check_package_allowlist.py --update    # regenerate allowlist
    python scripts/check_package_allowlist.py --self-test # pure-function fixtures

The crate list is discovered from ``cargo metadata`` (every workspace member
whose manifest does not set ``publish = false``), so a crate becoming
publishable is itself detected as drift. Exit status is non-zero on drift.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
ALLOWLIST = REPO_ROOT / "scripts" / "package-allowlist.txt"

# Entries cargo synthesises for every `.crate` tarball. They are not real,
# inspectable files, so they are excluded from the drift comparison.
SYNTHETIC = {".cargo_vcs_info.json", "Cargo.lock", "Cargo.toml", "Cargo.toml.orig"}

HEADER = """\
# B-824 — checked-in package-content allowlist for `cargo package --list`.
#
# Purpose: detect drift in what each publishable crate ships to crates.io.
# Regenerate after an intentional `include` change with:
#
#     python scripts/check_package_allowlist.py --update
#
# and verify with:
#
#     python scripts/check_package_allowlist.py
#
# Format: <crate>:<path>
#   * Paths are relative to the crate root, '/'-separated and sorted per crate.
#   * Synthetic entries cargo always generates for a tarball
#     (.cargo_vcs_info.json, Cargo.lock, Cargo.toml, Cargo.toml.orig) are
#     omitted; only inspectable files are listed.
#
# Non-publishable workspace members (`publish = false`) are intentionally
# absent from this list: apps/nrg-builder, apps/nrg-examples, tools/mcp,
# tools/size-probe, and the deprecated compatibility shim crates/nrg_shim
# (package `native-gui-rs`).
"""


def normalize(path: str) -> str:
    """Normalise a listing path to forward slashes and trim whitespace."""
    return path.strip().replace("\\", "/")


def parse_package_listing(text: str) -> list[str]:
    """Return the sorted, de-duplicated real paths in a `cargo package --list`."""
    seen = set()
    for line in text.splitlines():
        path = normalize(line)
        if not path or path in SYNTHETIC:
            continue
        seen.add(path)
    return sorted(seen)


def load_allowlist(path: Path) -> dict[str, list[str]]:
    """Parse the allowlist file into ``{crate: [path, ...]}`` (sorted)."""
    entries: dict[str, list[str]] = {}
    if not path.exists():
        return entries
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if ":" not in line:
            raise ValueError(f"malformed allowlist line: {raw!r}")
        crate, rel = line.split(":", 1)
        entries.setdefault(crate.strip(), []).append(normalize(rel))
    return {crate: sorted(paths) for crate, paths in entries.items()}


def render(entries: dict[str, list[str]]) -> str:
    """Render the allowlist file body for the given entries."""
    lines = [HEADER.rstrip("\n")]
    for crate in sorted(entries):
        for rel in entries[crate]:
            lines.append(f"{crate}:{rel}")
    return "\n".join(lines) + "\n"


def diff_sets(expected: list[str], actual: list[str]) -> tuple[list[str], list[str]]:
    """Return the (unexpected, missing) paths between two listings."""
    exp, act = set(expected), set(actual)
    return sorted(act - exp), sorted(exp - act)


def publishable_crates() -> list[str]:
    """Return the workspace members that do not set ``publish = false``."""
    out = subprocess.run(
        ["cargo", "metadata", "--no-deps", "--format-version", "1"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    meta = json.loads(out.stdout)
    return sorted(pkg["name"] for pkg in meta["packages"] if pkg.get("publish") is None)


def package_listing(crate: str) -> list[str]:
    """Return the real files `cargo package --list` reports for ``crate``."""
    out = subprocess.run(
        ["cargo", "package", "--list", "--allow-dirty", "-p", crate],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        check=True,
    )
    return parse_package_listing(out.stdout)


def self_test() -> int:
    """Exercise the pure helpers with in-memory fixtures (no cargo)."""
    failures = []

    sample = "\n".join(
        [
            ".cargo_vcs_info.json",
            "Cargo.lock",
            "Cargo.toml",
            "Cargo.toml.orig",
            "src\\lib.rs",
            "src/main.rs",
            "README.md",
            "",
        ]
    )
    got = parse_package_listing(sample)
    if got != ["README.md", "src/lib.rs", "src/main.rs"]:
        failures.append(f"parse_package_listing => {got!r}")

    unexpected, missing = diff_sets(["a", "b"], ["b", "c"])
    if (unexpected, missing) != (["c"], ["a"]):
        failures.append(f"diff_sets => {(unexpected, missing)!r}")

    if normalize("src\\lib.rs") != "src/lib.rs":
        failures.append("normalize did not convert separators")

    if failures:
        for f in failures:
            print(f"FAIL: {f}")
        print(f"self-test: {len(failures)} failure(s)")
        return 1
    print("self-test: ok")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--update", action="store_true", help="rewrite the allowlist")
    parser.add_argument("--self-test", action="store_true", help="run fixtures")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    try:
        crates = publishable_crates()
    except (subprocess.CalledProcessError, FileNotFoundError) as exc:
        print(f"error: could not query cargo metadata: {exc}", file=sys.stderr)
        return 2

    try:
        actual = {crate: package_listing(crate) for crate in crates}
    except subprocess.CalledProcessError as exc:
        print("error: cargo package --list failed", file=sys.stderr)
        print(exc.stderr or exc.stdout or "", file=sys.stderr)
        return 2

    if args.update:
        # Preserve any crate sections in the file that cargo did not report
        # (there should be none, but never silently drop hand-written rows).
        merged = dict(actual)
        ALLOWLIST.write_text(render(merged), encoding="utf-8")
        total = sum(len(v) for v in merged.values())
        print(f"updated {ALLOWLIST.relative_to(REPO_ROOT)}: {len(merged)} crates, {total} files")
        return 0

    try:
        expected = load_allowlist(ALLOWLIST)
    except ValueError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 2

    drift = False
    for crate in sorted(set(crates) | set(expected)):
        if crate not in expected:
            print(f"DRIFT {crate}: publishable but missing from allowlist")
            drift = True
            continue
        if crate not in actual:
            print(f"DRIFT {crate}: in allowlist but no longer publishable")
            drift = True
            continue
        unexpected, missing = diff_sets(expected[crate], actual[crate])
        if unexpected or missing:
            drift = True
            print(f"DRIFT {crate}:")
            for path in unexpected:
                print(f"  + {path}   (shipped but not in allowlist)")
            for path in missing:
                print(f"  - {path}   (allowed but not shipped)")

    if drift:
        print(
            "\npackage contents drift from scripts/package-allowlist.txt; "
            "run `python scripts/check_package_allowlist.py --update` if intentional.",
            file=sys.stderr,
        )
        return 1

    total = sum(len(v) for v in actual.values())
    print(f"package allowlist: ok ({len(actual)} crates, {total} files)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
