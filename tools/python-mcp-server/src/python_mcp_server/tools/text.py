"""Pure-text analysis tools that operate on text supplied by the caller."""

from __future__ import annotations

import re
from collections import Counter
from typing import TYPE_CHECKING

from python_mcp_server.models import TextAnalysis, WordFrequency

if TYPE_CHECKING:  # pragma: no cover - typing only
    from mcp.server.fastmcp import FastMCP

_WORD_RE = re.compile(r"\w[\w'-]*", re.UNICODE)
_SENTENCE_RE = re.compile(r"[.!?\u2026]+")


def analyze_text(text: str, top_n: int = 10) -> TextAnalysis:
    """Summarise a block of text with counts and the most frequent words.

    Args:
        text: The text to analyse. It does not need to be a file — pass any
            string, for example the output of ``read_text_file``.
        top_n: How many of the most frequent words to return (0 disables the
            frequency list).

    Returns:
        A ``TextAnalysis`` with character, word, line, and sentence counts and
        the ``top_n`` most common words.

    Raises:
        ValueError: if ``top_n`` is negative.
    """
    if top_n < 0:
        raise ValueError("top_n must not be negative")

    words = _WORD_RE.findall(text.lower())
    lines = text.splitlines()
    sentences = sum(1 for chunk in _SENTENCE_RE.split(text) if chunk.strip())
    average = (sum(len(word) for word in words) / len(words)) if words else 0.0

    top_words = [
        WordFrequency(word=word, count=count)
        for word, count in Counter(words).most_common(top_n)
    ]
    return TextAnalysis(
        characters=len(text),
        characters_no_whitespace=sum(1 for char in text if not char.isspace()),
        words=len(words),
        unique_words=len(set(words)),
        lines=len(lines),
        non_empty_lines=sum(1 for line in lines if line.strip()),
        sentences=sentences,
        average_word_length=round(average, 2),
        top_words=top_words,
    )


def register(mcp: FastMCP) -> None:
    """Attach the text-analysis tools to *mcp*."""
    mcp.tool()(analyze_text)
