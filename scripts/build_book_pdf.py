#!/usr/bin/env python3
"""
build_book_pdf.py — Build a publication-grade PDF of "The Native Contract".

Compiles all sections from `book/SUMMARY.md` into a styled, unified publication
document with syntax highlighting, illustrations, tables, and callouts, then
renders it to PDF with headless Chrome/Chromium (`google-chrome`, `google-chrome-stable`,
`chromium`, `chromium-browser`, or `chrome`), Microsoft Edge, or a system
`wkhtmltopdf` binary. The PyPI package `wkhtmltopdf` is not that binary.

Usage:
    python scripts/build_book_pdf.py [--output PATH] [--keep-html] [--engine ENGINE] [--open]
"""

import argparse
import concurrent.futures
import hashlib
import html as html_lib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

try:
    import markdown
    from pygments.formatters import HtmlFormatter
except ImportError:
    print("Required packages missing. Please install with: pip install markdown pygments")
    sys.exit(1)


WORKSPACE_ROOT = Path(__file__).resolve().parent.parent
BOOK_DIR = WORKSPACE_ROOT / "book"
MEDIA_DIR = BOOK_DIR / "media"
MISSING_IMAGES: list = []
# file:// URL written into the compiled HTML -> original screenshot on disk
# (the URL may point at a slim-cache JPEG); `normalize_comparison_figures`
# derives its trimmed frames from the original.
IMAGE_SOURCES: dict = {}
SLIM_MODE = False
STRICT_MISSING_IMAGES = False
DIAGRAMS_DIR = MEDIA_DIR / "diagrams"
CUSTOM_CSS_PATH = BOOK_DIR / "theme" / "custom.css"
DEFAULT_OUTPUT_PDF = BOOK_DIR / "the-native-contract.pdf"


def _first_executable(candidates):
    """Return the first candidate that exists and is executable."""
    for candidate in candidates:
        if candidate and os.path.isfile(candidate) and os.access(candidate, os.X_OK):
            return candidate
    return None


def print_missing_engine_help():
    """Explain that a real browser or wkhtmltopdf binary is required."""
    print("Error: No PDF rendering engine found.")
    print("Need an executable named google-chrome, google-chrome-stable, chromium,")
    print("chromium-browser, chrome, microsoft-edge, msedge, or wkhtmltopdf.")
    print("`pip install wkhtmltopdf` does not install that executable.")
    print("It is an old Python wrapper that still shells out to the missing binary.")
    print()
    if sys.platform.startswith("linux"):
        print("On Linux, install one of:")
        print("  Chromium:    sudo snap install chromium")
        print("               or sudo apt install chromium-browser")
        print("               (only if your distro still packages it)")
        print("  Chrome:      Google Chrome (google-chrome-stable)")
        print("  wkhtmltopdf: sudo apt install wkhtmltopdf")
        print("               (only if your repos still ship it; many current")
        print("               Debian and Ubuntu releases do not)")
    elif sys.platform == "win32":
        print("On Windows, install Google Chrome or Microsoft Edge,")
        print("or add wkhtmltopdf.exe to PATH.")
    elif sys.platform == "darwin":
        print("On macOS, install Google Chrome or Microsoft Edge.")
        print("A system wkhtmltopdf binary also works if one is still installed.")
    else:
        print("Install Google Chrome, Chromium, Microsoft Edge, or the wkhtmltopdf binary.")


def find_pdf_engine(preferred_engine=None):
    """Detect Chrome/Chromium, Edge, or a system wkhtmltopdf binary."""
    engines = []

    chrome_names = (
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "chrome",
    )
    chrome_paths = [shutil.which(name) for name in chrome_names] + [
        "/usr/bin/google-chrome",
        "/usr/bin/google-chrome-stable",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/snap/bin/chromium",
        "/opt/google/chrome/chrome",
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ]
    edge_names = (
        "microsoft-edge",
        "microsoft-edge-stable",
        "msedge",
        "edge",
    )
    edge_paths = [shutil.which(name) for name in edge_names] + [
        "/usr/bin/microsoft-edge",
        "/usr/bin/microsoft-edge-stable",
        "/opt/microsoft/msedge/msedge",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ]
    wkhtml_paths = [
        shutil.which("wkhtmltopdf"),
        "/usr/bin/wkhtmltopdf",
        "/usr/local/bin/wkhtmltopdf",
        r"C:\dev\bin\wkhtmltopdf.exe",
        r"C:\Program Files\wkhtmltopdf\bin\wkhtmltopdf.exe",
    ]

    chrome = _first_executable(chrome_paths)
    if chrome:
        engines.append(("chrome", chrome))
    edge = _first_executable(edge_paths)
    if edge:
        engines.append(("edge", edge))
    wkhtml = _first_executable(wkhtml_paths)
    if wkhtml:
        engines.append(("wkhtmltopdf", wkhtml))

    if preferred_engine:
        # `--engine=chromium` uses the same --print-to-pdf path as Chrome.
        target_engine = "chrome" if preferred_engine == "chromium" else preferred_engine
        for name, path in engines:
            if name == target_engine:
                return name, path
        print(f"Warning: Preferred engine '{preferred_engine}' not found.")

    if engines:
        return engines[0]
    return None, None


def parse_summary(summary_path):
    """Parse book/SUMMARY.md to get the canonical sequence of files."""
    sections = []
    current_part = None

    if not summary_path.is_file():
        raise FileNotFoundError(f"SUMMARY.md not found at {summary_path}")

    with open(summary_path, "r", encoding="utf-8") as f:
        for line in f:
            line = line.strip()
            if not line:
                continue

            # Part header: # Part I — Foundations
            if line.startswith("# "):
                part_title = line.lstrip("# ").strip()
                if part_title.lower() != "summary":
                    current_part = part_title
                continue

            # Link: [Title](relative/path.md) or - [Title](relative/path.md)
            match = re.search(r'\[([^\]]+)\]\(([^)]+)\)', line)
            if match:
                title = match.group(1).strip()
                rel_path = match.group(2).strip()
                if rel_path.endswith(".md"):
                    sections.append({
                        "title": title,
                        "rel_path": rel_path,
                        "part": current_part,
                    })

    return sections


def _maybe_downscale_image(abs_img_path: Path) -> Path:
    """When SLIM_MODE, write a JPEG under book/.slim-cache/ and return that path."""
    if not SLIM_MODE:
        return abs_img_path
    if abs_img_path.suffix.lower() in {".svg", ".gif"}:
        return abs_img_path
    try:
        from PIL import Image  # type: ignore
    except ImportError:
        return abs_img_path
    cache_dir = BOOK_DIR / ".slim-cache"
    cache_dir.mkdir(parents=True, exist_ok=True)
    out = cache_dir / f"{abs_img_path.stem}-slim.jpg"
    try:
        if out.is_file() and out.stat().st_mtime >= abs_img_path.stat().st_mtime:
            return out
        with Image.open(abs_img_path) as im:
            if im.mode not in ("RGB", "L"):
                im = im.convert("RGB")
            max_edge = 1280
            w, h = im.size
            scale = min(1.0, max_edge / float(max(w, h)))
            if scale < 1.0:
                im = im.resize((max(1, int(w * scale)), max(1, int(h * scale))), Image.Resampling.LANCZOS)
            im.save(out, format="JPEG", quality=72, optimize=True)
        return out
    except Exception as exc:
        print(f"WARNING: slim downscale failed for {abs_img_path.name}: {exc}")
        return abs_img_path


def resolve_image_sources(md_text, md_file_path):
    """Rewrite relative markdown image links to absolute file:/// URLs.

    Missing images are omitted so the PDF has no broken-image boxes. Paths are
    recorded in MISSING_IMAGES for a summary warning (hard fail with --strict).
    """
    parent_dir = md_file_path.parent

    def replace_img(match):
        alt = match.group(1)
        src = match.group(2)
        if src.startswith("http://") or src.startswith("https://") or src.startswith("file:///"):
            return match.group(0)

        abs_img_path = (parent_dir / src).resolve()
        if abs_img_path.is_file():
            original = abs_img_path
            abs_img_path = _maybe_downscale_image(abs_img_path)
            url = abs_img_path.as_uri()
            IMAGE_SOURCES[url] = original
            return f"![{alt}]({url})"

        rel = src
        try:
            rel = str(abs_img_path.relative_to(WORKSPACE_ROOT))
        except Exception:
            pass
        MISSING_IMAGES.append(rel)
        return f"<!-- missing image: {src} ({alt}) -->"

    md_text = re.sub(r'!\[([^\n\]]*)\]\(([^)\s]+)\)', replace_img, md_text)

    def replace_html_img(match):
        src = match.group(1)
        if src.startswith("http://") or src.startswith("https://") or src.startswith("file:///"):
            return match.group(0)
        abs_img_path = (parent_dir / src).resolve()
        if abs_img_path.is_file():
            original = abs_img_path
            abs_img_path = _maybe_downscale_image(abs_img_path)
            url = abs_img_path.as_uri()
            IMAGE_SOURCES[url] = original
            return f'src="{url}"'
        MISSING_IMAGES.append(src)
        return 'src="" data-missing-image="1"'

    md_text = re.sub(r'src="([^"]+)"', replace_html_img, md_text)
    return md_text


