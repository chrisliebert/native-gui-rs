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
6. Figure sequences: ``ch-*.md`` files have figure captions starting at
   ``*Figure N.1*`` and increasing monotonically (``1..K``) without duplicates or skips.
7. Navigation chain: every chapter (``ch-*.md``) has a valid ``**Next:**`` link
   matching the adjacent entry in ``SUMMARY.md``.
8. Comparison holds: no figure shows a capture listed in
   ``docs/screenshots/comparison-holds.json`` (a lane whose capture shows a
   different app state or a visible defect); such lanes print a Withheld cell.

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

sys.path.insert(0, str(Path(__file__).resolve().parent))
from screenshot_holds import held_references, load_holds  # noqa: E402

LINK_RE = re.compile(r"\]\(([^)#]+?\.md)(?:#[^)]*)?\)")
IMAGE_RE = re.compile(r"!\[[^\]]*\]\(([^)#]+?)(?:#[^)]*)?\)")
HTML_IMAGE_RE = re.compile(r"""<img\b[^>]*?\bsrc=["']([^"']+)["']""")
BACKTICK_RE = re.compile(r"`((?:part-[^`/]+|appendices|front)/[^`]+\.md)`")
FIGURE_RE = re.compile(r"\*Figure\s+(\d+)\.(\d+)")
NEXT_RE = re.compile(r"\*\*Next:\*\*\s*\[([^\]]+)\]\(([^)]+)\)")
PREV_RE = re.compile(r"\*\*Previous:\*\*\s*\[([^\]]+)\]\(([^)]+)\)")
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
            media_dir = (root / "media").resolve()
            if target == media_dir or media_dir in target.parents:
                continue
            if not target.exists():
                issues.append(f"{_rel(root, f)}: broken image -> {img_src}")
        for m in HTML_IMAGE_RE.finditer(text):
            img_src = m.group(1).strip()
            if img_src.startswith("http://") or img_src.startswith("https://") or img_src.startswith("data:"):
                continue
            target = (f.parent / img_src).resolve()
            media_dir = (root / "media").resolve()
            if target == media_dir or media_dir in target.parents:
                continue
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

    # 6. figure sequence in chapters
    issues.extend(check_figure_sequences(root))

    # 7. navigation chain across chapters
    issues.extend(check_navigation_chain(root))

    # 8. held screenshot lanes stay out of comparison figures
    holds_path = root.parent / "docs" / "screenshots" / "comparison-holds.json"
    if holds_path.is_file():
        issues.extend(check_comparison_holds(root, load_holds(holds_path)))

    return issues


