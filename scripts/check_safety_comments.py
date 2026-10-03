#!/usr/bin/env python3
"""Require adjacent SAFETY comments for Cocoa unsafe blocks and impls."""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "src" / "backend" / "macos_cocoa.rs"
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


def check_source() -> bool:
    missing = missing_safety_comments(SOURCE.read_text(encoding="utf-8"))
    if missing:
        joined = ", ".join(map(str, missing))
        print(f"{SOURCE.relative_to(ROOT)}: missing // SAFETY: above lines {joined}")
        return False
    print(f"{SOURCE.relative_to(ROOT)}: all unsafe blocks and impls have SAFETY comments")
    return True


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return 0 if self_test() else 1
    return 0 if check_source() else 1


if __name__ == "__main__":
    raise SystemExit(main())