def resolve_internal_links(md_text, md_file_path, sections):
    """Rewrite relative markdown links to book chapters into internal #section-{idx} anchors."""
    parent_dir = md_file_path.parent
    if isinstance(sections, dict):
        path_to_section = sections
    else:
        path_to_section = {
            Path(sec["rel_path"]).as_posix(): idx
            for idx, sec in enumerate(sections, 1)
        }

    def replace_link(match):
        text = match.group(1)
        target = match.group(2).strip()

        # Skip external URLs, mailto, in-page anchors
        if (
            target.startswith("http://")
            or target.startswith("https://")
            or target.startswith("mailto:")
            or target.startswith("#")
        ):
            return match.group(0)

        parts = target.split("#", 1)
        file_part = parts[0].strip()
        anchor_part = f"#{parts[1].strip()}" if len(parts) > 1 else ""

        if not file_part.endswith(".md"):
            return match.group(0)

        try:
            resolved_target = (parent_dir / file_part).resolve()
            rel_to_book = resolved_target.relative_to(BOOK_DIR).as_posix()
            if rel_to_book in path_to_section:
                sec_idx = path_to_section[rel_to_book]
                target_anchor = anchor_part if anchor_part else f"#section-{sec_idx}"
                return f"[{text}]({target_anchor})"
        except ValueError:
            pass

        return match.group(0)

    # Match markdown links [Text](target.md) not preceded by !
    return re.sub(r'(?<!\!)\[([^\]\n]+)\]\(([^)\s]+\.md(?:#[^)]*)?)\)', replace_link, md_text)


def transform_callouts(md_text):
    """Transform GitHub alerts (> [!NOTE], > [!TIP], etc.) into styled HTML div callouts."""
    alert_types = {
        "NOTE": ("note", "Note", "#0969da", "#ddf4ff"),
        "TIP": ("tip", "Tip", "#1a7f37", "#dafbe1"),
        "IMPORTANT": ("important", "Important", "#8250df", "#fbefff"),
        "WARNING": ("warning", "Warning", "#9a6700", "#fff8c5"),
        "CAUTION": ("caution", "Caution", "#cf222e", "#ffebe9"),
    }

    lines = md_text.splitlines()
    out = []
    i = 0
    n = len(lines)

    while i < n:
        line = lines[i]
        alert_match = re.match(r'^>\s*\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*)$', line)
        if alert_match:
            kind = alert_match.group(1)
            first_text = alert_match.group(2).strip()
            cls, label, border_col, bg_col = alert_types[kind]

            body_lines = []
            if first_text:
                body_lines.append(first_text)

            i += 1
            while i < n and (lines[i].startswith(">") or (lines[i].strip() and not lines[i].startswith("#"))):
                curr = lines[i]
                if curr.startswith(">"):
                    body_lines.append(curr.lstrip("> ").rstrip())
                else:
                    break
                i += 1

            body_content = "\n".join(body_lines).strip()
            # Wrap in custom styled callout block
            callout_html = (
                f'<div class="callout callout-{cls}">\n'
                f'  <div class="callout-header"><span class="callout-badge">{label}</span></div>\n'
                f'  <div class="callout-body">{body_content}</div>\n'
                f'</div>'
            )
            out.append(callout_html)
            continue
        else:
            out.append(line)
            i += 1

    return "\n".join(out)


def find_mermaid_cli():
    """Detect available Mermaid CLI executable (official mmdc or npx)."""
    mmdc_path = shutil.which("mmdc")
    if mmdc_path:
        # Check if this is the unofficial Python package mmdc (which lacks full DOM / Intl support)
        # or the official Node.js @mermaid-js/mermaid-cli executable.
        try:
            res = subprocess.run([mmdc_path, "--version"], capture_output=True, text=True, timeout=5)
            output = (res.stdout + res.stderr).lower()
            if "mermaidx" in output or "deprecationwarning" in output or "0.7." in output:
                mmdc_path = None
        except Exception:
            pass
        if mmdc_path:
            return [mmdc_path]

    npx_path = shutil.which("npx")
    if npx_path:
        return [npx_path, "-y", "@mermaid-js/mermaid-cli"]
    return None


def find_mermaid_js():
    """Locate a standalone mermaid.js bundle."""
    for p in WORKSPACE_ROOT.glob(".venv/**/mmdc/assets/mermaid.js"):
        if p.is_file():
            return p
    try:
        import mmdc
        p = Path(mmdc.__file__).parent / "assets" / "mermaid.js"
        if p.is_file():
            return p
    except Exception:
        pass
    local_p = BOOK_DIR / "theme" / "mermaid.min.js"
    if local_p.is_file():
        return local_p
    return None


def svg_is_well_formed(svg_path):
    """True when `svg_path` parses as XML.

    Chrome loads an `<img src=*.svg>` as strict XML: an HTML-serialised SVG
    (`<br>` inside foreignObject labels) renders as a broken-image icon with
    its alt text, which is how 19 diagrams printed as "Architectural Diagram"
    placeholders. Such cache entries are treated as stale and re-rendered.
    """
    import xml.dom.minidom  # noqa: PLC0415

    try:
        xml.dom.minidom.parse(str(svg_path))
    except Exception:  # noqa: BLE001
        return False
    return True


def _cached_svg_ok(svg_path):
    return svg_path.is_file() and svg_path.stat().st_size > 0 and svg_is_well_formed(svg_path)


def render_mermaid_batch_browser(codes, diagrams_dir, browser_exe, mermaid_js_path):
    """Render a batch of Mermaid diagram codes to SVG files using headless browser."""
    if not codes or not browser_exe or not mermaid_js_path:
        return 0

    diagrams_dir.mkdir(parents=True, exist_ok=True)
    diag_dict = {hashlib.sha256(c.encode("utf-8")).hexdigest()[:12]: c for c in codes}
    diag_json = json.dumps(diag_dict)

    temp_html = BOOK_DIR / f".temp_mermaid_{os.getpid()}.html"
    html_content = f"""<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<script src="{mermaid_js_path.resolve().as_uri()}"></script>
</head>
<body>
<div id="results"></div>
<script>
window.__diags = {diag_json};
window.addEventListener('load', async () => {{
    mermaid.initialize({{ startOnLoad: false, theme: 'default' }});
    const results = document.getElementById('results');
    for (const [id, code] of Object.entries(window.__diags)) {{
        const div = document.createElement('div');
        div.id = 'container_' + id;
        try {{
            const res = await mermaid.render('svg_' + id, code);
            // Keep mermaid's XML text: innerHTML would re-serialise the SVG
            // as HTML (<br> instead of <br/>), which <img> cannot load.
            div.textContent = res.svg;
        }} catch(e) {{
            div.innerHTML = '<error>' + e.message + '</error>';
        }}
        results.appendChild(div);
    }}
}});
</script>
</body>
</html>"""

    try:
        temp_html.write_text(html_content, encoding="utf-8")
        timeout_budget = max(10000, len(codes) * 1000)
        cmd = [
            browser_exe,
            "--headless=new",
            "--disable-gpu",
            f"--virtual-time-budget={timeout_budget}",
            "--dump-dom",
            temp_html.resolve().as_uri(),
        ]
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
        success_count = 0
        for h in diag_dict:
            marker = f'<div id="container_{h}">'
            start = res.stdout.find(marker)
            if start == -1:
                continue
            start += len(marker)
            end = res.stdout.find("</div>", start)
            svg_data = html_lib.unescape(res.stdout[start:end]).strip()
            if not svg_data.startswith("<svg"):
                continue
            svg_file = diagrams_dir / f"mermaid-{h}.svg"
            svg_file.write_text(svg_data, encoding="utf-8")
            if not svg_is_well_formed(svg_file):
                svg_file.unlink()
                continue
            success_count += 1

        return success_count
    except Exception as e:
        print(f"    [warn] Browser Mermaid batch rendering error: {e}")
        return 0
    finally:
        if temp_html.is_file():
            try:
                temp_html.unlink()
            except Exception:
                pass


_PUPPETEER_CONFIG = None


def _puppeteer_args():
    """`-p config` pointing mmdc at the system Chrome.

    mmdc's bundled puppeteer looks for its own Chrome download and fails
    when only the system browser is installed; every diagram then fell back
    to the stale (HTML-serialised, unloadable) cache entry.
    """
    global _PUPPETEER_CONFIG
    if os.environ.get("PUPPETEER_EXECUTABLE_PATH"):
        return []
    browser = next(
        (shutil.which(name) for name in ("google-chrome", "chromium", "chromium-browser") if shutil.which(name)),
        None,
    )
    if not browser:
        return []
    if _PUPPETEER_CONFIG is None:
        fd, path = tempfile.mkstemp(suffix=".json", prefix="puppeteer-")
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump({"executablePath": browser, "args": ["--no-sandbox"]}, handle)
        _PUPPETEER_CONFIG = path
    return ["-p", _PUPPETEER_CONFIG]