def check_comparison_holds(root: Path, holds: dict) -> list[str]:
    """Flags figures that still show a held (mismatched or defective) capture."""
    issues: list[str] = []
    for path in sorted(root.rglob("*.md")):
        if "meta" in path.relative_to(root).parts:
            continue
        text = path.read_text(encoding="utf-8")
        for line, example, lane in held_references(text, holds):
            entry = holds[(example, lane)]
            issues.append(
                f"{_rel(root, path)}:{line}: shows held capture {lane}/{example} "
                f"({entry['backlog']}: {entry['reason']}); print a Withheld cell until it is recaptured"
            )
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
            code_kinds = set(re.findall(r"^\s*(?:#\[.*?\]\s*)*([A-Z][A-Za-z0-9]+)\s*,", m.group(1), re.MULTILINE))
            ap_a_text = ap_a_path.read_text(encoding="utf-8")
            table_match = re.search(r"\| Kind \| Purpose \|.*?\|\s*\n\|[-| ]+\n(.*?)\n\n", ap_a_text, re.DOTALL)
            if table_match:
                rows = [r.strip() for r in table_match.group(1).strip().splitlines() if r.strip().startswith("|")]
                doc_kinds: list[str] = []
                for r in rows:
                    cells = [c.strip() for c in r.split("|")[1:-1]]
                    if cells:
                        k = re.sub(r"[`†‡\s]", "", cells[0])
                        if k:
                            doc_kinds.append(k)
                        row_text = " | ".join(cells)
                        if k == "Calendar" and "pending" in cells[4].lower():
                            issues.append("appendices/ap-a-widget-quick-reference.md: Calendar has stale pending status")
                        elif k == "ListView" and ("tracked as B-562" in row_text or "tracked as `B-562`" in row_text):
                            issues.append("appendices/ap-a-widget-quick-reference.md: ListView has stale tracking reference (B-562-B-564 are done)")
                        elif k in ("ColorDialog", "FontDialog") and ("tracked as B-095" in row_text or "tracked as B-097" in row_text):
                            issues.append(f"appendices/ap-a-widget-quick-reference.md: {k} has stale GTK/Win32 tracking reference (Win32 is done)")
                        elif k == "RadioButton" and "set_group_name" in cells[2] and "creation-time" not in cells[2]:
                            issues.append("appendices/ap-a-widget-quick-reference.md: RadioButton lists nonexistent Ui::set_group_name setter")
                missing_kinds = sorted(code_kinds - set(doc_kinds))
                for kind in missing_kinds:
                    issues.append(f"appendices/ap-a-widget-quick-reference.md: missing WidgetKind::{kind}")
                extra_kinds = sorted(set(doc_kinds) - code_kinds)
                for kind in extra_kinds:
                    issues.append(f"appendices/ap-a-widget-quick-reference.md: unknown WidgetKind::{kind}")
            else:
                issues.append("appendices/ap-a-widget-quick-reference.md: main widget table not found")

    # 2. UiEvent in Appendix B
    events_rs = core_src / "events.rs"
    ap_b_path = book_root / "appendices" / "ap-b-event-catalog.md"
    if events_rs.exists() and ap_b_path.exists():
        e_text = events_rs.read_text(encoding="utf-8")
        m = re.search(r"pub enum UiEvent\s*\{(.*?)\n\}", e_text, re.DOTALL)
        if m:
            code_events = set(re.findall(r"^\s*([A-Z][A-Za-z0-9]+)\s*[{,(]?", m.group(1), re.MULTILINE))
            ap_b_text = ap_b_path.read_text(encoding="utf-8")
            table_match = re.search(r"## 11\. Complete Summary Reference Table\s*\n\s*\| Variant \|.*?\n\|[-| ]+\n(.*?)\n---", ap_b_text, re.DOTALL)
            if table_match:
                rows = [r.strip() for r in table_match.group(1).strip().splitlines() if r.strip().startswith("|")]
                doc_events: list[str] = []
                for r in rows:
                    cells = [c.strip() for c in r.split("|")[1:-1]]
                    if cells:
                        ev = re.sub(r"[`\s]", "", cells[0])
                        if ev:
                            doc_events.append(ev)
                missing_events = sorted(code_events - set(doc_events))
                for ev in missing_events:
                    issues.append(f"appendices/ap-b-event-catalog.md: missing UiEvent::{ev}")
                extra_events = sorted(set(doc_events) - code_events)
                for ev in extra_events:
                    issues.append(f"appendices/ap-b-event-catalog.md: unknown UiEvent::{ev}")
                for ev in sorted(code_events):
                    pattern = rf"(?:###\s+`{ev}`|###\s+`[^`]+`\s*&\s*`{ev}`|\|\s*`{ev}`\s*\|)"
                    if not re.search(pattern, ap_b_text):
                        issues.append(f"appendices/ap-b-event-catalog.md: missing catalog body entry for UiEvent::{ev}")
            else:
                issues.append("appendices/ap-b-event-catalog.md: Complete Summary Reference Table not found")

    # 3. GuiError in Chapter 39
    error_rs = core_src / "error.rs"
    ch_39_path = book_root / "part-3-backends" / "ch-39-error-handling.md"
    if error_rs.exists() and ch_39_path.exists():
        err_text = error_rs.read_text(encoding="utf-8")
        m = re.search(r"pub enum GuiError\s*\{(.*?)\n\}", err_text, re.DOTALL)
        if m:
            code_errors = set(re.findall(r"^\s*([A-Z][A-Za-z0-9]+)\s*[{,(]?", m.group(1), re.MULTILINE))
            ch_39_text = ch_39_path.read_text(encoding="utf-8")
            table_match = re.search(r"\| Variant \| Payload \| When Returned \| Recommended Handling \|\s*\n\|[-| ]+\n(.*?)\n\n", ch_39_text, re.DOTALL)
            if table_match:
                rows = [r.strip() for r in table_match.group(1).strip().splitlines() if r.strip().startswith("|")]
                doc_errors: list[str] = []
                for r in rows:
                    cells = [c.strip() for c in r.split("|")[1:-1]]
                    if cells:
                        err = re.sub(r"[`*\s]", "", cells[0])
                        if err:
                            doc_errors.append(err)
                missing_errors = sorted(code_errors - set(doc_errors))
                for err in missing_errors:
                    issues.append(f"part-3-backends/ch-39-error-handling.md: missing GuiError::{err}")
                extra_errors = sorted(set(doc_errors) - code_errors)
                for err in extra_errors:
                    issues.append(f"part-3-backends/ch-39-error-handling.md: unknown GuiError::{err}")
                if re.search(r"\bcontains six variants\b", ch_39_text, re.IGNORECASE) or re.search(r"\ball six `?GuiError`? variants\b", ch_39_text, re.IGNORECASE):
                    issues.append(f"part-3-backends/ch-39-error-handling.md: stale variant count (claims six variants, enum has {len(code_errors)})")
            else:
                issues.append("part-3-backends/ch-39-error-handling.md: GuiError taxonomy table not found")

    return issues


