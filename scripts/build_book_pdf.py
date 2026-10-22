#!/usr/bin/env python3
"""
build_book_pdf.py — Build a publication-grade PDF of "The Native Contract".

Compiles all sections from `book/SUMMARY.md` into a styled, unified publication
document with syntax highlighting, illustrations, tables, and callouts, then
renders it to PDF using headless Chrome/Edge or wkhtmltopdf with interactive bookmarks.

Usage:
    python scripts/build_book_pdf.py [--output PATH] [--keep-html] [--engine ENGINE] [--open]
"""

import argparse
import os
import re
import shutil
import subprocess
import sys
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
CUSTOM_CSS_PATH = BOOK_DIR / "theme" / "custom.css"
DEFAULT_OUTPUT_PDF = BOOK_DIR / "the-native-contract.pdf"


def find_pdf_engine(preferred_engine=None):
    """Detect available PDF rendering engines (Chrome, Edge, wkhtmltopdf)."""
    engines = []

    # Common Windows paths for Chrome and Edge
    chrome_paths = [
        shutil.which("chrome"),
        shutil.which("google-chrome"),
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
    ]
    edge_paths = [
        shutil.which("msedge"),
        shutil.which("edge"),
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
    ]
    wkhtml_paths = [
        shutil.which("wkhtmltopdf"),
        r"C:\dev\bin\wkhtmltopdf.exe",
    ]

    for p in chrome_paths:
        if p and os.path.isfile(p):
            engines.append(("chrome", p))
            break

    for p in edge_paths:
        if p and os.path.isfile(p):
            engines.append(("edge", p))
            break

    for p in wkhtml_paths:
        if p and os.path.isfile(p):
            engines.append(("wkhtmltopdf", p))
            break

    if preferred_engine:
        for name, path in engines:
            if name == preferred_engine:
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


def resolve_image_sources(md_text, md_file_path):
    """Rewrite relative markdown image links to absolute file:/// URLs."""
    parent_dir = md_file_path.parent

    def replace_img(match):
        alt = match.group(1)
        src = match.group(2)
        # If already absolute or URL, keep it
        if src.startswith("http://") or src.startswith("https://") or src.startswith("file:///"):
            return match.group(0)

        # Resolve relative to current md file
        abs_img_path = (parent_dir / src).resolve()
        if abs_img_path.is_file():
            # Standardize forward slashes
            url = abs_img_path.as_uri()
            return f"![{alt}]({url})"
        return match.group(0)

    # Markdown images: ![alt](src)
    md_text = re.sub(r'!\[([^\]]*)\]\(([^)]+)\)', replace_img, md_text)

    # HTML <img> tags if any: <img src="...">
    def replace_html_img(match):
        src = match.group(1)
        if src.startswith("http://") or src.startswith("https://") or src.startswith("file:///"):
            return match.group(0)
        abs_img_path = (parent_dir / src).resolve()
        if abs_img_path.is_file():
            url = abs_img_path.as_uri()
            return f'src="{url}"'
        return match.group(0)

    md_text = re.sub(r'src="([^"]+)"', replace_html_img, md_text)
    return md_text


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


def transform_mermaid_blocks(md_text):
    """Format Mermaid blocks as readable architectural diagram panels."""
    pattern = re.compile(r'```mermaid\n([\s\S]*?)\n```', re.MULTILINE)

    def replace_mermaid(match):
        code = match.group(1).strip()
        # Clean HTML escaping
        safe_code = code.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")
        return (
            f'<div class="mermaid-diagram-card">\n'
            f'  <div class="diagram-tag">Architectural Diagram</div>\n'
            f'  <pre class="mermaid-code"><code>{safe_code}</code></pre>\n'
            f'</div>'
        )

    return pattern.sub(replace_mermaid, md_text)