def render_mermaid_diagram(code, diagrams_dir, mmdc_cmd):
    """Render a Mermaid diagram snippet to an SVG file with content-hash caching."""
    diag_hash = hashlib.sha256(code.encode("utf-8")).hexdigest()[:12]
    svg_path = diagrams_dir / f"mermaid-{diag_hash}.svg"
    if _cached_svg_ok(svg_path):
        return svg_path

    if not mmdc_cmd:
        return None

    diagrams_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile("w", suffix=".mmd", delete=False, encoding="utf-8") as tf:
        tf.write(code)
        temp_mmd = Path(tf.name)

    try:
        cmd = list(mmdc_cmd) + _puppeteer_args() + [
            "-i", str(temp_mmd),
            "-o", str(svg_path),
            "-b", "transparent"
        ]
        res = subprocess.run(cmd, capture_output=True, text=True, timeout=30)
        if res.returncode == 0 and svg_path.is_file() and svg_path.stat().st_size > 0:
            return svg_path
        else:
            err_line = res.stderr.strip().splitlines()[-1] if res.stderr else "syntax error"
            print(f"    [warn] Failed to render diagram {diag_hash}: {err_line}")
            return None
    except Exception as e:
        print(f"    [warn] Error invoking mmdc for diagram {diag_hash}: {e}")
        return None
    finally:
        try:
            temp_mmd.unlink()
        except Exception:
            pass


def prerender_all_diagrams(sections, diagrams_dir, mmdc_cmd, browser_exe=None):
    """Scan and batch pre-render all Mermaid diagrams concurrently."""
    pattern = re.compile(r'```mermaid\n([\s\S]*?)\n```', re.MULTILINE)
    all_codes = set()
    for sec in sections:
        md_file = BOOK_DIR / sec["rel_path"]
        if not md_file.is_file():
            continue
        with open(md_file, "r", encoding="utf-8") as f:
            file_content = f.read()
        for m in pattern.findall(file_content):
            all_codes.add(m.strip())

    uncached = []
    for c in all_codes:
        diag_hash = hashlib.sha256(c.encode("utf-8")).hexdigest()[:12]
        svg_path = diagrams_dir / f"mermaid-{diag_hash}.svg"
        if not _cached_svg_ok(svg_path):
            uncached.append(c)

    if not uncached:
        print(f"All {len(all_codes)} Mermaid diagrams are up-to-date in cache.")
        return

    # 1. Prefer headless browser batch renderer if browser and mermaid.js are available
    mermaid_js_path = find_mermaid_js()
    if browser_exe and mermaid_js_path:
        print(f"Rendering {len(uncached)} Mermaid diagram(s) using headless browser + mermaid.js ({len(all_codes)} total)...")
        rendered = render_mermaid_batch_browser(uncached, diagrams_dir, browser_exe, mermaid_js_path)
        print(f"Headless browser rendered {rendered}/{len(uncached)} diagrams.")
        uncached = [
            c for c in uncached
            if not _cached_svg_ok(diagrams_dir / f"mermaid-{hashlib.sha256(c.encode('utf-8')).hexdigest()[:12]}.svg")
        ]
        if not uncached:
            print("Mermaid diagram rendering complete.")
            return

    # 2. Fall back to mmdc_cmd CLI if available
    if mmdc_cmd:
        print(f"Rendering {len(uncached)} remaining Mermaid diagram(s) to SVG (parallel)...")
        diagrams_dir.mkdir(parents=True, exist_ok=True)
        workers = min(4, os.cpu_count() or 2)
        with concurrent.futures.ThreadPoolExecutor(max_workers=workers) as pool:
            futures = [pool.submit(render_mermaid_diagram, c, diagrams_dir, mmdc_cmd) for c in uncached]
            concurrent.futures.wait(futures)
        print("Mermaid diagram rendering complete.")
    else:
        print("Mermaid CLI not available; remaining diagrams will be rendered as code.")


def transform_mermaid_blocks(md_text, diagrams_dir, mmdc_cmd):
    """Render Mermaid blocks to SVGs and embed them as publication diagram panels."""
    pattern = re.compile(r'```mermaid\n([\s\S]*?)\n```', re.MULTILINE)

    def replace_mermaid(match):
        code = match.group(1).strip()
        svg_path = render_mermaid_diagram(code, diagrams_dir, mmdc_cmd)
        if svg_path and svg_path.is_file():
            svg_uri = svg_path.resolve().as_uri()
            return (
                f'<div class="mermaid-diagram-card">\n'
                f'  <div class="diagram-tag">Architectural Diagram</div>\n'
                f'  <img class="mermaid-svg" src="{svg_uri}" alt="Architectural Diagram">\n'
                f'</div>'
            )
        else:
            safe_code = code.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
            return (
                f'<div class="mermaid-diagram-card">\n'
                f'  <div class="diagram-tag">Architectural Diagram</div>\n'
                f'  <pre class="mermaid-code"><code>{safe_code}</code></pre>\n'
                f'</div>'
            )

    return pattern.sub(replace_mermaid, md_text)


# Tables with 5+ columns use compact typography so wide matrices fit the page (B-1417).
WIDE_TABLE_MIN_COLUMNS = 5
_TABLE_RE = re.compile(r"<table\b.*?</table>", re.S)
_CODE_RE = re.compile(r"(<code\b[^>]*>)(.*?)(</code>)", re.S)
_CODE_BREAK_RE = re.compile(r"(::|[/_.,=|\\(])(?=[^\s<])")
# camelCase / PascalCase humps in table code ("Unsupported|Capability",
# "NSProgress|Indicator"): long identifiers otherwise set a table column's
# min-content width, and one auto-layout table wider than the page makes
# Chrome shrink the WHOLE document (B-1392 regressed this way in r9).
_CODE_HUMP_RE = re.compile(r"(?<=[a-z0-9])(?=[A-Z][a-z])")


def soften_table_code(html):
    """Adds <wbr> break points to inline code inside tables and flags wide tables.

    All table cells use `overflow-wrap: break-word; word-break: normal` to
    prevent mid-word splits ("AUDI/ENC/E", "Evalu/ators", B-1417). Long paths
    and identifiers in cell code get explicit break points after path and
    identifier separators (<wbr>) so code tokens still wrap without page
    overflow. Tables with 5+ columns get the `wide-table` class for compact
    typography.
    Code text is HTML-escaped, so the separators never sit inside an entity
    or a tag.
    """

    def soften_code(match):
        open_tag, text, close_tag = match.groups()
        if "<" in text:
            return match.group(0)
        text = _CODE_BREAK_RE.sub(r"\1<wbr>", text)
        return open_tag + _CODE_HUMP_RE.sub("<wbr>", text) + close_tag

    def soften_table(match):
        table = match.group(0)
        header = re.search(r"<tr\b.*?</tr>", table, re.S)
        columns = len(re.findall(r"<t[hd]\b", header.group(0))) if header else 0
        if columns >= WIDE_TABLE_MIN_COLUMNS:
            table = re.sub(r"^<table\b", '<table class="wide-table"', table, count=1)
        return _CODE_RE.sub(soften_code, table)

    return _TABLE_RE.sub(soften_table, html)


# Code blocks up to this many lines stay whole on one page; longer ones may
# break across pages (with orphans/widows) instead of being pushed whole to
# the next page and leaving most of the previous page empty.
KEEP_CODE_BLOCK_MAX_LINES = 18
_CODEHILITE_RE = re.compile(r'<div class="codehilite">(.*?)</div>', re.S)
_PLAIN_PRE_RE = re.compile(r"<pre><code\b(.*?)</code></pre>", re.S)


def mark_long_code_blocks(html):
    """Flags code blocks longer than `KEEP_CODE_BLOCK_MAX_LINES` as `breakable`.

    `pre` keeps `break-inside: avoid`, which is right for short listings but
    pushes a 40-line listing to the next page whole. Long blocks get the
    `breakable` class, whose CSS allows a page break inside them.
    """

    def lines_of(text):
        return re.sub(r"<[^>]+>", "", text).strip("\n").count("\n") + 1

    def codehilite(match):
        if lines_of(match.group(1)) <= KEEP_CODE_BLOCK_MAX_LINES:
            return match.group(0)
        return '<div class="codehilite breakable">' + match.group(1) + "</div>"

    def plain(match):
        if lines_of(match.group(1)) <= KEEP_CODE_BLOCK_MAX_LINES:
            return match.group(0)
        return '<pre class="breakable"><code' + match.group(1) + "</code></pre>"

    return _PLAIN_PRE_RE.sub(plain, _CODEHILITE_RE.sub(codehilite, html))