def check_figure_sequences(root: Path) -> list[str]:
    """Verify that chapter figure captions start at 1 and increase monotonically without gaps or duplicates."""
    issues: list[str] = []
    files = sorted(root.rglob("*.md"))
    for f in files:
        rel = _rel(root, f)
        if rel.startswith("meta/") or not f.name.startswith("ch-"):
            continue
        text = f.read_text(encoding="utf-8")
        matches = [(int(n), int(m)) for n, m in FIGURE_RE.findall(text)]
        if not matches:
            continue

        ch_match = re.match(r"ch-(\d+)", f.name)
        expected_ch = int(ch_match.group(1)) if ch_match else None

        for n, m in matches:
            if expected_ch is not None and n != expected_ch:
                issues.append(
                    f"{rel}: figure {n}.{m} chapter mismatch (expected chapter {expected_ch})"
                )

        fig_nums = [m for _, m in matches]
        expected_nums = list(range(1, len(fig_nums) + 1))
        if fig_nums != expected_nums:
            reasons: list[str] = []
            if len(fig_nums) != len(set(fig_nums)):
                seen: set[int] = set()
                dups: list[int] = []
                for x in fig_nums:
                    if x in seen and x not in dups:
                        dups.append(x)
                    seen.add(x)
                reasons.append(f"duplicate figure(s) {dups}")
            if any(fig_nums[i] > fig_nums[i + 1] for i in range(len(fig_nums) - 1)):
                reasons.append("non-monotonic order")
            if fig_nums[0] != 1:
                reasons.append(f"starts at {fig_nums[0]} instead of 1")
            if not reasons:
                reasons.append("missing numbers in sequence")
            reason_str = ", ".join(reasons)
            issues.append(
                f"{rel}: invalid figure sequence {fig_nums} (expected {expected_nums}): {reason_str}"
            )

    return issues


