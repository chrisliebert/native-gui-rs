"""Pydantic models returned by the server's tools (structured output).

Using explicit models keeps the generated JSON schema precise and lets MCP
clients reason about the shape of every response.
"""

from __future__ import annotations

from pydantic import BaseModel, Field


class FileContent(BaseModel):
    """Bounded text content of a file inside the sandbox."""

    path: str = Field(description="Absolute path that was read")
    encoding: str = Field(description="Text codec used to decode the bytes")
    size_bytes: int = Field(description="Size of the file on disk, in bytes")
    truncated: bool = Field(description="Whether the returned content was cut short")
    line_count: int = Field(description="Number of lines in the returned content")
    content: str = Field(description="The decoded (possibly truncated) text")


class DirectoryEntry(BaseModel):
    """A single entry produced by :func:`list_directory`."""

    name: str = Field(description="Base name of the entry")
    path: str = Field(description="Absolute path of the entry")
    kind: str = Field(description="One of: file, directory, symlink, other")
    size_bytes: int | None = Field(
        default=None, description="Size in bytes for files, otherwise null"
    )


class DirectoryListing(BaseModel):
    """The bounded result of listing a directory."""

    path: str = Field(description="Absolute path of the listed directory")
    recursive: bool = Field(description="Whether the walk was recursive")
    entries: list[DirectoryEntry] = Field(description="The returned entries")
    truncated: bool = Field(description="Whether entries were omitted by the cap")


class SearchMatch(BaseModel):
    """One line matching a search pattern."""

    path: str = Field(description="Absolute path of the matching file")
    line_number: int = Field(description="1-based line number of the match")
    line: str = Field(description="The matching line, trimmed and bounded")
    column: int = Field(description="1-based column where the match starts")


class SearchResult(BaseModel):
    """The bounded result of a text search."""

    pattern: str = Field(description="The pattern that was searched for")
    regex: bool = Field(description="Whether the pattern was a regular expression")
    ignore_case: bool = Field(description="Whether matching ignored case")
    matches: list[SearchMatch] = Field(description="The matches that were found")
    files_scanned: int = Field(description="Number of files actually read")
    truncated: bool = Field(description="Whether the match cap was reached")


class WordFrequency(BaseModel):
    """A word and how often it occurred."""

    word: str = Field(description="The (lower-cased) word")
    count: int = Field(description="Number of occurrences")


class TextAnalysis(BaseModel):
    """Descriptive statistics about a block of text."""

    characters: int = Field(description="Total characters, including whitespace")
    characters_no_whitespace: int = Field(description="Characters excluding whitespace")
    words: int = Field(description="Number of word tokens")
    unique_words: int = Field(description="Number of distinct word tokens")
    lines: int = Field(description="Number of lines")
    non_empty_lines: int = Field(description="Number of non-blank lines")
    sentences: int = Field(description="Approximate sentence count")
    average_word_length: float = Field(description="Mean word length in characters")
    top_words: list[WordFrequency] = Field(
        description="Most frequent words, descending"
    )


class SystemInfo(BaseModel):
    """Basic facts about the host running the server."""

    hostname: str = Field(description="Network host name")
    platform: str = Field(description="Operating system family, e.g. Windows")
    platform_release: str = Field(description="OS release string")
    architecture: str = Field(description="Machine architecture, e.g. ARM64")
    python_version: str = Field(description="Running CPython version")
    cpu_count: int = Field(description="Logical CPU count")
    working_directory: str = Field(description="Process working directory")


class ExpressionResult(BaseModel):
    """A safely evaluated arithmetic expression."""

    expression: str = Field(description="The expression as supplied")
    result: float = Field(description="The numeric result")
    formatted: str = Field(description="Human-friendly rendering of the result")