def compile_book_html(sections):
    """Compile all Markdown sections into a single self-contained HTML publication."""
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

    # Cover image path
    cover_img_path = MEDIA_DIR / "cover-1792378750780-190e98c8.jpg"
    cover_uri = cover_img_path.as_uri() if cover_img_path.is_file() else ""

    body_html_parts = []

    # 1. Front Cover Page
    if cover_uri:
        body_html_parts.append(f"""
        <div class="book-cover-page">
            <img class="cover-image" src="{cover_uri}" alt="The Native Contract Cover">
            <div class="cover-text">
                <h1 class="cover-title">The Native Contract</h1>
                <h2 class="cover-subtitle">Building Cross-Platform Desktop Applications in Rust with Native Controls</h2>
                <div class="cover-authors">Native GUI Architecture Team &amp; Maintainers</div>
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
    for sec in sections:
        part = sec["part"]
        if part and part != last_part:
            body_html_parts.append(f'<h2 class="toc-part-title">{part}</h2>')
            last_part = part

        clean_title = re.sub(r'^(?:Chapter \d+:\s*|Appendix [A-F]:\s*)', '', sec["title"])
        body_html_parts.append(f'<div class="toc-item"><span class="toc-item-title">{sec["title"]}</span></div>')

    body_html_parts.append("""
        </div>
    </div>
    """)

    # 3. Content Sections
    print(f"Compiling {len(sections)} sections from SUMMARY.md...")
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
        processed_md = transform_callouts(processed_md)
        processed_md = transform_mermaid_blocks(processed_md)

        # Convert to HTML
        md_converter.reset()
        section_html = md_converter.convert(processed_md)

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

/* Page Break Management */
.book-cover-page {{
    break-before: page;
    break-after: page;
    text-align: center;
    padding-top: 10mm;
}}
.cover-image {{
    max-width: 90%;
    max-height: 50vh;
    border-radius: 8px;
    box-shadow: 0 8px 30px rgba(0,0,0,0.18);
    margin-bottom: 20px;
}}
.cover-title {{
    font-size: 28pt;
    font-weight: 800;
    color: #0969da;
    margin: 15px 0 5px 0;
    letter-spacing: -0.02em;
}}
.cover-subtitle {{
    font-size: 13pt;
    font-weight: 400;
    color: #57606a;
    max-width: 80%;
    margin: 0 auto 20px auto;
    line-height: 1.4;
}}
.cover-authors {{
    font-size: 11pt;
    font-weight: 600;
    color: #24292f;
    margin-top: 25px;
}}
.cover-meta {{
    font-size: 9.5pt;
    color: #8c959f;
    margin-top: 8px;
}}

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
.toc-item {{
    font-size: 9.5pt;
    padding: 3px 0;
    color: #24292f;
}}

.book-part-intro,
.book-chapter {{
    break-before: page;
    padding-top: 5mm;
}}

/* Headings */
h1 {{
    font-size: 20pt;
    font-weight: 700;
    color: #0969da;
    border-bottom: 1.5px solid #d0d7de;
    padding-bottom: 6px;
    margin-top: 0;
    margin-bottom: 14px;
    break-after: avoid;
}}
h2 {{
    font-size: 14pt;
    font-weight: 600;
    color: #1f2328;
    margin-top: 22px;
    margin-bottom: 10px;
    border-bottom: 1px solid #eaecef;
    padding-bottom: 4px;
    break-after: avoid;
}}
h3 {{
    font-size: 11.5pt;
    font-weight: 600;
    color: #24292f;
    margin-top: 16px;
    margin-bottom: 8px;
    break-after: avoid;
}}
h4, h5, h6 {{
    font-size: 10.5pt;
    font-weight: 600;
    color: #57606a;
    break-after: avoid;
}}

/* Images & Chapter Illustrations */
img {{
    max-width: 100%;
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
    font-size: 9pt;
    background-color: #eff1f3;
    padding: 2px 5px;
    border-radius: 4px;
    color: #1f2328;
}}

pre {{
    font-family: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace;
    font-size: 8.5pt;
    background-color: #f6f8fa;
    border: 1px solid #d0d7de;
    border-radius: 6px;
    padding: 10px 12px;
    overflow-x: auto;
    line-height: 1.45;
    break-inside: avoid;
}}
pre code {{
    background-color: transparent;
    padding: 0;
    color: inherit;
}}

.codehilite {{
    margin: 12px 0;
    border-radius: 6px;
    break-inside: avoid;
}}

/* Tables */
table {{
    width: 100%;
    border-collapse: collapse;
    margin: 16px 0;
    font-size: 9pt;
    break-inside: avoid;
}}
th, td {{
    border: 1px solid #d0d7de;
    padding: 6px 10px;
    text-align: left;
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
    background: #f6f8fa;
    border: 1px solid #d0d7de;
    border-radius: 6px;
    padding: 12px 14px;
    margin: 14px 0;
    break-inside: avoid;
}}
.diagram-tag {{
    font-size: 8pt;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: #57606a;
    margin-bottom: 6px;
}}
.mermaid-code {{
    background: transparent;
    border: none;
    padding: 0;
    margin: 0;
    font-size: 8pt;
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


def build_pdf_with_browser(html_path, output_pdf_path, browser_exe):
    """Render HTML to PDF using headless Chrome or Edge."""
    html_abs = Path(html_path).resolve()
    pdf_abs = Path(output_pdf_path).resolve()

    pdf_abs.parent.mkdir(parents=True, exist_ok=True)

    header_template = (
        '<div style="font-size:7pt; font-family:-apple-system, BlinkMacSystemFont, Segoe UI, sans-serif; '
        'width:100%; display:flex; justify-content:space-between; color:#8c959f; padding:0 20mm;">'
        '<span>The Native Contract</span><span>Native GUI</span></div>'
    )
    footer_template = (
        '<div style="font-size:8pt; font-family:-apple-system, BlinkMacSystemFont, Segoe UI, sans-serif; '
        'width:100%; text-align:center; color:#6e7781;">'
        '<span class="pageNumber"></span></div>'
    )

    cmd = [
        browser_exe,
        "--headless=new",
        "--disable-gpu",
        "--run-all-compositor-stages-before-draw",
        "--generate-pdf-document-outline",
        "--display-header-footer",
        f"--header-template={header_template}",
        f"--footer-template={footer_template}",
        f"--print-to-pdf={pdf_abs}",
        html_abs.as_uri(),
    ]

    print(f"Executing: {os.path.basename(browser_exe)} --headless=new --print-to-pdf")
    res = subprocess.run(cmd, capture_output=True, text=True)
    if res.returncode != 0:
        print(f"Browser exited with error code {res.returncode}")
        print("STDERR:", res.stderr)
        return False

    if pdf_abs.is_file() and pdf_abs.stat().st_size > 0:
        return True
    return False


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
    parser.add_argument("--engine", choices=["chrome", "edge", "wkhtmltopdf"], help="Force specific PDF engine")
    parser.add_argument("--open", action="store_true", help="Open the generated PDF after building")
    args = parser.parse_args()

    engine_name, engine_path = find_pdf_engine(args.engine)
    if not engine_name:
        print("Error: No suitable PDF rendering engine found (Chrome, Edge, or wkhtmltopdf).")
        sys.exit(1)

    print(f"Selected PDF Engine: {engine_name} ({engine_path})")

    summary_file = BOOK_DIR / "SUMMARY.md"
    sections = parse_summary(summary_file)
    print(f"Discovered {len(sections)} sections in SUMMARY.md.")

    html_content = compile_book_html(sections)

    temp_html_path = BOOK_DIR / "the-native-contract-compiled.html"
    print(f"Writing compiled book HTML to {temp_html_path.name}...")
    with open(temp_html_path, "w", encoding="utf-8") as f:
        f.write(html_content)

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

