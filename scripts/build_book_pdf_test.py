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


class ComparisonFigureRowTest(unittest.TestCase):
    """The uniform frame rule for screenshot rows (Figures 3.1, 12.1, 15.2...)."""

    def test_row_shares_one_frame_and_one_scale(self):
        plan = build.plan_figure_row(
            [
                {"lane": "windows", "full": (400.0, 300.0), "content": (400.0, 300.0)},
                {"lane": "macos", "full": (420.0, 330.0), "content": (420.0, 330.0)},
                # GTK: 640x480 client area with content in the top-left corner.
                {"lane": "linux", "full": (640.0, 480.0), "content": (200.0, 120.0)},
            ]
        )
        frame_w, frame_h = plan["frame"]
        # GTK padding is trimmed, but never below the largest framed window.
        self.assertEqual(plan["sizes"][2], (420.0, 330.0))
        self.assertEqual((frame_w, frame_h), (420.0, 330.0))
        # Shared scale: width % is logical width / frame width for every lane.
        for (w, _), pct in zip(plan["sizes"], plan["width_pct"]):
            self.assertAlmostEqual(pct, 100.0 * w / frame_w)

    def test_small_capture_is_enlarged_at_most_the_contain_cap(self):
        plan = build.plan_figure_row(
            [
                {"lane": "windows", "full": (800.0, 600.0), "content": (800.0, 600.0)},
                {"lane": "web", "full": (120.0, 60.0), "content": (120.0, 60.0)},
            ]
        )
        cap = build.FIGURE_MAX_CONTAIN_SCALE
        self.assertAlmostEqual(plan["width_pct"][1], 100.0 * 120.0 * cap / 800.0)

    def test_lone_capture_frame_never_exceeds_natural_size(self):
        # 360 x 180 logical frame: natural size wins over the height cap.
        self.assertAlmostEqual(build.single_frame_max_width(360.0, 180.0), 360.0)
        # A tall frame is held to FIGURE_SINGLE_MAX_HEIGHT_PX.
        cap = build.FIGURE_SINGLE_MAX_HEIGHT_PX
        self.assertAlmostEqual(build.single_frame_max_width(800.0, 800.0), float(cap))

    def test_lone_small_capture_is_not_blown_up(self):
        # GTK separator: two labels in a trimmed window, the only lane shown.
        plan = build.plan_figure_row(
            [{"lane": "linux", "full": (640.0, 480.0), "content": (150.0, 100.0)}]
        )
        frame_w, _ = plan["frame"]
        self.assertGreaterEqual(frame_w, build.FIGURE_MIN_FRAME_LOGICAL_W)
        shown_scale = plan["width_pct"][0] / 100.0 * frame_w / plan["sizes"][0][0]
        self.assertLessEqual(shown_scale, build.FIGURE_MAX_CONTAIN_SCALE + 1e-9)

    def test_frame_aspect_is_clamped(self):
        plan = build.plan_figure_row(
            [{"lane": "windows", "full": (1000.0, 100.0), "content": (1000.0, 100.0)}]
        )
        frame_w, frame_h = plan["frame"]
        self.assertLessEqual(frame_w / frame_h, build.FIGURE_FRAME_ASPECT_RANGE[1] + 1e-9)

    def test_rows_get_equal_frames_and_withheld_cells_keep_the_frame(self):
        try:
            from PIL import Image  # noqa: F401
        except ImportError:
            self.skipTest("Pillow not installed")
        import tempfile

        from PIL import Image

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "docs" / "screenshots"
            paths = {}
            for lane, size in (("windows", (300, 200)), ("linux", (500, 400))):
                path = root / lane / "widgets" / "gui_x.png"
                path.parent.mkdir(parents=True)
                Image.new("RGB", size, (240, 240, 240)).save(path)
                paths[lane] = path
            sources = {f"u-{lane}": path for lane, path in paths.items()}
            row = (
                '<td><a href="x"><img alt="w" src="u-windows" /></a><br /><sub>Win32</sub></td>'
                '<td><em>Withheld: labels overlap (B-1).</em><br /><sub>Cocoa</sub></td>'
                '<td><a href="x"><img alt="l" src="u-linux" /></a><br /><sub>GTK4</sub></td>'
            )
            old_cache = build.FIGURE_CACHE_DIR
            build.FIGURE_CACHE_DIR = Path(tmp) / "cache"
            try:
                html = build.normalize_comparison_figures(table(row, 3), sources)
            finally:
                build.FIGURE_CACHE_DIR = old_cache
        styles = re.findall(r'class="figure-frame[^"]*" style="([^"]+)"', html)
        self.assertEqual(len(styles), 3, html)
        self.assertEqual(len(set(styles)), 1, styles)
        self.assertIn("figure-withheld", html)
        self.assertEqual(html.count('class="figure-cell"'), 3)
        self.assertNotIn("<a ", html)
        self.assertEqual(len(re.findall(r'data-lane="(windows|linux)"', html)), 2)


class PdfFrameGuardTest(unittest.TestCase):
    """check_book_pdf_layout.py check 4: equal frames per row, images inside."""

    def setUp(self):
        try:
            import pymupdf  # noqa: F401
        except ImportError:
            self.skipTest("PyMuPDF not installed")
        spec = importlib.util.spec_from_file_location(
            "check_book_pdf_layout", Path(__file__).resolve().parent / "check_book_pdf_layout.py"
        )
        self.layout = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.layout)

    def test_flags_unequal_frames_spills_and_margin_overflow(self):
        from pymupdf import Rect

        good = [Rect(50, 100, 220, 220), Rect(225, 100, 395, 220), Rect(400, 100, 570, 220)]
        image = [(60, 110, 210, 200)]
        self.assertEqual(self.layout.check_figure_rows(1, good, image, 570.0), [])
        uneven = good[:2] + [Rect(400, 104, 570, 200)]
        self.assertTrue(any("differ" in i for i in self.layout.check_figure_rows(1, uneven, [], 570.0)))
        spill = [(60, 90, 210, 230)]
        self.assertTrue(any("spills" in i for i in self.layout.check_figure_rows(1, good, spill, 570.0)))
        self.assertTrue(any("past the text" in i for i in self.layout.check_figure_rows(1, good, [], 540.0)))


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
