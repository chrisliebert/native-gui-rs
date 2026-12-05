#!/usr/bin/env python3
"""Preview or apply Title Case to Markdown headings in tracked .md files."""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# Articles, coordinating conjunctions, and prepositions of four or fewer letters.
SMALL = {
    "a", "an", "the",
    "and", "but", "or", "nor", "for", "yet", "so",
    "as", "at", "by", "in", "of", "on", "to", "up",
    "vs", "vs.", "via", "per",
    "from", "with", "into", "onto", "over", "than",
    "off", "near", "like",
}

# Lowercase-by-design brand / crate names: never rewrite the token.
PRESERVE_EXACT = {
    "native-gui",
    "objc2",
    "libadwaita",
}

# Canonical casing when the token matches case-insensitively and is not a code span.
KNOWN = {
    "github": "GitHub",
    "macos": "macOS",
    "ios": "iOS",
    "ipados": "iPadOS",
    "iphone": "iPhone",
    "ipad": "iPad",
    "win32": "Win32",
    "gtk": "GTK",
    "gtk4": "GTK4",
    "appkit": "AppKit",
    "webkit": "WebKit",
    "e2e": "E2E",
    "wasm": "WASM",
    "dpi": "DPI",
    "gpu": "GPU",
    "api": "API",
    "ci": "CI",
    "pr": "PR",
    "sbom": "SBOM",
    "utf-8": "UTF-8",
    "html5": "HTML5",
    "css": "CSS",
    "dom": "DOM",
    "ffi": "FFI",
    "ipc": "IPC",
    "uia": "UIA",
    "os": "OS",
    "cpu": "CPU",
    "gpu": "GPU",
    "ui": "UI",
    "ux": "UX",
    "id": "ID",
    "ids": "IDs",
    "http": "HTTP",
    "https": "HTTPS",
    "sql": "SQL",
    "sqlite": "SQLite",
    "csv": "CSV",
    "json": "JSON",
    "xml": "XML",
    "pdf": "PDF",
    "png": "PNG",
    "svg": "SVG",
    "cli": "CLI",
    "prds": "PRDs",
    "prd": "PRD",
    "rfc": "RFC",
    "faq": "FAQ",
    "tui": "TUI",
    "pty": "PTY",
    "gpu": "GPU",
    "dx": "DX",
    "aa": "AA",
}

CHANGELOG_SECTIONS = {"Added", "Changed", "Deprecated", "Removed", "Fixed", "Security"}
VERSION_HEADING = re.compile(r"^\[(?:Unreleased|\d+\.\d+)", re.I)

FENCE = re.compile(r"^(`{3,}|~{3,})")
ATX = re.compile(r"^(#{1,6})([ \t]+)(.*)$")


HOSTNAMES = {"chris-rtx"}

# Section numbers / list markers are not the first title word.
SECTION_PREFIX = re.compile(
    r"^(\d+(?:\.\d+)*\.?|[A-Za-z]\d+\.?|\d+\))$"
)
VERSION_TOKEN = re.compile(r"^v\d+(?:\.\d+)*[a-zA-Z0-9-]*$", re.I)

def is_section_prefix(token: str) -> bool:
    lead, core, trail = split_leading_trailing_punct(token)
    return bool(SECTION_PREFIX.match(core) or SECTION_PREFIX.match(token.rstrip(".:)")))


def is_codey(token: str) -> bool:
    """Identifiers, paths, flags, and file names stay untouched."""
    if token in PRESERVE_EXACT or token.lower() in PRESERVE_EXACT:
        return True
    if token in HOSTNAMES or token.lower() in HOSTNAMES:
        return True
    if token.startswith("native-gui"):
        return True
    if VERSION_TOKEN.match(token) or VERSION_TOKEN.match(token.lower()):
        return True
    if token.startswith(("`--", "--", "/", "\\", "crates/", "docs/", "scripts/", "apps/")):
        return True
    if token.startswith(".") and ("/" in token or token.startswith(".vscode")):
        return True
    if "_" in token:
        return True
    if re.search(r"\.(md|rs|py|sh|ps1|toml|json|yml|yaml|txt|lock|svg|png|css|js|mjs|html|io)\b", token, re.I):
        return True
    if "." in token and not token.endswith("."):
        # domains and dotted versions: crates.io, 0.1.x, 1.1.0
        return True
    if "/" in token or "\\" in token:
        # Simple English compounds (show/hide, light/dark) are title-cased;
        # paths and flags stay untouched.
        if re.fullmatch(r"[A-Za-z][A-Za-z0-9-]*(?:/[A-Za-z][A-Za-z0-9-]*)+", token):
            return False
        return True
    # camelCase / PascalCase / mixed internal caps (macOS, Win32, AppKit)
    if any(c.isupper() for c in token[1:]) and any(c.islower() for c in token):
        # still allow hyphenated English with an acronym prefix to be split by caller
        if "-" not in token:
            return True
    return False


