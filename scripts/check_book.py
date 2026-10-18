#!/usr/bin/env python3
"""Book hygiene checker for *The Native Contract* (``book/``).

Checks:
1. SUMMARY.md links resolve, and every chapter/appendix/front file (and part
   intro) appears in SUMMARY.md (no orphans).
2. Chapter skeleton: ``ch-*.md`` files contain ``## Summary``, ``## Try it`` and a
   ``*Sources:*`` line; ``ap-*.md`` files require ``*Sources:*`` only (appendices
   use the lighter skeleton documented in ``meta/STYLE.md``).
3. Every relative Markdown link to a ``.md`` file under ``book/`` resolves.
4. ``meta/OUTLINE.md`` references exist on disk, and every chapter/appendix file is
   referenced from the outline (part intros are exempt).
5. ``--pages`` prints word counts per content file and the totals used by
   ``meta/OUTLINE.md`` (1 page = 300 words).

Usage:
    python scripts/check_book.py [--root book] [--pages] [--self-test]

Exit codes: 0 = clean, 1 = issues found (or self-test failure).
"""

from __future__ import annotations

import argparse
import re
import sys
import tempfile
from pathlib import Path

LINK_RE = re.compile(r"\]\(([^)#]+?\.md)(?:#[^)]*)?\)")
IMAGE_RE = re.compile(r"!\[[^\]]*\]\(([^)#]+?)(?:#[^)]*)?\)")
BACKTICK_RE = re.compile(r"`((?:part-[^`/]+|appendices|front)/[^`]+\.md)`")
WORDS_PER_PAGE = 300


def _rel(root: Path, path: Path) -> str:
    return path.relative_to(root).as_posix()


def check_root(root: Path) -> list[str]:
    """Return the list of issues found under ``root``."""
    issues: list[str] = []
    files = sorted(root.rglob("*.md"))
    if not files:
        return [f"{root}: no Markdown files found"]

    # 3. relative links and image references everywhere
    for f in files:
        text = f.read_text(encoding="utf-8")
        for m in LINK_RE.finditer(text):
            target = (f.parent / m.group(1)).resolve()
            if not target.exists():
                issues.append(f"{_rel(root, f)}: broken link -> {m.group(1)}")
        for m in IMAGE_RE.finditer(text):
            img_src = m.group(1).strip()
            if img_src.startswith("http://") or img_src.startswith("https://") or img_src.startswith("data:"):
                continue
            target = (f.parent / img_src).resolve()
            if not target.exists():
                issues.append(f"{_rel(root, f)}: broken image -> {img_src}")

    # 1 + 2. summary parity and chapter skeletons
    summary = root / "SUMMARY.md"
    linked: set[str] = set()
    if not summary.exists():
        issues.append("SUMMARY.md missing")
    else:
        text = summary.read_text(encoding="utf-8")
        for m in LINK_RE.finditer(text):
            rel = m.group(1).lstrip("./")
            linked.add(rel)
            if not (root / rel).exists():
                issues.append(f"SUMMARY.md: missing target {rel}")
        for f in files:
            rel = _rel(root, f)
            if rel.count("/") == 1 and rel.split("/", 1)[0] in (
                "part-1-foundations",
                "part-2-building-applications",
                "part-3-backends",
                "part-4-quality",
                "part-5-case-studies",
                "part-6-contributing-and-future",
                "appendices",
                "front",
            ):
                if rel not in linked:
                    issues.append(f"{rel}: not referenced from SUMMARY.md")

    for f in files:
        name = f.name
        text = f.read_text(encoding="utf-8")
        if name.startswith("ch-"):
            for marker in ("## Summary", "## Try it", "*Sources:*"):
                if marker not in text:
                    issues.append(f"{_rel(root, f)}: missing {marker}")
        elif name.startswith("ap-") and "*Sources:*" not in text:
            issues.append(f"{_rel(root, f)}: missing *Sources:*")

    # 4. outline references
    outline = root / "meta" / "OUTLINE.md"
    if outline.exists():
        text = outline.read_text(encoding="utf-8")
        referenced = {m.group(1) for m in BACKTICK_RE.finditer(text)}
        for f in files:
            rel = _rel(root, f)
            if rel.count("/") != 1 or f.name == "00-part-intro.md":
                continue
            if rel.split("/", 1)[0] in ("part-1-foundations", "part-2-building-applications",
                                        "part-3-backends", "part-4-quality",
                                        "part-5-case-studies",
                                        "part-6-contributing-and-future", "appendices"):
                if rel not in referenced:
                    issues.append(f"{rel}: not referenced from meta/OUTLINE.md")
    else:
        issues.append("meta/OUTLINE.md missing")

    # 5. code parity for WidgetKind, UiEvent, and GuiError
    issues.extend(check_code_parity(root.parent, root))

    return issues