def check_navigation_chain(root: Path) -> list[str]:
    """Verify that every chapter has a Next link matching the adjacent item in SUMMARY.md."""
    issues: list[str] = []
    summary_path = root / "SUMMARY.md"
    if not summary_path.exists():
        return issues
    text = summary_path.read_text(encoding="utf-8")
    ordered_links = [m.group(1).lstrip("./") for m in LINK_RE.finditer(text)]

    for i, rel in enumerate(ordered_links):
        p = root / rel
        if not p.name.startswith("ch-"):
            continue
        if not p.exists():
            continue

        content = p.read_text(encoding="utf-8")

        # Check Next link
        if i + 1 < len(ordered_links):
            expected_next_rel = ordered_links[i + 1]
            expected_next_target = (root / expected_next_rel).resolve()
            next_matches = NEXT_RE.findall(content)
            if not next_matches:
                issues.append(f"{rel}: missing **Next:** link (expected -> {expected_next_rel})")
            elif len(next_matches) > 1:
                issues.append(f"{rel}: multiple **Next:** links found ({len(next_matches)})")
            else:
                label, link_target = next_matches[0]
                target_path = (p.parent / link_target).resolve()
                if target_path != expected_next_target:
                    issues.append(
                        f"{rel}: **Next:** points to {link_target}, expected {expected_next_rel}"
                    )

        # Check Previous link (optional, but if present must be correct)
        prev_matches = PREV_RE.findall(content)
        if prev_matches:
            if i == 0:
                issues.append(f"{rel}: unexpected **Previous:** link on first item")
            elif len(prev_matches) > 1:
                issues.append(f"{rel}: multiple **Previous:** links found ({len(prev_matches)})")
            else:
                expected_prev_rel = ordered_links[i - 1]
                expected_prev_target = (root / expected_prev_rel).resolve()
                label, prev_target = prev_matches[0]
                prev_path = (p.parent / prev_target).resolve()
                if prev_path != expected_prev_target:
                    issues.append(
                        f"{rel}: **Previous:** points to {prev_target}, expected {expected_prev_rel}"
                    )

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

        # Healthy fixture
        (fake_book / "appendices" / "ap-a-widget-quick-reference.md").write_text(
            "# Appendix A\n\n| Kind | Purpose | Key setters | Key events | Native anchors |\n|---|---|---|---|---|\n| `Alpha` | test | s | e | a |\n| `Beta` | test | s | e | a |\n\n",
            encoding="utf-8",
        )
        (fake_book / "appendices" / "ap-b-event-catalog.md").write_text(
            "# Appendix B\n\n### `First`\n\n### `Second`\n\n## 11. Complete Summary Reference Table\n\n| Variant | Payload | Sources | Origin |\n|---|---|---|---|\n| `First` | p | s | o |\n| `Second` | p | s | o |\n\n---\n",
            encoding="utf-8",
        )
        (fake_book / "part-3-backends" / "ch-39-error-handling.md").write_text(
            "# Chapter 39\n\n| Variant | Payload | When Returned | Recommended Handling |\n|---|---|---|---|\n| **`BadInput`** | p | w | r |\n| **`Failed`** | p | w | r |\n\n",
            encoding="utf-8",
        )

        parity_ok = check_code_parity(repo_fixture, fake_book)
        if parity_ok:
            print(f"SELF-TEST FAIL: healthy parity fixture reported {parity_ok}")
            return 1

        # Drift fixture: remove Beta, Second, Failed, and add stale count / status
        (fake_book / "appendices" / "ap-a-widget-quick-reference.md").write_text(
            "# Appendix A\n\n| Kind | Purpose | Key setters | Key events | Native anchors |\n|---|---|---|---|---|\n| `Alpha` | test | s | e | a |\n| `Calendar` | test | s | e | Win32 mapping pending |\n\n",
            encoding="utf-8",
        )
        (fake_book / "appendices" / "ap-b-event-catalog.md").write_text(
            "# Appendix B\n\n### `First`\n\n## 11. Complete Summary Reference Table\n\n| Variant | Payload | Sources | Origin |\n|---|---|---|---|\n| `First` | p | s | o |\n\n---\n",
            encoding="utf-8",
        )
        (fake_book / "part-3-backends" / "ch-39-error-handling.md").write_text(
            "# Chapter 39\n\nThe enum contains six variants.\n\n| Variant | Payload | When Returned | Recommended Handling |\n|---|---|---|---|\n| **`BadInput`** | p | w | r |\n\n",
            encoding="utf-8",
        )

        parity_drift = check_code_parity(repo_fixture, fake_book)
        drift_joined = "\n".join(parity_drift)
        expected_drift = [
            "missing WidgetKind::Beta",
            "Calendar has stale pending status",
            "missing UiEvent::Second",
            "missing GuiError::Failed",
            "stale variant count (claims six variants",
        ]
        missing_drift = [e for e in expected_drift if e not in drift_joined]
        if missing_drift:
            print(f"SELF-TEST FAIL: expected drift {missing_drift} in {parity_drift}")
            return 1

        # Figure sequence fixture tests
        # 1. Healthy sequence
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n*Figure 1.2: second*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        fig_healthy = check_figure_sequences(root)
        if fig_healthy:
            print(f"SELF-TEST FAIL: healthy figure fixture reported {fig_healthy}")
            return 1

        # 2. Non-monotonic figures
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.2: second*\n\n*Figure 1.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        fig_non_monotonic = check_figure_sequences(root)
        if not any("non-monotonic" in err for err in fig_non_monotonic):
            print(f"SELF-TEST FAIL: expected non-monotonic in {fig_non_monotonic}")
            return 1

        # 3. Duplicate figures
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n*Figure 1.1: duplicate*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        fig_duplicate = check_figure_sequences(root)
        if not any("duplicate" in err for err in fig_duplicate):
            print(f"SELF-TEST FAIL: expected duplicate in {fig_duplicate}")
            return 1

        # Navigation chain fixture tests
        (root / "SUMMARY.md").write_text(
            "# Summary\n\n- [One](part-1-foundations/ch-01-one.md)\n"
            "- [Two](part-1-foundations/ch-02-two.md)\n",
            encoding="utf-8",
        )
        # 1. Healthy navigation
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n\n**Next:** [Two](ch-02-two.md) →\n",
            encoding="utf-8",
        )
        (root / "part-1-foundations" / "ch-02-two.md").write_text(
            "# Two\n\n*Figure 2.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        nav_healthy = check_navigation_chain(root)
        if nav_healthy:
            print(f"SELF-TEST FAIL: healthy navigation fixture reported {nav_healthy}")
            return 1

        # 2. Missing Next link
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n",
            encoding="utf-8",
        )
        nav_missing = check_navigation_chain(root)
        if not any("missing **Next:** link" in err for err in nav_missing):
            print(f"SELF-TEST FAIL: expected missing Next link in {nav_missing}")
            return 1

        # 3. Wrong Next link target
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n\n**Next:** [Wrong](ch-01-one.md) →\n",
            encoding="utf-8",
        )
        nav_wrong = check_navigation_chain(root)
        if not any("points to ch-01-one.md, expected part-1-foundations/ch-02-two.md" in err for err in nav_wrong):
            print(f"SELF-TEST FAIL: expected wrong target in {nav_wrong}")
            return 1

        # 4. Multiple Next links
        (root / "part-1-foundations" / "ch-01-one.md").write_text(
            "# One\n\n*Figure 1.1: first*\n\n## Summary\n\n- ok\n\n## Try it\n\n1. x\n\n*Sources:* y\n\n**Next:** [Two](ch-02-two.md) →\n\n**Next:** [Duplicate](ch-02-two.md) →\n",
            encoding="utf-8",
        )
        nav_multi = check_navigation_chain(root)
        if not any("multiple **Next:** links found" in err for err in nav_multi):
            print(f"SELF-TEST FAIL: expected multiple Next links in {nav_multi}")
            return 1

        # 5. Held comparison lanes
        holds = {("gui_widget_theme", "windows"): {"reason": "label unreadable", "backlog": "B-1"}}
        shown = root / "part-1-foundations" / "ch-03-held.md"
        shown.write_text(
            "| A | B |\n|---|---|\n| [![w](../../docs/screenshots/windows/widgets/gui_widget_theme.png)]"
            "(../../docs/screenshots/windows/widgets/gui_widget_theme.png) | "
            "[![l](../../docs/screenshots/linux/widgets/gui_widget_theme.png)]"
            "(../../docs/screenshots/linux/widgets/gui_widget_theme.png) |\n",
            encoding="utf-8",
        )
        held = check_comparison_holds(root, holds)
        if len(held) != 1 or "windows/gui_widget_theme" not in held[0]:
            print(f"SELF-TEST FAIL: expected one held-capture issue, got {held}")
            return 1
        shown.write_text(
            "| A | B |\n|---|---|\n| *Withheld: label unreadable (B-1).* | "
            "[![l](../../docs/screenshots/linux/widgets/gui_widget_theme.png)]"
            "(../../docs/screenshots/linux/widgets/gui_widget_theme.png) |\n"
            "Full-size link: [png](../../docs/screenshots/windows/widgets/gui_widget_theme.png)\n",
            encoding="utf-8",
        )
        if check_comparison_holds(root, holds):
            print("SELF-TEST FAIL: withheld cell or plain link flagged as a held capture")
            return 1
        shown.unlink()

        print("SELF-TEST PASS (18 fixture expectations met)")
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
