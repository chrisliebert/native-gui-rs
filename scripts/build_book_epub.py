#!/usr/bin/env python3
"""Build The Native Contract as an EPUB via pandoc.

Concatenates SUMMARY.md sections into a single markdown document and invokes
pandoc. Requires `pandoc` on PATH (install via apt/brew or pandoc.org).

Usage:
    python scripts/build_book_epub.py [-o path.epub]
"""
from __future__ import annotations

import argparse
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BOOK = ROOT / "book"
DEFAULT_OUT = BOOK / "the-native-contract.epub"
LINK_RE = re.compile(r"^\s*-\s*\[([^\]]+)\]\(([^)]+)\)\s*$")


def parse_summary(summary: Path) -> list[Path]:
    files: list[Path] = []
    for line in summary.read_text(encoding="utf-8").splitlines():
        m = LINK_RE.match(line)
        if not m:
            continue
        rel = m.group(2).strip()
        path = (BOOK / rel).resolve()
        if path.is_file():
            files.append(path)
        else:
            print(f"WARNING: SUMMARY entry missing: {rel}", file=sys.stderr)
    return files


def main() -> int:
    parser = argparse.ArgumentParser(description="Build The Native Contract EPUB with pandoc")
    parser.add_argument("-o", "--output", default=str(DEFAULT_OUT))
    args = parser.parse_args()

    pandoc = shutil.which("pandoc")
    if not pandoc:
        print("ERROR: pandoc not found on PATH. Install pandoc, then re-run.", file=sys.stderr)
        return 1

    files = parse_summary(BOOK / "SUMMARY.md")
    if not files:
        print("ERROR: no sections found in SUMMARY.md", file=sys.stderr)
        return 1

    out = Path(args.output).resolve()
    out.parent.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="book-epub-") as tmp:
        combined = Path(tmp) / "book.md"
        parts: list[str] = []
        for f in files:
            body = f.read_text(encoding="utf-8")
            # Drop broken media illustrations cleanly (same policy as PDF builder).
            def drop_missing(match: re.Match[str]) -> str:
                alt, src = match.group(1), match.group(2)
                if src.startswith("http://") or src.startswith("https://"):
                    return match.group(0)
                target = (f.parent / src).resolve()
                if target.is_file():
                    return match.group(0)
                return f"<!-- missing image: {src} ({alt}) -->"

            body = re.sub(r"!\[([^\n\]]*)\]\(([^)\s]+)\)", drop_missing, body)
            parts.append(body.rstrip() + "\n\n\\newpage\n\n")
        combined.write_text("".join(parts), encoding="utf-8")

        cmd = [
            pandoc,
            str(combined),
            "-o",
            str(out),
            "--from=markdown",
            "--to=epub3",
            f"--resource-path={BOOK}:{ROOT}",
            "--toc",
            "--toc-depth=2",
            "-M",
            "title=The Native Contract",
            "-M",
            "author=Chris Liebert",
        ]
        print("Executing:", " ".join(cmd))
        res = subprocess.run(cmd, capture_output=True, text=True)
        if res.returncode != 0:
            print(res.stderr or res.stdout, file=sys.stderr)
            return res.returncode

    size_mb = out.stat().st_size / (1024 * 1024)
    print(f"SUCCESS: EPUB -> {out} ({size_mb:.2f} MB)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