def check_code_parity(repo_root: Path, book_root: Path) -> list[str]:
    """Check parity between core Rust enum definitions and book reference chapters."""
    issues: list[str] = []
    core_src = repo_root / "crates" / "native-gui-core" / "src"
    if not core_src.is_dir():
        return issues

    # 1. WidgetKind in Appendix A
    widgets_rs = core_src / "widgets.rs"
    ap_a_path = book_root / "appendices" / "ap-a-widget-quick-reference.md"
    if widgets_rs.exists() and ap_a_path.exists():
        w_text = widgets_rs.read_text(encoding="utf-8")
        m = re.search(r"pub enum WidgetKind\s*\{(.*?)\n\}", w_text, re.DOTALL)
        if m:
            raw_lines = [
                line.strip().rstrip(",")
                for line in m.group(1).splitlines()
                if line.strip()
                and not line.strip().startswith("//")
                and not line.strip().startswith("#")
                and not line.strip().startswith("/*")
                and not line.strip().startswith("*")
            ]
            w_variants = [re.sub(r"[\s\{].*", "", v).strip() for v in raw_lines if v]
            ap_a_text = ap_a_path.read_text(encoding="utf-8")
            for kind in w_variants:
                if f"`{kind}`" not in ap_a_text:
                    issues.append(f"appendices/ap-a-widget-quick-reference.md: missing WidgetKind::{kind}")

    # 2. UiEvent in Appendix B
    events_rs = core_src / "events.rs"
    ap_b_path = book_root / "appendices" / "ap-b-event-catalog.md"
    if events_rs.exists() and ap_b_path.exists():
        e_text = events_rs.read_text(encoding="utf-8")
        m = re.search(r"pub enum UiEvent\s*\{(.*?)\n\}", e_text, re.DOTALL)
        if m:
            e_variants = re.findall(r"^\s{4}([A-Z][A-Za-z0-9_]+)\b", m.group(1), re.MULTILINE)
            ap_b_text = ap_b_path.read_text(encoding="utf-8")
            for event in e_variants:
                if f"`{event}`" not in ap_b_text and f"UiEvent::{event}" not in ap_b_text:
                    issues.append(f"appendices/ap-b-event-catalog.md: missing UiEvent::{event}")

    # 3. GuiError in Chapter 39
    error_rs = core_src / "error.rs"
    ch_39_path = book_root / "part-3-backends" / "ch-39-error-handling.md"
    if error_rs.exists() and ch_39_path.exists():
        err_text = error_rs.read_text(encoding="utf-8")
        m = re.search(r"pub enum GuiError\s*\{(.*?)\n\}", err_text, re.DOTALL)
        if m:
            err_variants = re.findall(r"^\s{4}([A-Z][A-Za-z0-9_]+)\b", m.group(1), re.MULTILINE)
            ch_39_text = ch_39_path.read_text(encoding="utf-8")
            for err in err_variants:
                if f"`{err}`" not in ch_39_text:
                    issues.append(f"part-3-backends/ch-39-error-handling.md: missing GuiError::{err}")

    return issues


def print_pages(root: Path) -> None:
    total_words = 0
    total_files = 0
    for f in sorted(root.rglob("*.md")):
        rel = _rel(root, f)
        if rel.startswith("meta/") or rel in ("README.md", "SUMMARY.md"):
            continue
        words = len(f.read_text(encoding="utf-8").split())
        total_words += words
        total_files += 1
        print(f"{rel}\t{words}\t{words / WORDS_PER_PAGE:.1f} pp")
    print(
        f"TOTAL\t{total_files} files\t{total_words} words\t"
        f"{total_words / WORDS_PER_PAGE:.1f} pp"
    )


