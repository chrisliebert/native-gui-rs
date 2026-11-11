#!/usr/bin/env python3
"""Self-tests for the HTML layout transforms in ``scripts/build_book_pdf.py``.

Runs from any directory without Chrome or Markdown::

    python scripts/build_book_pdf_test.py
"""

from __future__ import annotations

import importlib.util
import re
import sys
import types
import unittest
from pathlib import Path

sys.dont_write_bytecode = True

# The transforms under test are pure string functions; stub the Markdown and
# Pygments imports when they are not installed so the suite runs anywhere.
for _name in ("markdown", "pygments", "pygments.formatters"):
    try:
        importlib.import_module(_name)
    except ImportError:
        _stub = types.ModuleType(_name)
        _stub.HtmlFormatter = object  # type: ignore[attr-defined]
        sys.modules[_name] = _stub

SCRIPT = Path(__file__).resolve().parent / "build_book_pdf.py"
SPEC = importlib.util.spec_from_file_location("build_book_pdf", SCRIPT)
build = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(build)


def table(cells: str, columns: int = 2) -> str:
    head = "".join(f"<th>h{i}</th>" for i in range(columns))
    return f"<table>\n<thead>\n<tr>{head}</tr>\n</thead>\n<tbody>\n<tr>{cells}</tr>\n</tbody>\n</table>"


class SoftenTableCodeTest(unittest.TestCase):
    def test_breaks_after_separators_and_camel_humps(self) -> None:
        html = build.soften_table_code(
            table('<td><code>UnsupportedCapability(&quot;vulkan_surface&quot;)</code></td><td>x</td>')
        )
        self.assertIn("Unsupported<wbr>Capability(<wbr>&quot;vulkan_<wbr>surface&quot;)", html)

    def test_acronyms_and_entities_stay_whole(self) -> None:
        html = build.soften_table_code(table("<td><code>NSProgressIndicator</code></td><td><code>HWND &amp; GTK</code></td>"))
        self.assertIn("NSProgress<wbr>Indicator", html)
        self.assertIn("<code>HWND &amp; GTK</code>", html)

    def test_prose_cells_are_untouched(self) -> None:
        html = build.soften_table_code(table("<td>Checkbox RadioButton</td><td>x</td>"))
        self.assertIn("<td>Checkbox RadioButton</td>", html)

    def test_wide_tables_get_compact_class(self) -> None:
        self.assertIn('<table class="wide-table"', build.soften_table_code(table("<td>a</td>" * 5, 5)))
        self.assertNotIn("wide-table", build.soften_table_code(table("<td>a</td>" * 4, 4)))


class LongCodeBlockTest(unittest.TestCase):
    def block(self, lines: int) -> str:
        body = "\n".join(f"<span>line {i}</span>" for i in range(lines))
        return f'<div class="codehilite"><pre><span></span><code>{body}\n</code></pre></div>'

    def test_short_blocks_stay_unbreakable(self) -> None:
        html = self.block(build.KEEP_CODE_BLOCK_MAX_LINES)
        self.assertEqual(build.mark_long_code_blocks(html), html)

    def test_long_blocks_may_break(self) -> None:
        html = build.mark_long_code_blocks(self.block(build.KEEP_CODE_BLOCK_MAX_LINES + 1))
        self.assertTrue(html.startswith('<div class="codehilite breakable">'))

    def test_plain_pre_blocks(self) -> None:
        body = "\n".join(str(i) for i in range(40))
        html = build.mark_long_code_blocks(f"<pre><code>{body}</code></pre>")
        self.assertTrue(html.startswith('<pre class="breakable"><code>'))


class FigureBlockTest(unittest.TestCase):
    IMG_TABLE = '<table><tbody><tr><td><img src="a.png"><br><sub>Win32</sub></td></tr></tbody></table>'

    def test_atlas_entry_is_grouped_with_title_trigger_and_caption(self) -> None:
        html = (
            "<p>Long introductory prose.</p>\n"
            "<p><strong>Calculator</strong> (<code>gui_calculator</code>)</p>\n"
            "<p>Trigger: File › Open.</p>\n"
            f"{self.IMG_TABLE}\n"
            "<p><em>Figure G.1: Calculator.</em></p>\n<p>After.</p>"
        )
        out = build.group_figure_tables(html)
        self.assertIn('<p>Long introductory prose.</p>\n<div class="figure-block"><p><strong>Calculator', out)
        self.assertIn("<p><em>Figure G.1: Calculator.</em></p></div>\n<p>After.</p>", out)
        self.assertEqual(out.count('class="figure-block"'), 1)

    def test_text_tables_and_long_lead_ins_are_not_grouped(self) -> None:
        text_table = table("<td>a</td><td>b</td>")
        self.assertEqual(build.group_figure_tables(text_table), text_table)
        long_title = "<p><strong>T</strong> " + "word " * 120 + "</p>\n" + self.IMG_TABLE
        out = build.group_figure_tables(long_title)
        self.assertTrue(out.startswith("<p><strong>T</strong>"))
        self.assertIn('<div class="figure-block"><table>', out)

    def test_text_table_before_image_table_is_not_swallowed(self) -> None:
        html = table("<td>a</td><td>b</td>") + "\n" + self.IMG_TABLE
        out = build.group_figure_tables(html)
        self.assertTrue(out.startswith("<table>\n<thead>"))
        self.assertIn('<div class="figure-block">' + self.IMG_TABLE + "</div>", out)


class CaptionParagraphTest(unittest.TestCase):
    def test_whole_paragraph_emphasis_is_a_caption(self) -> None:
        out = build.mark_caption_paragraphs("<p><em>Figure 1.1: A <code>x</code> window.</em></p>")
        self.assertEqual(out, '<p class="caption"><em>Figure 1.1: A <code>x</code> window.</em></p>')

    def test_inline_emphasis_is_not_a_caption(self) -> None:
        for html in (
            "<p>The book is called <em>The Native Contract</em> because it is.</p>",
            "<p><em>Sources:</em> a, b.</p>",
            "<p><em>a</em> and <em>b</em></p>",
        ):
            self.assertEqual(build.mark_caption_paragraphs(html), html)


class StylesheetTest(unittest.TestCase):
    def test_has_selectors_do_not_nest(self) -> None:
        # One invalid selector (a nested :has) silently drops the whole rule.
        source = SCRIPT.read_text(encoding="utf-8")
        for match in re.finditer(r":has\(([^{}]*?)\)\s*[,{]", source):
            self.assertNotIn(":has(", match.group(1), match.group(0))

    def test_table_cells_never_break_anywhere(self) -> None:
        source = SCRIPT.read_text(encoding="utf-8")
        cell_rules = re.findall(r"\n(th, td|th code, td code) \{\{(.*?)\}\}", source, re.S)
        self.assertEqual(len(cell_rules), 2)
        for _selector, body in cell_rules:
            self.assertNotIn("anywhere", body)
            self.assertNotIn("break-all", body)


if __name__ == "__main__":
    unittest.main()