def split_leading_trailing_punct(token: str) -> tuple[str, str, str]:
    start = 0
    end = len(token)
    while start < end and not token[start].isalnum():
        # keep leading '&' etc as punct; but '#' in #foo might be an anchor
        start += 1
    while end > start and not token[end - 1].isalnum():
        end -= 1
    return token[:start], token[start:end], token[end:]


def title_atom(atom: str, force_small: bool) -> str:
    if not atom:
        return atom
    if atom in PRESERVE_EXACT:
        return atom
    low = atom.lower()
    if low in KNOWN:
        return KNOWN[low] if not force_small else (atom.lower() if low in SMALL else KNOWN[low])
    if is_codey(atom):
        return atom
    # All-caps acronyms (API, ARM64, L0, X11, F2) stay
    alnum = "".join(c for c in atom if c.isalnum())
    if alnum and atom == atom.upper() and any(c.isalpha() for c in atom):
        return atom
    if force_small and low in SMALL:
        # Keep "In Progress", "To Do", and other already-capped proper names.
        if any(c.isupper() for c in atom):
            return atom
        return atom.lower()
    # Capitalize first letter, leave the rest (don't smash iPhone if missed)
    if atom[0].isalpha():
        return atom[0].upper() + atom[1:]
    return atom


def title_hyphenated(core: str, is_major_for_ends: bool, mid_small_ok: bool) -> str:
    if core in PRESERVE_EXACT or core.lower() in PRESERVE_EXACT:
        return core
    if core in HOSTNAMES or core.lower() in HOSTNAMES:
        return core
    if core.startswith("native-gui"):
        return core
    if VERSION_TOKEN.match(core):
        return core
    if is_codey(core) and "-" not in core:
        return core
    if core.lower() in KNOWN:
        return KNOWN[core.lower()]
    if "/" in core and "-" not in core:
        parts = core.split("/")
        out = []
        for i, part in enumerate(parts):
            is_end = i == 0 or i == len(parts) - 1
            force_small = (not is_end) and part.lower() in SMALL
            out.append(title_atom(part, force_small))
        return "/".join(out)
    parts = core.split("-")
    if len(parts) == 1:
        force_small = (not is_major_for_ends) and mid_small_ok and parts[0].lower() in SMALL
        return title_atom(parts[0], force_small)
    out = []
    for i, part in enumerate(parts):
        is_end = i == 0 or i == len(parts) - 1
        force_small = (not is_end) and part.lower() in SMALL
        out.append(title_atom(part, force_small))
    return "-".join(out)


def title_plain_word(word: str, is_first: bool, is_last: bool, after_colon: bool) -> str:
    lead, core, trail = split_leading_trailing_punct(word)
    if not core:
        return word
    major = is_first or is_last or after_colon
    mid_small_ok = not major
    return lead + title_hyphenated(core, major, mid_small_ok) + trail


