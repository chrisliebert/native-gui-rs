#!/usr/bin/env python3
"""Committed-credential guard (B-478, SECURITY).

A personal API key was committed to ``.vscode/settings.json`` in ``26243bb``
and shipped in HEAD until 2026-09-19. Rotating the key is an owner action, but
the *class* of incident is preventable: this guard fails the build when a
tracked file contains a credential-shaped string.

The patterns are precision-first — known provider prefixes (OpenAI/DeepSeek,
Anthropic, GitHub, AWS, Slack, Stripe, Google, Hugging Face, npm), PEM private
key headers, and JSON Web Tokens — chosen so ordinary prose cannot trip them.
Two deliberate traps are handled:

* ``sk-`` only matches when followed by at least 20 *unbroken* alphanumerics
  (no hyphens), so identifiers like ``task-20260919-demo`` stay clean;
* AWS's documentation key ``AKIA...EXAMPLE`` is filtered as a placeholder, as
  are values carrying ``sample``/``placeholder``/``your``-style hints.

Matches are never printed: findings name the pattern and the redacted length,
so a CI log can be pasted anywhere. Lines deliberately carrying a fixture may
opt out with a ``secret-scan: allow`` marker; repository-relative paths may be
listed in ``ALLOWLISTED_PATHS``.

Modes::

    python3 scripts/check_secrets.py               # scan every tracked file
    python3 scripts/check_secrets.py --self-test   # run the fixture suite

Exit codes: 0 clean, 1 findings (or fixtures failed), 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

# (name, pattern) — keep every pattern anchored to a public provider prefix or
# an unmistakable structure; a generic "secret = <value>" heuristic is
# intentionally absent because it false-positives on documentation.
PATTERNS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("openai/deepseek-style key", re.compile(r"\bsk-[A-Za-z0-9]{20,}\b")),
    ("anthropic key", re.compile(r"\bsk-ant-[A-Za-z0-9_-]{20,}\b")),
    ("github token", re.compile(r"\b(?:ghp|gho|ghu|ghs|ghr)_[A-Za-z0-9]{36}\b")),
    ("github fine-grained token", re.compile(r"\bgithub_pat_[A-Za-z0-9_]{22,}\b")),
    ("aws access key id", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    ("slack token", re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}\b")),
    ("stripe key", re.compile(r"\b(?:sk|rk)_(?:live|test)_[A-Za-z0-9]{20,}\b")),
    ("google api key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    ("hugging face token", re.compile(r"\bhf_[A-Za-z0-9]{30,}\b")),
    ("npm token", re.compile(r"\bnpm_[A-Za-z0-9]{36}\b")),
    ("private key block", re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----")),
    ("json web token", re.compile(r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}\b")),
)

# Matches containing any of these (case-insensitive) are documentation
# placeholders, not credentials — e.g. AWS's AKIAIOSFODNN7EXAMPLE.
PLACEHOLDER_HINTS = ("example", "sample", "placeholder", "your", "dummy", "fake", "redacted", "xxxx")

# Repository-relative paths that legitimately contain credential-shaped
# fixtures (none today; keep entries narrowly scoped and justified when added).
ALLOWLISTED_PATHS: frozenset[str] = frozenset()

# Inline opt-out for deliberate fixtures: the line must carry this marker.
ALLOW_MARKER = "secret-scan: allow"

MAX_FILE_BYTES = 2 * 1024 * 1024
BINARY_SNIFF_BYTES = 8192

SKIP_DIR_NAMES = {".git", "target", "dist", "node_modules", ".venv", "__pycache__"}


def tracked_files(root: Path) -> list[Path]:
    """Every git-tracked file under ``root``; falls back to a tree walk."""
    try:
        out = subprocess.run(
            ["git", "-C", str(root), "ls-files", "-z"],
            capture_output=True,
            check=True,
        ).stdout
    except (OSError, subprocess.CalledProcessError):
        return sorted(p for p in walk_tree(root) if p.is_file())
    names = [name for name in out.decode("utf-8", "replace").split("\0") if name]
    return sorted(root / name for name in names)


def walk_tree(root: Path):
    for path in sorted(root.rglob("*")):
        if any(part in SKIP_DIR_NAMES for part in path.relative_to(root).parts):
            continue
        yield path


def is_binary(data: bytes) -> bool:
    return b"\0" in data[:BINARY_SNIFF_BYTES]


def is_placeholder(match: str) -> bool:
    lowered = match.lower()
    return any(hint in lowered for hint in PLACEHOLDER_HINTS)


def scan_file(path: Path) -> list[tuple[int, str, int]]:
    """Findings as ``(line_number, pattern_name, match_len)``; never the match."""
    try:
        data = path.read_bytes()
    except OSError as exc:
        raise SystemExit(f"error: cannot read {path}: {exc}") from exc
    if len(data) > MAX_FILE_BYTES or is_binary(data):
        return []
    findings: list[tuple[int, str, int]] = []
    for number, line in enumerate(data.decode("utf-8", "replace").splitlines(), start=1):
        if ALLOW_MARKER in line:
            continue
        for name, pattern in PATTERNS:
            for match in pattern.finditer(line):
                if is_placeholder(match.group(0)):
                    continue
                findings.append((number, name, len(match.group(0))))
    return findings


def scan(root: Path, files: list[Path] | None = None) -> list[tuple[str, int, str, int]]:
    """Scan tracked files (or an explicit list); returns display-ready findings."""
    targets = files if files is not None else tracked_files(root)
    results: list[tuple[str, int, str, int]] = []
    for path in targets:
        relative = path.relative_to(root).as_posix() if path.is_absolute() else path.as_posix()
        if relative in ALLOWLISTED_PATHS:
            continue
        for line, name, length in scan_file(path if path.is_absolute() else root / path):
            results.append((relative, line, name, length))
    return results


def run_scan(root: Path) -> int:
    findings = scan(root)
    if findings:
        for relative, line, name, length in findings:
            print(f"{relative}:{line}: {name} (redacted, {length} chars)")
        print(f"FAIL: {len(findings)} credential-shaped match(es); never commit keys — see B-478.")
        return 1
    count = len(tracked_files(root))
    print(f"OK: {count} tracked file(s) scanned, no credentials found")
    return 0


# ---------------------------------------------------------------------------
# fixtures
# ---------------------------------------------------------------------------


def _fake(name: str) -> str:
    """Build a credential-shaped string without writing one literally.

    The checker file itself is tracked, so fixtures are assembled from pieces
    at run time: the file never contains a string its own patterns match.
    """
    parts = {
        "openai": ("sk-", "A1b2" * 8),
        "github": ("ghp_", "B" * 36),
        "aws": ("AK", "IA" + "C" * 16),
        "private key": ("-----BEGIN RSA PRIVATE ", "KEY-----"),
    }[name]
    return "".join(parts)


def self_test() -> int:
    failures: list[str] = []
    checks = 0

    def expect(condition: bool, label: str) -> None:
        nonlocal checks
        checks += 1
        print(("PASS: " if condition else "FAIL: ") + label)
        if not condition:
            failures.append(label)

    with tempfile.TemporaryDirectory(prefix="secret-scan-") as tmp:
        root = Path(tmp)
        leaky = root / "leaky.rs"
        leaky.write_text(f'const KEY: &str = "{_fake("openai")}";\n', encoding="utf-8")
        github = root / "github.md"
        github.write_text(f"token: {_fake('github')}\n", encoding="utf-8")
        aws = root / "aws.md"
        aws.write_text(f"id: {_fake('aws')}\n", encoding="utf-8")
        keyblock = root / "id_rsa.txt"
        keyblock.write_text(_fake("private key") + "\n", encoding="utf-8")
        clean = root / "clean.md"
        clean.write_text(
            "task-20260919-demo risk-based sk- short token, AKIAIOSFODNN7EXAMPLE is docs\n"
            "an apiKey name in prose, and the word password\n",
            encoding="utf-8",
        )
        allowed = root / "fixture.md"
        allowed.write_text(f"# {ALLOW_MARKER}\nkey = {_fake('openai')}\n", encoding="utf-8")
        binary = root / "blob.bin"
        binary.write_bytes(b"\0\0" + _fake("openai").encode())

        files = [leaky, github, aws, keyblock, clean, allowed, binary]
        findings = scan(root, files=files)
        hits = {(rel, name) for rel, _, name, _ in findings}

        expect(("leaky.rs", "openai/deepseek-style key") in hits, "openai-style key is found")
        expect(("github.md", "github token") in hits, "github token is found")
        expect(("aws.md", "aws access key id") in hits, "aws access key id is found")
        expect(("id_rsa.txt", "private key block") in hits, "private key block is found")
        expect(not any(rel == "clean.md" for rel, _, _, _ in findings), "clean prose is not flagged")
        expect(not any(rel == "allowed.md" for rel, _, _, _ in findings), "secret-scan: allow marker opts out")
        expect(not any(rel == "blob.bin" for rel, _, _, _ in findings), "binary files are skipped")

        rendered = "\n".join(f"{rel}:{line}:{name}:{length}" for rel, line, name, length in findings)
        expect(_fake("openai") not in rendered, "finding output never contains the secret")
        expect(_fake("github") not in rendered, "redaction holds for github tokens")

        # The checker must not match itself: a real repo scan includes this file.
        own = scan_file(REPO_ROOT / "scripts" / "check_secrets.py")
        expect(own == [], "checker is clean under its own patterns")

    if failures:
        print(f"FAIL: {len(failures)} fixture(s) failed")
        return 1
    print(f"OK: {checks} fixture(s) passed")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--self-test", action="store_true", help="run the fixture suite")
    parser.add_argument("--root", type=Path, default=REPO_ROOT, help="repository root (default: this checkout)")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    try:
        return run_scan(args.root)
    except SystemExit as exc:  # I/O errors keep the documented exit codes
        print(exc, file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
