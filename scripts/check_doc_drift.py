#!/usr/bin/env python3
"""Doc-drift lint for user-facing docs (dogfood report item 2).

Flags, in README.md, docs/guides/*.md, starter-template/README.md and the
book chapters:

* an MSRV / "Rust 1.NN or newer" claim that disagrees with the workspace
  `rust-version` in Cargo.toml;
* a `native-gui = { path = "..." }` dependency whose path points at the
  repository root (a virtual workspace) instead of `crates/native-gui`.

Rust snippets themselves are compiled by `cargo test --doc` through
`crates/native-gui/src/lib.rs` (the `guide` module).
"""
from __future__ import annotations

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

MSRV_PATTERNS = [
    re.compile(r"Rust (1\.\d+) or newer"),
    re.compile(r"MSRV[^\n]{0,40}?\b(1\.\d+)\b"),
    re.compile(r"(?:Rust|rustc) (1\.\d+)\b[^\n]{0,30}rust-version"),
]
PATH_DEP = re.compile(r'native-gui\s*=\s*\{[^}]*\bpath\s*=\s*"([^"]+)"')


def workspace_msrv() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    match = re.search(r'^rust-version\s*=\s*"([^"]+)"', text, re.M)
    if not match:
        raise SystemExit("rust-version not found in Cargo.toml")
    return match.group(1)


def user_docs() -> list[pathlib.Path]:
    files = [ROOT / "README.md", ROOT / "starter-template" / "README.md"]
    files += sorted((ROOT / "docs" / "guides").glob("*.md"))
    book = ROOT / "book"
    if book.is_dir():
        files += sorted(book.rglob("*.md"))
    return [path for path in files if path.is_file()]


def check(path: pathlib.Path, msrv: str) -> list[str]:
    problems = []
    for lineno, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        for pattern in MSRV_PATTERNS:
            for found in pattern.findall(line):
                if found != msrv:
                    problems.append(
                        f"{path.relative_to(ROOT)}:{lineno}: MSRV {found} != workspace rust-version {msrv}"
                    )
        for dep_path in PATH_DEP.findall(line):
            normalized = dep_path.rstrip("/")
            if not normalized.endswith("crates/native-gui"):
                problems.append(
                    f"{path.relative_to(ROOT)}:{lineno}: path dependency {dep_path!r} must point at "
                    "the facade crate (`.../crates/native-gui`), not the virtual workspace root"
                )
    return problems


def main() -> int:
    msrv = workspace_msrv()
    problems = [problem for path in user_docs() for problem in check(path, msrv)]
    for problem in problems:
        print(problem)
    if problems:
        print(f"check_doc_drift: {len(problems)} problem(s)")
        return 1
    print(f"check_doc_drift: ok (rust-version {msrv})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
