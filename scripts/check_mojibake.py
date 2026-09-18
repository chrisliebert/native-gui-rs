#!/usr/bin/env python3
"""Mojibake (UTF-8 / code-page corruption) checker and repairer (B-428, IRB-002).

Text written through a cp1252/latin-1 code-page round trip accumulates
multi-generation mojibake: ``—`` becomes ``â€"`` after one generation,
``Ã¢â‚¬â€""`` after two, ``ÃƒÆ'Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â¦`` after four. The
backlog and two defense documents shipped with up to six generations of this
damage, so the guard below detects known marker sequences *and* proves damage
by reversal: any non-ASCII run of at least ``MIN_REPAIR_LEN`` characters that
survives a lenient ``cp1252 -> UTF-8`` round trip back to a *different* string
is damaged by definition. The length floor keeps coincidences safe (the
legitimate ``×–`` in a pricing table reverses to Hebrew ``ז``); documents listed
in ``INTENTIONAL_MOJIBAKE_PATHS`` quote markers as examples and are skipped.

Modes::

    python scripts/check_mojibake.py               # check the default scope
    python scripts/check_mojibake.py --fix         # repair in place
    python scripts/check_mojibake.py --scan-all    # widen to every text file
    python scripts/check_mojibake.py --self-test   # run the fixture suite

The default scope is the adopter/evaluator reading path (root Markdown plus
``docs/**`` and ``book/**``). ``--fix`` rewrites only non-ASCII runs that
reverse to a different string, preserves line endings byte-for-byte, collapses
a leading BOM to exactly one, and drops zero-width spaces that were damage
artifacts; everything else in the file is left untouched. ``--self-test`` runs
inherited fixtures that lock the repair engine, the clean-text invariance
guarantee, and the byte-preserving file rewrite.

Exit codes: 0 clean, 1 damage found (or fixtures failed), 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

# Characters that only occur in cp1252/UTF-8 damage chains, never in clean
# English prose. Used as a second signal beside full reversal.
SUSPECT_MARKERS = ("Ãƒ", "Ã‚", "â€", "ï¿½", "Ã©", "Ã¨", "Ã´", "Ã§", "Ã¼", "Ã¶", "Ã¤")
RUN_RE = re.compile(r"[^\x00-\x7f]+")
DEFAULT_SCOPE = ("README.md", "AGENTS.md", "CHANGELOG.md", "CONTRIBUTING.md", "docs", "book")
TEXT_SUFFIXES = {".md", ".rs", ".toml", ".yml", ".yaml", ".py", ".sh", ".json", ".txt"}
SKIP_DIRS = {".git", "target", "dist", "node_modules", ".venv", "__pycache__"}
# Sub-paths that intentionally contain damaged text (fixtures, screenshots logs).
SKIP_PARTS = ("fixtures", "screenshots")
# Two-character Latin-1 runs can accidentally form valid UTF-8 (for example
# "×–" reverses to Hebrew ז), so only runs at least this long are treated as
# damage. Every real damage chain in the repository is far longer.
MIN_REPAIR_LEN = 3
# Documents that deliberately quote mojibake markers as examples (defense
# records, this checker's own docstring). The guard skips them; they are audit
# evidence, not damage.
INTENTIONAL_MOJIBAKE_PATHS = frozenset(
    {
        "docs/defense/phd-defense-confirmation-2026-09-18.md",
        "docs/defense/phd-defense-independent-review-2026-09-15.md",
        "scripts/check_mojibake.py",
    }
)
MAX_REPAIR_ROUNDS = 12


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def build_cp1252_table() -> dict[str, int]:
    """char -> byte table for cp1252 *plus* the C1 controls Python maps on decode.

    ``bytes([0x9d]).decode("cp1252")`` yields U+009D, but U+009D is not in the
    printable cp1252 encode chart, so a strict ``str.encode("cp1252")`` rejects
    it and the reversal stalls. The table adds those controls back so every
    byte the decode direction can produce can be encoded again.
    """
    table: dict[str, int] = {}
    for byte in range(256):
        try:
            char = bytes([byte]).decode("cp1252")
        except UnicodeDecodeError:
            continue
        table.setdefault(char, byte)
    for byte in range(0x80, 0xA0):
        table.setdefault(chr(byte), byte)
    return table


CP1252_TABLE = build_cp1252_table()


def _encode_lenient(text: str, table: dict[str, int]) -> bytes | None:
    out = bytearray()
    for char in text:
        byte = table.get(char)
        if byte is None:
            return None
        out.append(byte)
    return bytes(out)


def repair_once(text: str, table: dict[str, int] = CP1252_TABLE) -> str | None:
    """Reverse one UTF-8 -> cp1252 mistranslation step, or None when impossible."""
    raw = _encode_lenient(text, table)
    if raw is None:
        return None
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return None


def repair_run(run: str, table: dict[str, int] = CP1252_TABLE) -> tuple[str, int]:
    """Fully reverse a run; returns (repaired, rounds). Unchanged when not damage."""
    current = run
    rounds = 0
    while rounds < MAX_REPAIR_ROUNDS:
        nxt = repair_once(current, table)
        if nxt is None or nxt == current:
            break
        current = nxt
        rounds += 1
    return current, rounds


def _repair_run_with_split(run: str, table: dict[str, int]) -> tuple[str, int]:
    """Repair a run that mixes clean and damaged characters.

    Tries the whole run first (the common case), then peels the longest
    repairable prefix and/or suffix so a stray clean character (for example a
    surviving em dash glued to a damage chain) does not shield the damage.
    """
    if len(run) < MIN_REPAIR_LEN:
        return run, 0
    whole, rounds = repair_run(run, table)
    if rounds:
        return whole, rounds
    # Try suffixes longest-first (damage after clean text), then prefixes.
    for start in range(1, len(run) - 2):
        if len(run) - start < MIN_REPAIR_LEN:
            break
        candidate, sub_rounds = repair_run(run[start:], table)
        if sub_rounds:
            prefix, prefix_rounds = _repair_run_with_split(run[:start], table)
            if not prefix_rounds:
                prefix = run[:start]
            return prefix + candidate, prefix_rounds + sub_rounds
    for end in range(len(run) - 1, MIN_REPAIR_LEN - 1, -1):
        candidate, sub_rounds = repair_run(run[:end], table)
        if sub_rounds:
            suffix, suffix_rounds = _repair_run_with_split(run[end:], table)
            if not suffix_rounds:
                suffix = run[end:]
            return candidate + suffix, sub_rounds + suffix_rounds
    return run, 0


def repair_text(text: str, table: dict[str, int] = CP1252_TABLE) -> tuple[str, int, int]:
    """Repair every damaged run; returns (repaired_text, damaged_lines, spans_fixed)."""
    had_bom = text.startswith("\ufeff")
    lines = text.splitlines(keepends=True)
    out_lines: list[str] = []
    damaged_lines = 0
    spans = 0
    for line in lines:
        if not RUN_RE.search(line):
            out_lines.append(line)
            continue
        parts: list[str] = []
        cursor = 0
        line_spans = 0
        for match in RUN_RE.finditer(line):
            parts.append(line[cursor:match.start()])
            run = match.group(0)
            fixed, rounds = _repair_run_with_split(run, table)
            if rounds:
                fixed = fixed.replace("\ufeff", "")
                line_spans += 1
            parts.append(fixed)
            cursor = match.end()
        parts.append(line[cursor:])
        repaired_line = "".join(parts)
        if line_spans:
            damaged_lines += 1
            spans += line_spans
        out_lines.append(repaired_line)
    repaired = "".join(out_lines)
    # Keep exactly one leading BOM when the file had one; artifacts are dropped.
    if had_bom and not repaired.startswith("\ufeff"):
        repaired = "\ufeff" + repaired
    return repaired, damaged_lines, spans


def find_damage(text: str, table: dict[str, int] = CP1252_TABLE) -> list[tuple[int, str, str]]:
    """Return (line_number, run, repaired_run) for every damaged run in text."""
    found: list[tuple[int, str, str]] = []
    for number, line in enumerate(text.splitlines(), start=1):
        for match in RUN_RE.finditer(line):
            run = match.group(0)
            fixed, rounds = _repair_run_with_split(run, table)
            if rounds:
                found.append((number, run, fixed.replace("\ufeff", "")))
            elif any(marker in run for marker in SUSPECT_MARKERS):
                found.append((number, run, ""))  # residual damage we cannot reverse
    return found


def iter_target_files(root: Path, scan_all: bool) -> list[Path]:
    files: list[Path] = []
    seen: set[Path] = set()

    def add(path: Path) -> None:
        if path.is_file() and path not in seen:
            seen.add(path)
            files.append(path)

    def walk(directory: Path) -> None:
        for child in sorted(directory.iterdir()):
            if child.is_dir():
                if child.name in SKIP_DIRS:
                    continue
                walk(child)
            elif child.suffix.lower() in TEXT_SUFFIXES:
                add(child)

    for entry in DEFAULT_SCOPE:
        target = root / entry
        if target.is_file():
            add(target)
        elif target.is_dir():
            walk(target)
    if scan_all:
        walk(root)
    # Never let fixture/screenshot content trip the guard.
    return [f for f in files if not any(part in f.parts for part in SKIP_PARTS)]


def read_text(path: Path) -> str | None:
    try:
        return path.read_bytes().decode("utf-8")
    except (UnicodeDecodeError, OSError):
        return None


def is_intentional_mojibake(path: Path, root: Path | None = None) -> bool:
    """True when the path is a document that deliberately quotes mojibake markers."""
    base = root or repo_root()
    try:
        relative = path.resolve().relative_to(base).as_posix()
    except ValueError:
        return False
    return relative in INTENTIONAL_MOJIBAKE_PATHS


def check_paths(paths: list[Path], fix: bool) -> tuple[int, int, int]:
    """Returns (status, files_with_damage, total_spans)."""
    files_with_damage = 0
    total_spans = 0
    status = 0
    for path in paths:
        if is_intentional_mojibake(path):
            print(f"{path}: skipped (intentional mojibake examples)")
            continue
        text = read_text(path)
        if text is None:
            print(f"{path}: not valid UTF-8 (skipped)")
            status = max(status, 1)
            continue
        found = find_damage(text)
        if not found:
            continue
        files_with_damage += 1
        total_spans += len(found)
        if fix:
            repaired, damaged_lines, spans = repair_text(text)
            if repaired != text:
                path.write_bytes(repaired.encode("utf-8"))
                print(f"{path}: repaired {spans} span(s) on {damaged_lines} line(s)")
                remaining = find_damage(repaired)
                if remaining:
                    print(f"{path}: WARNING {len(remaining)} span(s) could not be repaired")
                    status = max(status, 1)
            else:
                print(f"{path}: {len(found)} span(s) detected but not repairable")
                status = max(status, 1)
        else:
            print(f"{path}: {len(found)} damaged span(s) on {len({n for n, _, _ in found})} line(s)")
            for number, run, fixed in found[:3]:
                preview = fixed if fixed else "(no repairable form)"
                print(f"  line {number}: {run[:48]!r} -> {preview[:48]!r}")
            if len(found) > 3:
                print(f"  ... and {len(found) - 3} more")
            status = max(status, 1)
    return status, files_with_damage, total_spans


def self_test() -> int:
    failures: list[str] = []

    def expect(name: str, condition: bool) -> None:
        if not condition:
            failures.append(name)

    def mojibake(text: str, generations: int) -> str:
        """Apply real code-page damage N times, exactly as the pipeline that broke the docs.

        Mirrors the lenient decode the bad writers used: cp1252 where defined,
        raw C1 control characters for the five undefined bytes (0x81, 0x8D,
        0x8F, 0x90, 0x9D), which is why the shipped files contain U+009D.
        """

        def damage_once(value: str) -> str:
            out: list[str] = []
            for byte in value.encode("utf-8"):
                try:
                    out.append(bytes([byte]).decode("cp1252"))
                except UnicodeDecodeError:
                    out.append(chr(byte))
            return "".join(out)

        for _ in range(generations):
            text = damage_once(text)
        return text

    # 1. Multi-generation chains reverse back to the intended character.
    em_dash = mojibake("\u2014", 5)
    fixed, rounds = repair_run(em_dash)
    expect("em-dash chain repairs to an em dash", fixed == "\u2014" and rounds > 0)
    arrow = mojibake("\u2192", 5)
    fixed, _ = repair_run(arrow)
    expect("arrow chain repairs to an arrow", fixed == "\u2192")
    for original in ("\u2013", "\u2026", "\u21c4", "\u2022", "\u00e9", "\u2265"):
        fixed, _ = repair_run(mojibake(original, 4))
        expect(f"chain for U+{ord(original):04X} repairs", fixed == original)

    # 2. Clean text must not change.
    clean = "caf\u00e9 \u2013 na\u00efve \u2014 p\u00e2te \u2192 \u65e5\u672c\u8a9e \u0627\u0644\u0639\u0631\u0628\u064a\u0629"
    fixed, rounds = repair_run(clean)
    expect("clean multilingual text is untouched", fixed == clean and rounds == 0)
    repaired, _, _ = repair_text(clean)
    expect("clean text survives repair_text", repaired == clean)

    # 2b. Short coincidences stay untouched and intentional docs are excluded.
    coincidence = "3\u00d7\u201310\u00d7"
    repaired, _, _ = repair_text(coincidence)
    expect("two-character coincidence stays untouched", repaired == coincidence)
    expect(
        "intentional docs are excluded",
        is_intentional_mojibake(repo_root() / "docs" / "defense" / "phd-defense-confirmation-2026-09-18.md"),
    )
    expect(
        "backlog is not excluded",
        not is_intentional_mojibake(repo_root() / "docs" / "backlog.md"),
    )

    # 3. Mixed line: ASCII preserved, damage repaired.
    mixed = f"See flags {em_dash} done\n"
    repaired, lines, spans = repair_text(mixed)
    expect("mixed line keeps ASCII", repaired == "See flags \u2014 done\n")
    expect("mixed line counts damage", lines == 1 and spans == 1)

    # 4. BOM normalization.
    bom = "\ufeff" + mojibake("\ufeff", 2) + "# Title\n"
    repaired, _, _ = repair_text(bom)
    expect("leading BOM collapses to one", repaired == "\ufeff# Title\n")
    no_bom = mojibake("\ufeff", 2) + "plain\n"
    repaired, _, _ = repair_text(no_bom)
    expect("mid-text BOM artifact is dropped", repaired == "plain\n")

    # 5. CRLF preservation and idempotence on a temp file.
    with tempfile.TemporaryDirectory() as tmp:
        sample = Path(tmp) / "sample.md"
        sample.write_bytes(f"# T\r\n{em_dash} {arrow}\r\nend\r\n".encode("utf-8"))
        text = sample.read_bytes().decode("utf-8")
        repaired, _, _ = repair_text(text)
        status, files, spans = check_paths([sample], fix=True)
        after = sample.read_bytes()
        expect("fix rewrites damaged file", status == 0 and files == 1 and spans == 2)
        expect("fix preserves CRLF", after.count(b"\r\n") == 3 and b"\r\n" in after)
        expect("repaired bytes use intended characters", after.decode("utf-8") == repaired)
        status2, files2, spans2 = check_paths([sample], fix=True)
        expect("fix is idempotent", status2 == 0 and files2 == 0 and spans2 == 0)
        # 6. Check mode passes clean files untouched.
        sample.write_bytes("plain\n".encode("utf-8"))
        status3, _, _ = check_paths([sample], fix=False)
        expect("clean file check passes", status3 == 0)

    if failures:
        for failure in failures:
            print(f"SELF-TEST FAIL: {failure}")
        return 1
    print("self-test: all fixtures passed")
    return 0


def main(argv: list[str] | None = None) -> int:
    try:  # never crash printing problem characters on a legacy console
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    except (AttributeError, OSError):
        pass
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--fix", action="store_true", help="repair damaged files in place")
    parser.add_argument("--scan-all", action="store_true", help="scan every text file under the root")
    parser.add_argument("--self-test", action="store_true", help="run the fixture suite")
    parser.add_argument("paths", nargs="*", help="explicit files/directories to check")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    root = repo_root()
    if args.paths:
        targets: list[Path] = []
        for raw in args.paths:
            target = Path(raw)
            if target.is_dir():
                targets.extend(sorted(p for p in target.rglob("*") if p.is_file()))
            else:
                targets.append(target)
    else:
        targets = iter_target_files(root, args.scan_all)

    status, files, spans = check_paths(targets, fix=args.fix)
    if status == 0:
        print(f"OK: {len(targets)} file(s) checked, no mojibake found")
    else:
        verb = "repair" if args.fix else "review"
        print(f"FAIL: {files} file(s) with {spans} damaged span(s); run with --fix to {verb}")
    return status


if __name__ == "__main__":
    sys.exit(main())