def self_test() -> int:
    """Fixture checks for the checker itself (house pattern: checkers are tested)."""
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "part-1-foundations").mkdir()
        (root / "front").mkdir()
        (root / "meta").mkdir()
        (root / "SUMMARY.md").write_text(
            "# Summary\n\n- [One](part-1-foundations/ch-01-one.md)\n", encoding="utf-8"
        )
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        (root / "meta" / "OUTLINE.md").write_text(
            "`part-1-foundations/ch-01-one.md`\n", encoding="utf-8"
        )
        healthy = check_root(root)
        if healthy:
            print(f"SELF-TEST FAIL: healthy fixture reported {healthy}")
            return 1

        (root / "front" / "x.md").write_text("[bad](../part-1-foundations/nope.md)\n![broken](nonexistent.png)\n", encoding="utf-8")
        (root / "part-1-foundations" / "ch-02-two.md").write_text("# Two\n", encoding="utf-8")
        (root / "SUMMARY.md").write_text(
            "# Summary\n\n- [One](part-1-foundations/ch-01-one.md)\n"
            "- [Two](part-1-foundations/ch-02-two.md)\n",
            encoding="utf-8",
        )
        issues = check_root(root)
        joined = "\n".join(issues)
        expected = ["broken link", "broken image", "missing ## Summary", "not referenced from meta/OUTLINE.md"]
        missing = [e for e in expected if e not in joined]
        if missing:
            print(f"SELF-TEST FAIL: expected {missing} in {issues}")
            return 1

        # Code-parity fixture tests
        repo_fixture = Path(tmp) / "fake_repo"
        fake_core = repo_fixture / "crates" / "native-gui-core" / "src"
        fake_core.mkdir(parents=True)
        fake_book = repo_fixture / "book"
        (fake_book / "appendices").mkdir(parents=True)
        (fake_book / "part-3-backends").mkdir(parents=True)

        (fake_core / "widgets.rs").write_text("pub enum WidgetKind {\n    Alpha,\n    Beta,\n}\n", encoding="utf-8")
        (fake_core / "events.rs").write_text("pub enum UiEvent {\n    First,\n    Second,\n}\n", encoding="utf-8")
        (fake_core / "error.rs").write_text("pub enum GuiError {\n    BadInput,\n    Failed,\n}\n", encoding="utf-8")

        (fake_book / "appendices" / "ap-a-widget-quick-reference.md").write_text("| `Alpha` | `Beta` |\n", encoding="utf-8")
        (fake_book / "appendices" / "ap-b-event-catalog.md").write_text("| `First` | `Second` |\n", encoding="utf-8")
        (fake_book / "part-3-backends" / "ch-39-error-handling.md").write_text("| `BadInput` | `Failed` |\n", encoding="utf-8")

        parity_ok = check_code_parity(repo_fixture, fake_book)
        if parity_ok:
            print(f"SELF-TEST FAIL: healthy parity fixture reported {parity_ok}")
            return 1

        # Drift fixture: remove Beta, Second, Failed
        (fake_book / "appendices" / "ap-a-widget-quick-reference.md").write_text("| `Alpha` |\n", encoding="utf-8")
        (fake_book / "appendices" / "ap-b-event-catalog.md").write_text("| `First` |\n", encoding="utf-8")
        (fake_book / "part-3-backends" / "ch-39-error-handling.md").write_text("| `BadInput` |\n", encoding="utf-8")

        parity_drift = check_code_parity(repo_fixture, fake_book)
        drift_joined = "\n".join(parity_drift)
        expected_drift = ["missing WidgetKind::Beta", "missing UiEvent::Second", "missing GuiError::Failed"]
        missing_drift = [e for e in expected_drift if e not in drift_joined]
        if missing_drift:
            print(f"SELF-TEST FAIL: expected drift {missing_drift} in {parity_drift}")
            return 1

        print("SELF-TEST PASS (7 fixture expectations met)")
        return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Book hygiene checker")
    parser.add_argument("--root", default=None, help="book root (default: <repo>/book)")
    parser.add_argument("--pages", action="store_true", help="print page accounting")
    parser.add_argument("--self-test", action="store_true", help="run checker fixtures")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    root = Path(args.root) if args.root else Path(__file__).resolve().parent.parent / "book"
    if not root.is_dir():
        print(f"book root not found: {root}")
        return 1

    if args.pages:
        print_pages(root)

    issues = check_root(root)
    if issues:
        print(f"book hygiene: {len(issues)} issue(s)")
        for issue in issues:
            print(f"  - {issue}")
        return 1
    print("book hygiene: 0 issue(s)")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