# ---------------------------------------------------------------------------
# Screenshot figures: one frame rule for every comparison row
# ---------------------------------------------------------------------------
#
# Captures arrive at different pixel densities (Windows 120 dpi = 1.25x,
# macOS Retina 144 dpi = 2x of its 72 dpi base, GTK/Web/TUI 1x), and the
# chrome-less GTK/Web lanes capture the whole client area, which is often
# mostly flat background (Figure 3.1's GTK window is 640 x 480 with two lines
# of text). Sizing each <img> by the cell width alone therefore printed the
# same window at three different scales and three different heights, with
# captions at three baselines. The rule now applied to every screenshot row:
#
# 1. Density: each capture is measured in logical pixels (pixels / density).
# 2. Trim (same rule for every lane): fully transparent margins are removed
#    and the image is flattened onto white; a capture WITHOUT window chrome
#    (GTK, Web, TUI) additionally loses uniform background padding at its
#    right and bottom edges, but never below the largest framed window in the
#    same row and never into content. Nothing is drawn, recoloured, or
#    rearranged; the derivative is a crop of the original file.
# 3. Frame: every image cell in a row gets the same frame box (same width,
#    same aspect ratio, neutral 1 px border, no shadow), sized to hold the
#    row's largest capture; the aspect ratio is clamped to 0.75..2.0.
# 4. Scale: all captures in a row share one scale (logical px -> frame), so
#    the same control prints at the same size on every lane; each image is
#    centred in its frame. A capture that would fill less than half of the
#    frame in both directions at the shared scale is enlarged (contain), by
#    at most FIGURE_MAX_CONTAIN_SCALE, and a frame is never narrower than
#    FIGURE_MIN_FRAME_LOGICAL_W, so a lone small capture keeps a sane scale.
#    Lanes without an image (Withheld, Pending capture, Unsupported) get the
#    same frame with their note inside.
# 5. Captions sit under equal frames, so they share a baseline.
#
# Sizes are emitted as percentages of the frame, so the chat-sized copy
# (which swaps in small JPEGs) keeps the identical layout.

FIGURE_CACHE_DIR = BOOK_DIR / ".figure-cache"
FIGURE_FRAME_ASPECT_RANGE = (0.75, 2.0)
FIGURE_TRIM_MARGIN_LOGICAL = 12
FIGURE_MIN_FILL = 0.5
# A row's frame is never narrower than this many logical px, and the
# "contain" enlargement of a small capture is capped, so a lone capture
# with little content (a trimmed GTK window with two labels) is not blown
# up to several times the scale of every other figure.
FIGURE_MIN_FRAME_LOGICAL_W = 360.0
FIGURE_MAX_CONTAIN_SCALE = 1.5
FIGURE_SINGLE_MAX_HEIGHT_PX = 260
_CHROME_LANES = {"windows", "macos"}
_ROW_RE = re.compile(r"<tr>(?:(?!</tr>).)*?<img\b(?:(?!</tr>).)*?</tr>", re.S)
_TD_RE = re.compile(r"<td\b([^>]*)>(.*?)</td>", re.S)
_IMG_TAG_RE = re.compile(r"<img\b[^>]*>", re.S)
_SRC_RE = re.compile(r'\bsrc="([^"]+)"')
# A lane cell with no image (Withheld, Pending capture, Unsupported...) is
# emphasis text; it gets the row's frame so the row keeps one box size.
_WITHHELD_RE = re.compile(r"^\s*(<em>(?:(?!</em>).)*</em>)\s*(?:<br\s*/?>)?", re.S)


def screenshot_lane(path) -> str:
    """`docs/screenshots/<lane>/...` -> lane name ("windows", "macos", ...)."""
    parts = Path(path).as_posix().split("/")
    for index, part in enumerate(parts[:-1]):
        if part == "screenshots" and index + 1 < len(parts):
            return parts[index + 1]
    return ""


def screenshot_density(path, info_dpi) -> float:
    """Device pixels per logical pixel, from the PNG pHYs density.

    macOS writes 144 dpi for Retina (2x of its 72 dpi base); Windows writes
    96 dpi x scale factor (120 dpi = 1.25x). No density means 1x.
    """
    base = 72.0 if screenshot_lane(path) == "macos" else 96.0
    if not info_dpi or not info_dpi[0]:
        return 1.0
    density = float(info_dpi[0]) / base
    return density if density >= 1.05 else 1.0


