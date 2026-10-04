#!/usr/bin/env python3
"""Require adjacent SAFETY comments for native unsafe blocks and impls."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COCOA_PATH = ROOT / "crates" / "nrg-cocoa" / "src" / "lib.rs"
if not COCOA_PATH.is_file():
    COCOA_PATH = ROOT / "src" / "backend" / "macos_cocoa.rs"

WIN32_PATH = ROOT / "crates" / "nrg-win32" / "src" / "lib.rs"
if not WIN32_PATH.is_file():
    WIN32_PATH = ROOT / "src" / "backend" / "windows_win32.rs"

SOURCE = COCOA_PATH
SOURCES = {
    "cocoa": COCOA_PATH,
    "win32": WIN32_PATH,
}
UNSAFE_SITE = re.compile(r"\bunsafe\s*(?:\{|impl\b)")


def missing_safety_comments(source: str) -> list[int]:
    lines = source.splitlines()
    return [
        index + 1
        for index, line in enumerate(lines)
        if UNSAFE_SITE.search(line)
        and (index == 0 or not re.match(r"\s*//\s*SAFETY:", lines[index - 1]))
    ]


def self_test() -> bool:
    cases = (
        ("// SAFETY: valid.\nunsafe { call(); }\n", []),
        ("unsafe { call(); }\n", [1]),
        ("// SAFETY: valid.\nunsafe impl Trait for Type {}\n", []),
        ("#[allow(dead_code)]\nunsafe impl Trait for Type {}\n", [2]),
        ("// SAFETY: valid.\n\nunsafe { call(); }\n", [3]),
    )
    for source, expected in cases:
        actual = missing_safety_comments(source)
        if actual != expected:
            print(
                f"self-test failed: expected {expected}, got {actual}",
                file=sys.stderr,
            )
            return False
    print(f"SAFETY checker self-test passed ({len(cases)} cases)")
    return True


def check_source(source: Path = SOURCE) -> bool:
    missing = missing_safety_comments(source.read_text(encoding="utf-8"))
    if missing:
        joined = ", ".join(map(str, missing))
        print(f"{source.relative_to(ROOT)}: missing // SAFETY: above lines {joined}")
        return False
    print(f"{source.relative_to(ROOT)}: all unsafe blocks and impls have SAFETY comments")
    return True


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--backend", choices=tuple(SOURCES), default="cocoa")
    args = parser.parse_args()
    if args.self_test:
        return 0 if self_test() else 1
    return 0 if check_source(SOURCES[args.backend]) else 1


if __name__ == "__main__":
    raise SystemExit(main())