def split_outer_tokens(text: str) -> list[tuple[str, str]]:
    """Split into (kind, token) where kind is 'code', 'link', 'em', 'word', 'space'."""
    tokens: list[tuple[str, str]] = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == "`":
            j = text.find("`", i + 1)
            if j == -1:
                tokens.append(("word", text[i:]))
                break
            tokens.append(("code", text[i : j + 1]))
            i = j + 1
            continue
        if ch == "[":
            # [label](url) or [label][ref]
            close = text.find("]", i + 1)
            if close != -1 and close + 1 < n and text[close + 1] == "(":
                depth = 1
                k = close + 2
                while k < n and depth:
                    if text[k] == "(":
                        depth += 1
                    elif text[k] == ")":
                        depth -= 1
                    k += 1
                if depth == 0:
                    tokens.append(("link", text[i:k]))
                    i = k
                    continue
            if close != -1:
                tokens.append(("word", text[i : close + 1]))
                i = close + 1
                continue
        if ch in "*_":
            # **bold** or *em* or __bold__
            for wrap in ("**", "__", "*", "_"):
                if text.startswith(wrap, i):
                    j = text.find(wrap, i + len(wrap))
                    if j != -1:
                        tokens.append(("em", text[i : j + len(wrap)]))
                        i = j + len(wrap)
                        break
            else:
                tokens.append(("word", ch))
                i += 1
            continue
        if ch.isspace():
            j = i + 1
            while j < n and text[j].isspace():
                j += 1
            tokens.append(("space", text[i:j]))
            i = j
            continue
        j = i + 1
        while j < n and (not text[j].isspace()) and text[j] not in "`[":
            # don't swallow emphasis starters mid-word? usually attached punct
            j += 1
        tokens.append(("word", text[i:j]))
        i = j
    return tokens


def wordish_tokens(tokens: list[tuple[str, str]]) -> list[int]:
    """Indexes of tokens that count for first/last-word capitalization.

    Leading section numbers (``2.1``, ``10.20.``, ``A2.``, ``3)``) are skipped
    so the first content word stays capitalized. Mid-title tokens such as
    ``X11`` or ``F2`` still count, and are not treated as prefixes.
    """
    idxs = []
    for i, (kind, tok) in enumerate(tokens):
        if kind == "space":
            continue
        if not tok.strip() or not any(c.isalnum() for c in tok):
            continue
        if kind in {"word", "em", "link", "code"}:
            idxs.append(i)
    while idxs and tokens[idxs[0]][0] == "word" and is_section_prefix(tokens[idxs[0]][1]):
        idxs.pop(0)
    return idxs


def title_case_heading(text: str) -> str:
    tokens = split_outer_tokens(text)
    word_idxs = wordish_tokens(tokens)
    if not word_idxs:
        return text
    first_i, last_i = word_idxs[0], word_idxs[-1]
    after_colon = False
    out = []
    for i, (kind, tok) in enumerate(tokens):
        if kind == "space":
            out.append(tok)
            continue
        if kind == "code":
            out.append(tok)
            # colon after code still counts if the token includes it? no
            after_colon = False
            continue
        is_first = i == first_i
        is_last = i == last_i
        if kind == "link":
            # [label](url)
            rb = tok.find("](")
            if rb != -1:
                label = tok[1:rb]
                rest = tok[rb:]
                new_label = title_case_heading(label)
                out.append("[" + new_label + rest)
            else:
                out.append(tok)
            after_colon = tok.endswith(":")
            continue
        if kind == "em":
            for wrap in ("**", "__", "*", "_"):
                if tok.startswith(wrap) and tok.endswith(wrap) and len(tok) >= 2 * len(wrap):
                    inner = tok[len(wrap) : -len(wrap)]
                    out.append(wrap + title_case_heading(inner) + wrap)
                    break
            else:
                out.append(tok)
            after_colon = tok.endswith(":")
            continue
        # word: may include trailing punct
        # After colon: first word of the next phrase is major. If this token
        # itself starts after a previous colon.
        force_after = after_colon
        converted = title_plain_word(tok, is_first, is_last, force_after)
        out.append(converted)
        after_colon = tok.endswith(":") or tok.endswith(":") or re.search(r"[:]$", tok) is not None
        if tok.endswith((":", "—", "–")):
            after_colon = True
        elif any(tok.endswith(p) for p in (":",)):
            after_colon = True
        else:
            # colon inside? "Windows:" already handled by endswith
            after_colon = tok.endswith(":")
    return "".join(out)


def should_skip_heading(title: str, rel: str) -> bool:
    stripped = title.strip()
    if rel.endswith("CHANGELOG.md") or rel == "CHANGELOG.md":
        if VERSION_HEADING.match(stripped):
            return True
        if stripped in CHANGELOG_SECTIONS:
            return True
    if Path(rel).name.upper().startswith("LICENSE"):
        return True
    return False