def _flat_padding_box(rgb, margin_px):
    """Content box once uniform padding at the right/bottom edges is removed."""
    from PIL import Image, ImageChops  # type: ignore

    width, height = rgb.size
    background = rgb.getpixel((width - 1, height - 1))
    # Only padding that is uniform along both edges counts as background.
    right = [rgb.getpixel((width - 1, y)) for y in range(0, height, max(1, height // 32))]
    bottom = [rgb.getpixel((x, height - 1)) for x in range(0, width, max(1, width // 32))]
    if any(max(abs(a - b) for a, b in zip(px, background)) > 6 for px in right + bottom):
        return (width, height)
    diff = ImageChops.difference(rgb, Image.new("RGB", rgb.size, background)).convert("L")
    box = diff.point(lambda value: 255 if value > 6 else 0).getbbox()
    if not box:
        return (width, height)
    return (min(width, box[2] + margin_px), min(height, box[3] + margin_px))


def measure_screenshot(path):
    """Logical geometry of one capture: full size, alpha box, padding-trim box."""
    from PIL import Image  # type: ignore

    with Image.open(path) as im:
        density = screenshot_density(path, im.info.get("dpi"))
        rgba = im.convert("RGBA")
    alpha_box = rgba.getchannel("A").point(lambda value: 255 if value > 8 else 0).getbbox()
    alpha_box = alpha_box or (0, 0, rgba.width, rgba.height)
    cropped = rgba.crop(alpha_box)
    flat = Image.new("RGB", cropped.size, (255, 255, 255))
    flat.paste(cropped, mask=cropped.getchannel("A"))
    lane = screenshot_lane(path)
    if lane in _CHROME_LANES:
        content = flat.size
    else:
        content = _flat_padding_box(flat, int(round(FIGURE_TRIM_MARGIN_LOGICAL * density)))
    return {
        "path": Path(path),
        "lane": lane,
        "density": density,
        "alpha_box": alpha_box,
        "flat": flat,
        "full": (flat.width / density, flat.height / density),
        "content": (content[0] / density, content[1] / density),
    }


def single_frame_max_width(frame_w: float, frame_h: float) -> float:
    """CSS px cap for a lone capture's frame.

    A lone capture prints at most at its natural size (1 logical px = 1 CSS
    px) and at most FIGURE_SINGLE_MAX_HEIGHT_PX tall, so a small control
    (Figure 19.4's combo box) is not blown up to fill the text width.
    """
    return min(FIGURE_SINGLE_MAX_HEIGHT_PX * frame_w / frame_h, frame_w)


def plan_figure_row(measures):
    """Trim targets, frame aspect and per-image width percentages for one row.

    Pure geometry (no image I/O) so the self-test can pin the rule.
    `measures` items need "lane", "full" and "content" (logical px).
    """
    framed = [m["full"] for m in measures if m["lane"] in _CHROME_LANES]
    ref_w = max((w for w, _ in framed), default=0.0)
    ref_h = max((h for _, h in framed), default=0.0)
    sizes = []
    for m in measures:
        full_w, full_h = m["full"]
        content_w, content_h = m["content"]
        if m["lane"] in _CHROME_LANES:
            sizes.append((full_w, full_h))
            continue
        target_w = max(content_w, min(full_w, ref_w)) if ref_w else content_w
        target_h = max(content_h, min(full_h, ref_h)) if ref_h else content_h
        sizes.append((target_w, target_h))
    frame_w = max(max(w for w, _ in sizes), FIGURE_MIN_FRAME_LOGICAL_W)
    frame_h = max(h for _, h in sizes)
    low, high = FIGURE_FRAME_ASPECT_RANGE
    if frame_w / frame_h > high:
        frame_h = frame_w / high
    elif frame_w / frame_h < low:
        frame_w = frame_h * low
    widths = []
    for w, h in sizes:
        scale = 1.0  # shared scale: logical px map 1:1 onto the frame
        if w / frame_w < FIGURE_MIN_FILL and h / frame_h < FIGURE_MIN_FILL:
            scale = min(frame_w / w, frame_h / h, FIGURE_MAX_CONTAIN_SCALE)
        widths.append(100.0 * w * scale / frame_w)
    return {"sizes": sizes, "frame": (frame_w, frame_h), "width_pct": widths}


def _figure_derivative(measure, size):
    """Crop of the original capture to `size` logical px (top-left anchored)."""
    density = measure["density"]
    flat = measure["flat"]
    box_w = min(flat.width, int(round(size[0] * density)))
    box_h = min(flat.height, int(round(size[1] * density)))
    unchanged = (box_w, box_h) == flat.size and measure["alpha_box"] == (
        0, 0, flat.width, flat.height)
    if unchanged and measure["path"].suffix.lower() == ".png":
        with_alpha = False
        try:
            from PIL import Image  # type: ignore

            with Image.open(measure["path"]) as im:
                with_alpha = "A" in im.getbands() and im.getchannel("A").getextrema()[0] < 255
        except Exception:  # noqa: BLE001
            with_alpha = True
        if not with_alpha:
            return measure["path"]
    key = hashlib.sha256(
        f"{measure['path']}:{measure['path'].stat().st_mtime_ns}:{box_w}x{box_h}".encode()
    ).hexdigest()[:20]
    FIGURE_CACHE_DIR.mkdir(parents=True, exist_ok=True)
    out = FIGURE_CACHE_DIR / f"{measure['path'].stem}-{key}.png"
    if not out.is_file():
        flat.crop((0, 0, box_w, box_h)).save(out, format="PNG", optimize=True)
    return out


def _cell_img_url(cell_html):
    tag = _IMG_TAG_RE.search(cell_html)
    if not tag:
        return None, None
    src = _SRC_RE.search(tag.group(0))
    return tag, (src.group(1) if src else None)


def normalize_comparison_figures(html, image_sources=None):
    """Applies the frame rule above to every table row that holds screenshots."""
    sources = IMAGE_SOURCES if image_sources is None else image_sources
    try:
        from PIL import Image  # type: ignore  # noqa: F401
    except ImportError:
        return html

    def fix_row(row_match):
        row = row_match.group(0)
        cells = list(_TD_RE.finditer(row))
        targets = []
        for cell in cells:
            tag, url = _cell_img_url(cell.group(2))
            source = sources.get(url) if url else None
            if tag is None or source is None or not Path(source).is_file():
                continue
            if Path(source).suffix.lower() not in {".png", ".jpg", ".jpeg", ".webp"}:
                continue
            targets.append((cell, tag, url, measure_screenshot(source)))
        if not targets:
            return row
        plan = plan_figure_row([t[3] for t in targets])
        frame_w, frame_h = plan["frame"]
        single = len(targets) == 1
        frame_style = f"aspect-ratio: {frame_w:.1f} / {frame_h:.1f};"
        if single:
            max_w = single_frame_max_width(frame_w, frame_h)
            frame_style += f" width: min(100%, {max_w:.0f}px);"
        out = row
        for (cell, tag, url, measure), size, pct in zip(
            targets, plan["sizes"], plan["width_pct"]
        ):
            derivative = _figure_derivative(measure, size)
            if derivative != measure["path"]:
                derivative = _maybe_downscale_image(derivative)
            new_url = Path(derivative).resolve().as_uri() if derivative != measure["path"] else url
            if derivative != measure["path"]:
                sources[new_url] = measure["path"]
            alt = re.search(r'\balt="([^"]*)"', tag.group(0))
            img = (
                f'<img class="figure-shot" alt="{alt.group(1) if alt else ""}" '
                f'src="{new_url}" data-lane="{measure["lane"]}" '
                f'data-logical="{size[0]:.0f}x{size[1]:.0f}" style="width: {pct:.2f}%;" />'
            )
            body = cell.group(2)
            # Drop the link wrapper and the <br> before the sub-label; the frame
            # holds the image, the label follows it.
            body = re.sub(r"<a\b[^>]*>\s*<img\b[^>]*>\s*</a>|<img\b[^>]*>", "\x00", body, count=1)
            body = re.sub(r"\x00\s*<br\s*/?>", "\x00", body)
            body = body.replace(
                "\x00", f'<div class="figure-frame" style="{frame_style}">{img}</div>'
            )
            attrs = cell.group(1)
            if "class=" in attrs:
                attrs = attrs.replace('class="', 'class="figure-cell ', 1)
            else:
                attrs += ' class="figure-cell"'
            out = out.replace(cell.group(0), f"<td{attrs}>{body}</td>", 1)
        # A withheld lane (docs/screenshots/comparison-holds.json) keeps an
        # empty frame of the same size with its note, so the row stays aligned.
        withheld_style = frame_style
        for cell in cells:
            withheld = _WITHHELD_RE.search(cell.group(2))
            if not withheld or _IMG_TAG_RE.search(cell.group(2)):
                continue
            body = _WITHHELD_RE.sub(
                lambda m: (
                    f'<div class="figure-frame figure-withheld" style="{withheld_style}">'
                    f"{m.group(1)}</div>"
                ),
                cell.group(2),
                count=1,
            )
            attrs = cell.group(1)
            if "class=" in attrs:
                attrs = attrs.replace('class="', 'class="figure-cell ', 1)
            else:
                attrs += ' class="figure-cell"'
            out = out.replace(cell.group(0), f"<td{attrs}>{body}</td>", 1)
        return out

    return _ROW_RE.sub(fix_row, html)


_IMG_TABLE_RE = re.compile(r"<table\b(?:(?!</table>).)*?<img\b(?:(?!</table>).)*?</table>", re.S)
_TRAILING_P_RE = re.compile(r"<p>((?:(?!<p>|</p>).)*)</p>\s*$", re.S)
_LEADING_CAPTION_RE = re.compile(r"^\s*<p><em>(?:(?!</p>).)*</p>", re.S)
FIGURE_LEAD_IN_MAX_CHARS = 400


def group_figure_tables(html):
    """Wraps each screenshot table with its title lines and caption in one block.

    A screenshot table (a table holding images) is one figure: an optional
    bold title paragraph (Appendix G "**Calculator** (`gui_calculator`)"), an
    optional "Trigger: ..." line for action plates, the table, and its italic
    caption. Chrome does not reliably honour `break-inside: avoid` on tables
    or `break-after: avoid` before them, so the title was stranded at the
    bottom of a page and table rows could split from their labels. A
    `figure-block` div with `break-inside: avoid` keeps the parts together.
    """
    out = []
    pos = 0
    for match in _IMG_TABLE_RE.finditer(html):
        before = html[pos:match.start()]
        lead = ""
        for _ in range(2):
            prev = _TRAILING_P_RE.search(before)
            if not prev:
                break
            inner = prev.group(1)
            text = re.sub(r"<[^>]+>", "", inner).strip()
            if not (inner.startswith("<strong>") or text.startswith("Trigger:")):
                break
            if len(text) > FIGURE_LEAD_IN_MAX_CHARS:
                break
            lead = before[prev.start():] + lead
            before = before[:prev.start()]
        after = html[match.end():]
        caption = _LEADING_CAPTION_RE.match(after)
        caption_html = caption.group(0) if caption else ""
        out.append(before)
        out.append('<div class="figure-block">' + lead + match.group(0) + caption_html + "</div>")
        pos = match.end() + (caption.end() if caption else 0)
    out.append(html[pos:])
    return "".join(out)


_CAPTION_P_RE = re.compile(r"<p>(\s*<em>(?:(?!</?em\b|</p>).)*</em>\s*)</p>", re.S)


def mark_caption_paragraphs(html):
    """Gives paragraphs that are entirely one `<em>` the `caption` class.

    The theme styles `p > em:first-child` as a block caption, but
    `:first-child` ignores text nodes, so inline emphasis that is merely the
    first element of a sentence ("The book is called *The Native Contract*
    because ...") was pulled out onto its own grey line and could strand the
    sentence's opening words at a page bottom. The PDF stylesheet restores
    inline emphasis for every paragraph without this class.
    """
    return _CAPTION_P_RE.sub(r'<p class="caption">\1</p>', html)


def compile_book_html(sections, browser_exe=None):
    """Compile all Markdown sections into a single self-contained HTML publication."""
    mmdc_cmd = find_mermaid_cli()
    mermaid_js_path = find_mermaid_js()
    if browser_exe and mermaid_js_path:
        print(f"Detected Mermaid renderer: headless browser ({os.path.basename(browser_exe)}) with {mermaid_js_path.name}")
        prerender_all_diagrams(sections, DIAGRAMS_DIR, mmdc_cmd, browser_exe=browser_exe)
    elif mmdc_cmd:
        print(f"Detected Mermaid renderer: {' '.join(mmdc_cmd)}")
        prerender_all_diagrams(sections, DIAGRAMS_DIR, mmdc_cmd, browser_exe=browser_exe)
    else:
        print("Warning: Mermaid renderer (browser/mmdc/npx) not found. Diagrams will be rendered as code.")

    md_converter = markdown.Markdown(
        extensions=[
            "extra",
            "tables",
            "fenced_code",
            "toc",
            "codehilite",
        ],
        extension_configs={
            "codehilite": {
                "css_class": "codehilite",
                "guess_lang": False,
                "use_pygments": True,
            }
        }
    )

    pygments_css = HtmlFormatter(style="friendly").get_style_defs(".codehilite")
    custom_css = ""
    if CUSTOM_CSS_PATH.is_file():
        with open(CUSTOM_CSS_PATH, "r", encoding="utf-8") as f:
            custom_css = f.read()

    # Cover image path: check for explicit cover files or any cover* in MEDIA_DIR
    cover_candidates = [
        MEDIA_DIR / "cover-the-native-contract.jpg",
        MEDIA_DIR / "cover-the-native-contract.png",
        MEDIA_DIR / "cover-the-native-contract.svg",
        MEDIA_DIR / "cover.jpg",
        MEDIA_DIR / "cover.png",
        MEDIA_DIR / "cover.svg",
        MEDIA_DIR / "cover-1792378750780-190e98c8.jpg",
    ] + sorted(MEDIA_DIR.glob("cover*"))

    cover_uri = ""
    for cand in cover_candidates:
        if cand.is_file() and cand.stat().st_size > 0:
            cover_uri = cand.resolve().as_uri()
            break

    designed_cover = (MEDIA_DIR / "cover-the-native-contract.jpg").is_file()
    first_page_extra_css = "margin: 0;" if designed_cover else ""
    cover_fullbleed_css = """
.book-cover-page-fullbleed {
    padding: 0;
    margin: 0;
    width: 8.5in;
    height: 11in;
    overflow: hidden;
}
.cover-image-fullbleed {
    width: 8.5in;
    height: 11in;
    max-width: none;
    max-height: none;
    object-fit: cover;
    object-position: center;
    border-radius: 0;
    box-shadow: none;
    margin: 0;
    display: block;
}
""" if designed_cover else ""

    body_html_parts = []

    # 1. Front Cover Page (always generated)
    if designed_cover and cover_uri:
        body_html_parts.append(f"""
    <div class="book-cover-page book-cover-page-fullbleed">
        <img class="cover-image cover-image-fullbleed" src="{cover_uri}" alt="The Native Contract Cover">
    </div>
    """)
    else:
        cover_img_html = f'<img class="cover-image" src="{cover_uri}" alt="The Native Contract Cover">' if cover_uri else """
        <div class="cover-emblem">
            <svg width="180" height="180" viewBox="0 0 120 120" fill="none" xmlns="http://www.w3.org/2000/svg">
                <rect x="15" y="15" width="90" height="90" rx="16" stroke="#0969da" stroke-width="4" fill="#f0f6fc"/>
                <path d="M35 45h50M35 60h50M35 75h30" stroke="#0969da" stroke-width="3" stroke-linecap="round"/>
                <circle cx="80" cy="75" r="8" fill="#1a7f37"/>
            </svg>
        </div>
    """

        body_html_parts.append(f"""
    <div class="book-cover-page">
        {cover_img_html}
        <div class="cover-text">
            <h1 class="cover-title">The Native Contract</h1>
            <h2 class="cover-subtitle">Building Cross-Platform Desktop Applications in Rust with Native Controls</h2>
            <div class="cover-authors">Chris Liebert</div>
            <div class="cover-meta">First Edition &bull; Production Reference &bull; ~500 Pages</div>
        </div>
    </div>
    """)

    # 2. Table of Contents
    body_html_parts.append("""
    <div class="toc-page">
        <h1 class="toc-heading">Table of Contents</h1>
        <div class="toc-container">
    """)

    last_part = None
    for idx, sec in enumerate(sections, 1):
        part = sec["part"]
        if part and part != last_part:
            last_part = part
            is_intro = (
                sec["rel_path"].endswith("00-part-intro.md")
                or sec["title"].strip().lower() == part.strip().lower()
            )
            if is_intro:
                body_html_parts.append(
                    f'<h2 class="toc-part-title"><a href="#section-{idx}">{part}</a></h2>'
                )
                continue
            else:
                body_html_parts.append(f'<h2 class="toc-part-title">{part}</h2>')

        body_html_parts.append(
            f'<div class="toc-item">'
            f'<a class="toc-link" href="#section-{idx}">'
            f'<span class="toc-item-title">{sec["title"]}</span>'
            f'<span class="toc-leader"></span>'
            f'</a>'
            f'</div>'
        )

    body_html_parts.append("""
        </div>
    </div>
    """)

    # 3. Content Sections
    print(f"Compiling {len(sections)} sections from SUMMARY.md...")
    path_to_section = {
        Path(sec["rel_path"]).as_posix(): idx
        for idx, sec in enumerate(sections, 1)
    }
    for idx, sec in enumerate(sections, 1):
        rel_path = sec["rel_path"]
        md_file = BOOK_DIR / rel_path
        if not md_file.is_file():
            print(f"  [skip] Section file not found: {md_file}")
            continue

        with open(md_file, "r", encoding="utf-8") as f:
            raw_md = f.read()

        # Preprocessing transforms
        processed_md = resolve_image_sources(raw_md, md_file)
        processed_md = resolve_internal_links(processed_md, md_file, path_to_section)
        processed_md = transform_callouts(processed_md)
        processed_md = transform_mermaid_blocks(processed_md, DIAGRAMS_DIR, mmdc_cmd)

        # Convert to HTML
        md_converter.reset()
        section_html = mark_caption_paragraphs(
            group_figure_tables(
                mark_long_code_blocks(
                    soften_table_code(
                        normalize_comparison_figures(md_converter.convert(processed_md))
                    )
                )
            )
        )

        is_part_intro = "00-part-intro.md" in rel_path
        section_class = "book-part-intro" if is_part_intro else "book-chapter"

        body_html_parts.append(f"""
        <section class="{section_class}" id="section-{idx}">
            {section_html}
        </section>
        """)

    full_body = "\n".join(body_html_parts)

    html_template = f"""<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>The Native Contract</title>
<style>
/* CSS Paged Media Standards */
@page {{
    size: letter;
    margin-top: 22mm;
    margin-bottom: 22mm;
    margin-left: 20mm;
    margin-right: 20mm;
    @bottom-center {{
        content: counter(page);
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        font-size: 9pt;
        color: #6e7781;
    }}
}}

@page :first {{
    {first_page_extra_css}
    @top-left {{
        content: "";
    }}
    @top-right {{
        content: "";
    }}
    @top-center {{
        content: "";
    }}
    @bottom-left {{
        content: "";
    }}
    @bottom-right {{
        content: "";
    }}
    @bottom-center {{
        content: "";
    }}
}}

@page :left {{
    @top-left {{
        content: "The Native Contract";
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        font-size: 8pt;
        color: #8c959f;
        text-transform: uppercase;
        letter-spacing: 0.05em;
    }}
}}

@page :right {{
    @top-right {{
        content: "Native GUI in Rust";
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        font-size: 8pt;
        color: #8c959f;
        text-transform: uppercase;
        letter-spacing: 0.05em;
    }}
}}

/* Base Typography */
body {{
    font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Helvetica, Arial, sans-serif;
    color: #1f2328;
    line-height: 1.65;
    font-size: 10.5pt;
    background: #ffffff;
    margin: 0;
    padding: 0;
}}

p {{
    orphans: 3;
    widows: 3;
}}

/* Page Break Management */
.book-cover-page {{
    break-before: page;
    break-after: page;
    page-break-before: always;
    page-break-after: always;
    text-align: center;
    padding-top: 25mm;
    padding-bottom: 20mm;
    margin: 0 auto;
}}
.cover-emblem {{
    margin: 0 auto 30px auto;
    display: inline-block;
}}
.cover-image {{
    max-width: 90%;
    max-height: 52vh;
    border-radius: 8px;
    box-shadow: 0 8px 30px rgba(0,0,0,0.18);
    margin: 0 auto 25px auto;
    display: block;
}}
.cover-title {{
    font-size: 32pt;
    font-weight: 800;
    color: #0969da;
    margin: 15px 0 8px 0;
    letter-spacing: -0.025em;
    line-height: 1.15;
}}
.cover-subtitle {{
    font-size: 13.5pt;
    font-weight: 400;
    color: #57606a;
    max-width: 82%;
    margin: 0 auto 28px auto;
    line-height: 1.45;
}}
.cover-authors {{
    font-size: 15pt;
    font-weight: 700;
    color: #1f2328;
    margin-top: 35px;
    letter-spacing: 0.01em;
}}
.cover-meta {{
    font-size: 9pt;
    color: #8c959f;
    margin-top: 10px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
}}
{cover_fullbleed_css}

.toc-page {{
    break-before: page;
    break-after: page;
    padding-top: 10mm;
}}
.toc-heading {{
    font-size: 22pt;
    font-weight: 700;
    border-bottom: 2px solid #d0d7de;
    padding-bottom: 8px;
    margin-bottom: 20px;
    color: #1f2328;
}}
.toc-part-title {{
    font-size: 12pt;
    font-weight: 700;
    color: #0969da;
    margin-top: 16px;
    margin-bottom: 6px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    border-bottom: 1px solid #eaecef;
    padding-bottom: 3px;
}}
.toc-part-title a {{
    color: inherit;
    text-decoration: none;
}}
.toc-part-title a:hover {{
    text-decoration: underline;
}}
.toc-item {{
    font-size: 9.5pt;
    padding: 2px 0;
    line-height: 1.4;
}}
.toc-link {{
    display: flex;
    align-items: baseline;
    text-decoration: none;
    color: #24292f;
    width: 100%;
}}
.toc-link:hover {{
    color: #0969da;
}}
.toc-item-title {{
    flex-shrink: 0;
    max-width: 90%;
}}
.toc-leader {{
    flex-grow: 1;
    border-bottom: 1px dotted #8c959f;
    margin-left: 8px;
    margin-right: 4px;
    height: 1px;
    min-width: 20px;
    position: relative;
    top: -3px;
}}

.book-part-intro,
.book-chapter {{
    break-before: page;
    padding-top: 5mm;
}}

/* Headings - prevent orphan headers and intra-heading slicing */
h1, h2, h3, h4, h5, h6 {{
    break-after: avoid;
    break-after: avoid-page;
    page-break-after: avoid;
    break-inside: avoid;
    page-break-inside: avoid;
}}

/* Keep each heading with the first block that follows it. That block used to
   avoid a break after itself too, which chained heading + paragraph + a long
   listing or figure and pushed all three to the next page, leaving pages
   mostly empty. Paragraph orphans (3 lines) still keep a heading from
   standing alone. */
h1 + *, h2 + *, h3 + *, h4 + *, h5 + *, h6 + * {{
    break-before: avoid;
    break-before: avoid-page;
    page-break-before: avoid;
}}

h1 {{
    font-size: 20pt;
    font-weight: 700;
    color: #0969da;
    border-bottom: 1.5px solid #d0d7de;
    padding-bottom: 6px;
    margin-top: 0;
    margin-bottom: 14px;
}}
h2 {{
    font-size: 14pt;
    font-weight: 600;
    color: #1f2328;
    margin-top: 22px;
    margin-bottom: 10px;
    border-bottom: 1px solid #eaecef;
    padding-bottom: 4px;
}}
h3 {{
    font-size: 11.5pt;
    font-weight: 600;
    color: #24292f;
    margin-top: 16px;
    margin-bottom: 8px;
}}
h4, h5, h6 {{
    font-size: 10.5pt;
    font-weight: 600;
    color: #57606a;
}}

/* Images & Chapter Illustrations */
img {{
    max-width: 100%;
    box-sizing: border-box;
    height: auto;
    display: block;
    margin: 12px auto;
    border-radius: 6px;
}}

img[src*="/media/ch"] {{
    max-height: 480px;
    object-fit: contain;
    border: 1px solid #d0d7de;
    box-shadow: 0 4px 18px rgba(0, 0, 0, 0.12);
    margin-top: 10px;
    margin-bottom: 15px;
}}

/* Blockquotes & Chapter Summaries */
blockquote {{
    border-left: 4px solid #0969da;
    background-color: #f6f8fa;
    color: #24292f;
    padding: 12px 16px;
    margin: 14px 0;
    border-radius: 0 6px 6px 0;
    break-inside: avoid;
}}
blockquote p {{
    margin: 0 0 8px 0;
}}
blockquote p:last-child {{
    margin-bottom: 0;
}}

/* Callouts */
.callout {{
    margin: 14px 0;
    padding: 10px 14px;
    border-radius: 6px;
    border-left: 4px solid #0969da;
    background-color: #ddf4ff;
    break-inside: avoid;
}}
.callout-note {{ border-left-color: #0969da; background-color: #f0f8ff; }}
.callout-tip {{ border-left-color: #1a7f37; background-color: #f2fcf4; }}
.callout-important {{ border-left-color: #8250df; background-color: #faf5ff; }}
.callout-warning {{ border-left-color: #9a6700; background-color: #fffbeb; }}
.callout-caution {{ border-left-color: #cf222e; background-color: #fff0f0; }}

.callout-header {{
    font-weight: 700;
    font-size: 9pt;
    margin-bottom: 4px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
}}
.callout-note .callout-header {{ color: #0969da; }}
.callout-tip .callout-header {{ color: #1a7f37; }}
.callout-important .callout-header {{ color: #8250df; }}
.callout-warning .callout-header {{ color: #9a6700; }}
.callout-caution .callout-header {{ color: #cf222e; }}
.callout-body {{
    font-size: 10pt;
    line-height: 1.5;
}}

/* Code Blocks & Inlines */
code {{
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;
    font-size: 8.5pt;
    background-color: #eff1f3;
    padding: 2px 5px;
    border-radius: 4px;
    color: #1f2328;
}}

pre {{
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;
    font-size: 8pt;
    background-color: #f6f8fa;
    border: 1px solid #d0d7de;
    border-radius: 6px;
    padding: 10px 12px;
    line-height: 1.45;
    break-inside: avoid;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-wrap: break-word;
}}
pre code {{
    background-color: transparent;
    padding: 0;
    color: inherit;
    font-size: 8pt;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-wrap: break-word;
}}

.codehilite {{
    margin: 12px 0;
    border-radius: 6px;
    break-inside: avoid;
}}
/* Long listings (see `mark_long_code_blocks`) may continue on the next page
   instead of leaving the rest of this one empty; keep 4 lines together at
   each end of the break. */
.codehilite.breakable,
.codehilite.breakable pre,
pre.breakable {{
    break-inside: auto;
    page-break-inside: auto;
    orphans: 4;
    widows: 4;
}}
.codehilite pre {{
    font-size: 8pt;
    white-space: pre-wrap;
    word-break: break-word;
    overflow-wrap: break-word;
}}

/* Figure Captions & Visual Blocks */
table + p,
.platform-card + p,
.mermaid-diagram-card + p,
p > em:first-child,
div > em:last-child {{
    break-before: avoid;
    break-before: avoid-page;
    page-break-before: avoid;
    break-inside: avoid;
    page-break-inside: avoid;
}}

/* Lead-ins stay with what they introduce. Atlas entries are a bold title
   paragraph (plus, for action plates, a "Trigger: ..." line) followed by a
   one-row screenshot table that cannot split; without this the title was
   stranded at the bottom of most atlas pages and its plate started the next
   page. A prose lead-in ("The fields, by category:") keeps its table's first
   rows on the same page the same way. */
/* (A has-selector may not contain another one; one invalid selector in a
   list drops the whole rule.) */
p:has(+ table),
p:has(+ .platform-card),
p:has(+ p + table img) {{
    break-after: avoid;
    break-after: avoid-page;
    page-break-after: avoid;
}}
table:has(img),
.figure-block {{
    break-inside: avoid;
    page-break-inside: avoid;
}}

/* Figure blocks (`group_figure_tables`): the title, table and caption are
   one unit, so their gaps can be tight. Image size is unchanged (cells are
   as wide as before, with less padding); only the vertical air between the
   parts shrinks, which lets three Appendix G plates share a page instead of
   two plus a third of a page left empty. */
.figure-block {{
    margin: 12px 0 16px 0;
}}
.figure-block > p {{
    margin: 0 0 4px 0;
}}
.figure-block > table {{
    margin: 4px 0 0 0;
}}
.figure-block > table thead th,
.figure-block > table tbody td {{
    padding: 5px 6px;
}}
.figure-block > table td sub {{
    margin-top: 2px;
}}
.figure-block > table td img {{
    margin-bottom: 3px;
}}
.figure-block > table + p {{
    margin: 6px 0 0 0;
}}
.figure-block > table + p.caption > em {{
    margin: 0;
}}

/* Screenshot frames (`normalize_comparison_figures`): every image cell in a
   row holds the same frame box (same width, same aspect ratio, neutral
   border, no shadow: Chrome prints a box-shadow as a separate grey raster,
   which PDF viewers showed as a heavy letterbox around the captures). The
   image is centred in its frame at the row's shared scale; the label under
   each frame therefore sits on one baseline. Selectors outrank the theme's
   `table td img` rules, which load later. */
body table:has(td.figure-cell) {{
    box-shadow: none !important;
}}
body table td.figure-cell {{
    vertical-align: top;
    text-align: center;
}}
/* The theme drops the last cell's right border, which made the last frame
   1 px wider (and its aspect-ratio frame taller) than its neighbours. */
body table td.figure-cell:last-child {{
    border-right: 1px solid transparent;
}}
body table td.figure-cell .figure-frame {{
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 100%;
    margin: 0 auto 4px auto;
    padding: 4px;
    background: #ffffff;
    /* #c8d1da is used only for screenshot frames, so
       check_book_pdf_layout.py can find them in the PDF. */
    border: 1px solid #c8d1da;
    border-radius: 4px;
    overflow: hidden;
    break-inside: avoid;
    page-break-inside: avoid;
}}
body table td.figure-cell .figure-frame img.figure-shot {{
    display: block;
    height: auto !important;
    max-width: 100% !important;
    max-height: 100% !important;
    min-width: 0;
    margin: 0 !important;
    border: 0 !important;
    border-radius: 0 !important;
    /* Same hairline on every lane: white Win32/Cocoa windows and grey GTK
       client areas both read as a bounded capture on the white frame. */
    outline: 1px solid rgba(31, 35, 40, 0.18);
    outline-offset: 0;
    box-shadow: none !important;
    transform: none !important;
    object-fit: contain;
}}
body table td.figure-cell sub {{
    display: block;
    margin-top: 2px;
}}
/* A withheld lane: same frame, no image, a short note naming why. */
body table td.figure-cell .figure-frame.figure-withheld {{
    /* Same solid border as an image frame (one border rule for every
       lane, and the PDF check measures it like any other frame); the
       grey fill marks the lane as having no capture. */
    background: #f6f8fa;
    padding: 4px 6px;
}}
body table td.figure-cell .figure-frame.figure-withheld em {{
    font-size: 0.72em;
    line-height: 1.2;
    color: #57606a;
}}

/* Only whole-paragraph emphasis is a caption (`mark_caption_paragraphs`).
   The theme's `p > em:first-child` caption rule also matches inline emphasis
   that happens to be a paragraph's first element (text nodes do not count
   for :first-child); keep that emphasis inline. Higher specificity than the
   theme rule, which is loaded later. */
body p:not(.caption) > em:first-child {{
    display: inline;
    font-size: inherit;
    color: inherit;
    line-height: inherit;
    margin: 0;
    break-before: auto;
    page-break-before: auto;
}}

/* Tables */
table {{
    table-layout: fixed;
    width: 100%;
    border-collapse: collapse;
    margin: 16px 0;
    font-size: 9pt;
    break-inside: auto;
    page-break-inside: auto;
}}
table.compact {{
    break-inside: avoid;
    page-break-inside: avoid;
}}
thead {{
    display: table-header-group;
}}
tr {{
    break-inside: avoid;
    break-inside: avoid-page;
    page-break-inside: avoid;
}}
table td img:not([height]),
td img:not([height]) {{
    max-width: 100%;
    height: auto;
}}
table td img[height],
td img[height] {{
    max-width: 100%;
    object-fit: contain;
}}
th, td {{
    border: 1px solid #d0d7de;
    padding: 6px 10px;
    text-align: left;
    overflow-wrap: break-word;
    word-break: normal;
}}
th code, td code {{
    white-space: normal;
    overflow-wrap: break-word;
    word-break: normal;
}}
/* Wide tables (5+ columns): use a compact table font so many columns fit cleanly across the page (B-1417) */
table.wide-table th, table.wide-table td {{
    font-size: 8pt;
    padding: 4px 6px;
}}
table.wide-table th code, table.wide-table td code {{
    font-size: 7.5pt;
}}
p code, li code {{
    overflow-wrap: anywhere;
}}
th {{
    background-color: #f6f8fa;
    font-weight: 600;
}}
tr:nth-child(even) {{
    background-color: #fbfcfd;
}}

/* Mermaid Diagram Cards */
.mermaid-diagram-card {{
    background: #fbfcfd;
    border: 1px solid #d0d7de;
    border-radius: 8px;
    padding: 14px 16px;
    margin: 18px 0;
    break-inside: avoid;
    text-align: center;
    box-shadow: 0 1px 3px rgba(0, 0, 0, 0.04);
}}
.diagram-tag {{
    font-size: 7.5pt;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: #6e7781;
    margin-bottom: 10px;
    text-align: left;
}}
.mermaid-svg {{
    max-width: 100%;
    max-height: 520px;
    height: auto;
    display: block;
    margin: 0 auto;
    object-fit: contain;
}}
.mermaid-code {{
    background: transparent;
    border: none;
    padding: 0;
    margin: 0;
    font-size: 8pt;
    text-align: left;
}}

/* Embedded Pygments Style */
{pygments_css}

/* Book Custom CSS */
{custom_css}
</style>
</head>
<body>
{full_body}
</body>
</html>
"""
    return html_template


def _headless_new_rejected(stderr, stdout):
    """True when the browser does not understand --headless=new."""
    text = f"{stderr or ''}\n{stdout or ''}".lower()
    if "headless" not in text:
        return False
    markers = (
        "unrecognized",
        "unknown",
        "not supported",
        "unsupported",
        "bad flag",
        "invalid",
    )
    return any(marker in text for marker in markers)


def _run_browser_print(browser_exe, html_uri, pdf_abs, headless_flag, header_template, footer_template):
    """One headless print attempt. Returns (ok, retry_with_old_headless).

    Uses the lean Chrome flags that complete reliably on this book (~500pp). A prior
    combination with --display-header-footer / custom user-data-dir could hang until
    killed; we now enforce a timeout and prefer --no-pdf-header-footer.
    """
    cmd = [
        browser_exe,
        headless_flag,
        "--disable-gpu",
        "--no-pdf-header-footer",
        "--run-all-compositor-stages-before-draw",
        "--virtual-time-budget=120000",
        f"--print-to-pdf={pdf_abs}",
        html_uri,
    ]
    try:
        print(f"Executing: {os.path.basename(browser_exe)} {headless_flag} --print-to-pdf")
        try:
            res = subprocess.run(cmd, capture_output=True, text=True, timeout=900)
        except subprocess.TimeoutExpired:
            print(
                "ERROR: browser PDF print timed out after 900s "
                "(previously this could hang indefinitely)."
            )
            return False, False
        produced = pdf_abs.is_file() and pdf_abs.stat().st_size > 0
        if res.returncode == 0 and produced:
            return True, False
        if pdf_abs.is_file() and pdf_abs.stat().st_size == 0:
            try:
                pdf_abs.unlink()
            except OSError:
                pass
        retry = headless_flag == "--headless=new" and (
            _headless_new_rejected(res.stderr, res.stdout) or not produced
        )
        if not retry:
            print(f"Browser exited with error code {res.returncode}")
            if res.stderr:
                print("STDERR:", res.stderr[-2000:])
        return False, retry
    except Exception as exc:
        print(f"Browser print failed: {exc}")
        return False, False



def build_pdf_with_browser(html_path, output_pdf_path, browser_exe):
    """Render HTML to PDF using headless Chrome, Chromium, or Edge."""
    html_abs = Path(html_path).resolve()
    pdf_abs = Path(output_pdf_path).resolve()

    pdf_abs.parent.mkdir(parents=True, exist_ok=True)

    header_template = " "
    footer_template = " "

    html_uri = html_abs.as_uri()
    ok, retry = _run_browser_print(
        browser_exe, html_uri, pdf_abs, "--headless=new", header_template, footer_template
    )
    if ok:
        return True
    if not retry:
        return False
    print("`--headless=new` failed; retrying once with `--headless`.")
    ok, _ignored = _run_browser_print(
        browser_exe, html_uri, pdf_abs, "--headless", header_template, footer_template
    )
    return ok


def build_pdf_with_wkhtmltopdf(html_path, output_pdf_path, wkhtml_exe):
    """Render HTML to PDF using wkhtmltopdf."""
    html_abs = Path(html_path).resolve()
    pdf_abs = Path(output_pdf_path).resolve()

    cmd = [
        wkhtml_exe,
        "--page-size", "Letter",
        "--margin-top", "20mm",
        "--margin-bottom", "20mm",
        "--margin-left", "18mm",
        "--margin-right", "18mm",
        "--encoding", "utf-8",
        "--enable-local-file-access",
        str(html_abs),
        str(pdf_abs),
    ]

    print("Executing wkhtmltopdf...")
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.returncode != 0:
        print("wkhtmltopdf error:", res.stderr)
        return False

    return pdf_abs.is_file() and pdf_abs.stat().st_size > 0


def main():
    parser = argparse.ArgumentParser(description="Build The Native Contract book as a publication PDF.")
    parser.add_argument("-o", "--output", default=str(DEFAULT_OUTPUT_PDF), help="Output PDF file path")
    parser.add_argument("--keep-html", action="store_true", help="Keep the compiled intermediate HTML file")
    parser.add_argument("--engine", choices=["chrome", "chromium", "edge", "wkhtmltopdf"], help="Force specific PDF engine")
    parser.add_argument("--open", action="store_true", help="Open the generated PDF after building")
    parser.add_argument("--strict", action="store_true", help="Fail if any referenced images are missing")
    parser.add_argument("--slim", action="store_true", help="Downscale raster images for a smaller PDF")
    args = parser.parse_args()

    global SLIM_MODE, STRICT_MISSING_IMAGES, MISSING_IMAGES
    SLIM_MODE = bool(args.slim)
    STRICT_MISSING_IMAGES = bool(args.strict)
    MISSING_IMAGES = []

    engine_name, engine_path = find_pdf_engine(args.engine)
    if not engine_name:
        print_missing_engine_help()
        sys.exit(1)

    print(f"Selected PDF Engine: {engine_name} ({engine_path})")

    summary_file = BOOK_DIR / "SUMMARY.md"
    sections = parse_summary(summary_file)
    print(f"Discovered {len(sections)} sections in SUMMARY.md.")

    html_content = compile_book_html(sections, browser_exe=engine_path if engine_name in ("chrome", "edge") else None)

    if MISSING_IMAGES:
        unique = sorted(set(MISSING_IMAGES))
        print(f"WARNING: {len(unique)} missing image(s) were skipped (no broken-image boxes):")
        for item in unique:
            print(f"  - {item}")
        if STRICT_MISSING_IMAGES:
            print("ERROR: --strict set; failing because images are missing.")
            sys.exit(2)

    temp_html_path = BOOK_DIR / "the-native-contract-compiled.html"
    print(f"Writing compiled book HTML to {temp_html_path.name}...")
    with open(temp_html_path, "w", encoding="utf-8") as f:
        f.write(html_content)

    if args.slim and args.output == str(DEFAULT_OUTPUT_PDF):
        args.output = str(BOOK_DIR / "the-native-contract-slim.pdf")
    output_pdf = Path(args.output).resolve()
    print(f"Building PDF -> {output_pdf}...")

    success = False
    if engine_name in ("chrome", "edge"):
        success = build_pdf_with_browser(temp_html_path, output_pdf, engine_path)
    elif engine_name == "wkhtmltopdf":
        success = build_pdf_with_wkhtmltopdf(temp_html_path, output_pdf, engine_path)

    if not args.keep_html and temp_html_path.is_file():
        try:
            temp_html_path.unlink()
        except Exception:
            pass

    if success:
        size_mb = output_pdf.stat().st_size / (1024 * 1024)
        print(f"\nSUCCESS: PDF built successfully!")
        print(f"Output File: {output_pdf}")
        print(f"File Size:   {size_mb:.2f} MB")

        zip_path = BOOK_DIR / "the-native-contract.zip"
        if zip_path.is_file():
            print(f"Updating archive: {zip_path.name}...")
            with zipfile.ZipFile(zip_path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
                zf.write(output_pdf, arcname=output_pdf.name)

        if args.open:
            if sys.platform == "win32":
                os.startfile(output_pdf)
            elif sys.platform == "darwin":
                subprocess.run(["open", str(output_pdf)])
            else:
                subprocess.run(["xdg-open", str(output_pdf)])
    else:
        print("\nERROR: Failed to generate PDF.")
        sys.exit(1)


if __name__ == "__main__":
    main()

