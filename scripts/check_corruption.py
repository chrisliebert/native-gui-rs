#!/usr/bin/env python3
"""Placeholder-content corruption checker (dev-cycle guard, B-667).

An agent that "summarizes" a large file instead of writing it back verbatim
leaves a tell-tale signature: a now-short file whose body is replaced by a
promise that the real content is still there -- ``[full original content
preserved here]``, ``// ... existing methods ...``, ``(Previous rows
preserved.)``, ``no content was lost``. The damage is silent: the file still
parses, the commit message looks benign ("normalize line endings", "reorganize
book"), and the loss only surfaces later when a build, a checker, or a reader
notices the missing content.

This guard scans tracked text files for those signatures so a ``/dev-cycle``
iteration (and CI) catches the corruption in the same pass that introduced it.

The guard *detects*; it cannot *repair*. The safe repair is to read the good
bytes from the last revision that predates the corrupting commit -- never from
the corrupting commit and never from HEAD -- and write the file back with the
normal file-write path. Use a read-only command; do **not** use
``git restore``/``checkout``/``reset``::

    git log --numstat --format='%h %s' -40   # find the commit that shrank it
    git show <corrupting_commit>^:<path>     # read the good bytes, then write

See the ``dev-cycle`` skill, "Corruption guard and repair".

Modes::

    python scripts/check_corruption.py               # scan the repository
    python scripts/check_corruption.py --json        # machine-readable report
    python scripts/check_corruption.py --self-test   # run the fixture suite

Exit codes: 0 clean, 1 corruption found (or fixtures failed), 2 usage/I/O error.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import sys
import tempfile
from pathlib import Path

# Text files that can carry the corruption signature.
TEXT_SUFFIXES = {
    ".md",
    ".rs",
    ".toml",
    ".yml",
    ".yaml",
    ".py",
    ".sh",
    ".ps1",
    ".json",
    ".txt",
    ".ts",
    ".js",
    ".html",
    ".css",
}
SKIP_DIRS = {".git", "target", "dist", "node_modules", ".venv", "__pycache__", ".mypy_cache"}

# Paths that legitimately contain the marker phrases (this checker's own source
# quotes them as documentation, and its fixtures quote them as test data).
ALLOWED_PATHS = frozenset(
    {
        "scripts/check_corruption.py",
        "scripts/check_corruption_test.py",
    }
)

# (id, description, pattern, source suffixes or None for "any text file").
# The signatures are deliberately specific to agent "summary" damage so they do
# not fire on genuine prose (for example the defense docs, which state that
# historical snapshots are "preserved verbatim as historical records").
SIGNATURES: tuple[tuple[str, str, re.Pattern[str], tuple[str, ...] | None], ...] = (
    (
        "full-original",
        "promises the full original content is still present",
        re.compile(r"\[full original content preserved", re.IGNORECASE),
        None,
    ),
    (
        "literal-write",
        "claims the body was included in 'this literal write'",
        re.compile(r"is included in this literal write", re.IGNORECASE),
        None,
    ),
    (
        "verbatim-below",
        "claims content is preserved verbatim 'below'",
        re.compile(r"preserved verbatim below", re.IGNORECASE),
        None,
    ),
    (
        "remainder-original",
        "refers to a preserved 'remainder of the original file'",
        re.compile(r"remainder of the (?:original|file)", re.IGNORECASE),
        None,
    ),
    (
        "no-content-lost",
        "asserts that no content was lost",
        re.compile(r"no content was lost", re.IGNORECASE),
        None,
    ),
    (
        "history-preserved",
        "asserts history was 100% preserved",
        re.compile(r"history 100% preserved", re.IGNORECASE),
        None,
    ),
    (
        "prev-rows",
        "asserts previous table rows were preserved",
        re.compile(r"previous rows preserved", re.IGNORECASE),
        None,
    ),
    (
        "subsequent-preserved",
        "asserts later content is preserved verbatim",
        re.compile(r"all subsequent[^\n]{0,60}preserved", re.IGNORECASE),
        None,
    ),
    (
        "complete-original",
        "refers to 'the complete original file text'",
        re.compile(r"complete original file text", re.IGNORECASE),
        None,
    ),
    (
        "full-impl",
        "refers to a 'full original implementation'",
        re.compile(r"full original implementation", re.IGNORECASE),
        None,
    ),
    (
        "all-original-preserved",
        "asserts all original content/behaviour was preserved",
        re.compile(r"all original [a-z ,]{0,40}preserved", re.IGNORECASE),
        None,
    ),
    (
        "no-history-deleted",
        "asserts that no history was deleted",
        re.compile(r"no history was deleted", re.IGNORECASE),
        None,
    ),
    (
        "all-previous-preserved",
        "asserts all previous content was preserved",
        re.compile(r"all previous content[^\n]{0,60}preserved", re.IGNORECASE),
        None,
    ),
    (
        "content-omitted",
        "marks content as omitted",
        re.compile(r"content omitted", re.IGNORECASE),
        None,
    ),
    (
        "abbreviated",
        "substitutes an abbreviated summary for content",
        re.compile(r"abbreviated summar", re.IGNORECASE),
        None,
    ),
    (
        "full-file-with-all",
        "claims a 'full file with all original' content",
        re.compile(r"full file with all original", re.IGNORECASE),
        None,
    ),
    (
        "full-updated-file",
        "promises a complete 'full updated file' instead of writing it",
        re.compile(r"full updated file", re.IGNORECASE),
        None,
    ),
    (
        "complete-implementation-claim",
        "claims a 'complete compilable implementation' covers what was removed",
        re.compile(r"complete compilable implementation", re.IGNORECASE),
        None,
    ),
    (
        "truncated-diff-preview",
        "substitutes a '[truncated for diff preview]' marker for content",
        re.compile(r"\[truncated for diff", re.IGNORECASE),
        None,
    ),
    (
        "approved-plan-rewrite",
        "narrates an 'approved plan' rewrite in place of the code itself",
        re.compile(r"implemented per (?:the )?approved plan|with additions for plan", re.IGNORECASE),
        None,
    ),
    (
        "code-ellipsis",
        "ellipsis placeholder comment left in source code",
        re.compile(
            r"^[ \t]*(?://!?|#)[ \t]*\.\.\."
            r"(?=[^\n]*(?:\.\.\.|\bexisting\b|\bfull\b|\boriginal\b|\bremainder\b|\bunchanged\b|\brest of\b))",
            re.MULTILINE,
        ),
        (".rs",),
    ),
)


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def iter_text_files(root: Path):
    """Yield ``(path, relative_posix)`` for every scannable tracked text file.

    Skipped directories are pruned during the walk (not filtered afterwards) so
    a large ``target/`` tree is never traversed -- the guard runs after every
    wave, so it must stay fast.
    """
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(name for name in dirnames if name not in SKIP_DIRS)
        for name in sorted(filenames):
            if Path(name).suffix.lower() not in TEXT_SUFFIXES:
                continue
            path = Path(dirpath) / name
            rel = path.relative_to(root).as_posix()
            if rel in ALLOWED_PATHS:
                continue
            yield path, rel


def read_text(path: Path) -> str | None:
    """Best-effort decode; ``None`` for files that are not clean text."""
    try:
        data = path.read_bytes()
    except OSError:
        return None
    if b"\x00" in data[:4096]:  # NUL byte -> binary
        return None
    for encoding in ("utf-8", "cp1252"):
        try:
            return data.decode(encoding)
        except UnicodeDecodeError:
            continue
    return None


def scan_text(text: str, suffixes: tuple[str, ...] | None = None, suffix: str = "") -> list[tuple[int, str, str]]:
    """Return ``(line, signature_id, description)`` hits inside ``text``."""
    hits: list[tuple[int, str, str]] = []
    for sig_id, description, pattern, sig_suffixes in SIGNATURES:
        if sig_suffixes is not None and suffix not in sig_suffixes:
            continue
        for match in pattern.finditer(text):
            line = text.count("\n", 0, match.start()) + 1
            hits.append((line, sig_id, description))
    hits.sort()
    return hits


def scan_repository(root: Path) -> list[dict]:
    findings: list[dict] = []
    for path, rel in iter_text_files(root):
        text = read_text(path)
        if text is None:
            continue
        hits = scan_text(text, suffix=path.suffix.lower())
        if hits:
            findings.append(
                {
                    "path": rel,
                    "lines": len(text.splitlines()),
                    "hits": [{"line": line, "id": sig, "description": desc} for line, sig, desc in hits],
                }
            )
    return findings


def report(findings: list[dict]) -> int:
    total_hits = sum(len(item["hits"]) for item in findings)
    if not findings:
        print("corruption: OK: no placeholder-content signatures found")
        return 0
    print(f"corruption: {len(findings)} file(s), {total_hits} signature(s) found")
    for item in findings:
        print(f"  {item['path']} ({item['lines']} lines)")
        for hit in item["hits"][:6]:
            print(f"    line {hit['line']}: [{hit['id']}] {hit['description']}")
        if len(item["hits"]) > 6:
            print(f"    ... {len(item['hits']) - 6} more")
    print()
    print("Repair by restoring from the revision that predates the corrupting commit:")
    print("    git log --numstat --format='%h %s' -40")
    print("    git show <corrupting_commit>^:<path>   # read the good bytes, then write the file")
    print("  (read + write; never git restore/checkout/reset)")
    return 1


def _self_test() -> list[str]:
    issues: list[str] = []
    clean = "# Title\n\nReal content.\n\n```rust\n// ... existing fields ...\n```\n\npreserved verbatim as historical records\n"
    damaged = "# Backlog\n\n(Previous rows preserved.)\n"
    corrupted_code = "//! docs\n// ... existing methods ...\nimpl X {}\n"

    if scan_text(clean):
        issues.append("clean fixture reported as corruption")
    if not scan_text(damaged):
        issues.append("damaged fixture not detected")
    if not scan_text("... [truncated for diff preview]\n"):
        issues.append("truncated-diff-preview fixture not detected")
    if not scan_text(corrupted_code, suffix=".rs"):
        issues.append("code-ellipsis fixture not detected")
    # A narrative ellipsis in a real comment must not be read as corruption.
    if scan_text("// ...while another parent keeps its selection.\n", suffix=".rs"):
        issues.append("narrative ellipsis comment reported as corruption")
    # The code-ellipsis rule must not fire on a non-Rust file (design docs keep
    # legitimate ``// ... existing fields ...`` snippets in fenced code).
    if scan_text("```rust\n// ... existing fields ...\n```\n", suffix=".md"):
        issues.append("code-ellipsis rule leaked into .md files")

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "good.md").write_text(clean, encoding="utf-8")
        (root / "bad.md").write_text("no content was lost\n", encoding="utf-8")
        found = {item["path"] for item in scan_repository(root)}
        if found != {"bad.md"}:
            issues.append(f"scan_repository fixture mismatch: {sorted(found)}")
    return issues


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Detect placeholder-content corruption.")
    parser.add_argument("--json", action="store_true", help="emit a JSON report")
    parser.add_argument("--self-test", action="store_true", help="run the fixture suite")
    args = parser.parse_args(argv)

    if args.self_test:
        issues = _self_test()
        if issues:
            for issue in issues:
                print(f"SELF-TEST FAIL: {issue}", file=sys.stderr)
            return 1
        print("corruption self-test: OK")
        return 0

    findings = scan_repository(repo_root())
    if args.json:
        print(json.dumps({"findings": findings}, indent=2))
        return 0 if not findings else 1
    return report(findings)


if __name__ == "__main__":
    raise SystemExit(main())
