#!/usr/bin/env python3
"""Custom-agent and instruction lint (B-852).

VS Code loads three customization surfaces that no checker watched: custom
agents (`.github/agents/*.agent.md`), the always-on workspace instructions
(`AGENTS.md`), and file-scoped instructions
(`.github/instructions/*.instructions.md`). The agent-customization guidance
calls out two silent-failure modes — missing/blank `description` and tabs in
frontmatter — plus the trap that `description` is the discovery surface.

Errors fail the run:

- agents: leading YAML frontmatter, non-empty `description`, no tabs in the
  frontmatter, unique agent names, a parseable `tools` list.
- instructions: no tabs outside fenced code, no absolute ``file:///`` links,
  and at least one ``##`` heading for ``AGENTS.md``.

Warnings are reported but do not fail: unknown tool tokens (not a built-in
alias, an MCP ``<server>/*`` pattern, or an extension tool id), instruction
files above the context budget, and verbatim duplicate bullets.

Usage::

    python scripts/check_agent_customization.py
    python scripts/check_agent_customization.py --self-test
    python scripts/check_agent_customization.py --json

Exit codes: 0 clean (warnings allowed), 1 issues found, 2 usage or I/O error.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
from pathlib import Path

AGENTS_DIR = Path(".github") / "agents"
INSTRUCTIONS_DIR = Path(".github") / "instructions"
AGENTS_MD = Path("AGENTS.md")
MCP_JSON = Path(".vscode") / "mcp.json"

# Built-in tool aliases (agent-customization reference) plus the editor tool
# ids this workspace already uses.
TOOL_ALIASES = frozenset(
    {"execute", "read", "edit", "search", "agent", "web", "todo", "vscode", "browser"}
)
MCP_TOOL = re.compile(r"^[A-Za-z0-9_.\-]+/\*$")
ABSOLUTE_LINK = re.compile(r"file:///")

# Context budget for an always-on instruction file.
MAX_INSTRUCTION_LINES = 150
# Only bullets at least this long are compared for duplication.
DUP_BULLET_MIN_LEN = 30


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def leading_frontmatter(text: str) -> tuple[list[str] | None, str | None]:
    """Return ``(frontmatter_lines, error)``; ``None`` lines means no block."""
    lines = text.splitlines()
    if not lines or lines[0].strip() != "---":
        return None, "missing leading YAML frontmatter (--- block)"
    for index, line in enumerate(lines[1:], start=1):
        if line.strip() == "---":
            return lines[1:index], None
    return None, "unterminated YAML frontmatter (no closing ---)"


def frontmatter_values(block: list[str]) -> dict[str, str]:
    values: dict[str, str] = {}
    for line in block:
        stripped = line.strip()
        if not stripped or stripped.startswith("#") or stripped.startswith("-"):
            continue
        key, sep, value = stripped.partition(":")
        if sep:
            values[key.strip()] = value.strip().strip("'\"")
    return values


def tool_tokens(block: list[str]) -> tuple[list[str], str | None]:
    """Parse a ``tools`` entry (inline bracket list or block list)."""
    for index, line in enumerate(block):
        stripped = line.strip()
        if not stripped.startswith("tools:"):
            continue
        inline = stripped[len("tools:") :].strip()
        if inline.startswith("["):
            if not inline.endswith("]"):
                return [], "malformed 'tools' value: unclosed ["
            return _split_tokens(inline[1:-1]), None
        if inline:
            return [], f"malformed 'tools' value: {inline!r} (expected a bracketed list)"
        tokens: list[str] = []
        for follow in block[index + 1 :]:
            item = follow.strip()
            if item.startswith("- "):
                tokens.append(item[2:].strip().strip("'\""))
            elif item:
                break
        return tokens, (None if tokens else "malformed 'tools' value: empty")
    return [], None


def _split_tokens(body: str) -> list[str]:
    return [token.strip().strip("'\"") for token in body.split(",") if token.strip()]


def strip_code(text: str) -> str:
    """Remove fenced blocks and inline code spans.

    Documentation that *mentions* a pattern in backticks must not be mistaken
    for the pattern itself (AGENTS.md documents the ``file:`` URL rule).
    """
    out: list[str] = []
    in_fence = False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue
        out.append(re.sub(r"`+[^`]*`+", "", line))
    return "\n".join(out)


def agent_issues(path: Path) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    warnings: list[str] = []
    label = path.as_posix()
    text = path.read_text(encoding="utf-8")
    block, error = leading_frontmatter(text)
    if error is not None:
        return [f"{label}: {error}"], warnings

    assert block is not None
    for line in block:
        if "\t" in line:
            errors.append(f"{label}: tab character in frontmatter (use spaces)")
            break
    values = frontmatter_values(block)
    if not values.get("description"):
        errors.append(f"{label}: frontmatter is missing a non-empty 'description'")

    tokens, tool_error = tool_tokens(block)
    if tool_error:
        errors.append(f"{label}: {tool_error}")
    for token in tokens:
        if token in TOOL_ALIASES or MCP_TOOL.match(token) or "/" in token or "." in token:
            continue
        warnings.append(f"{label}: unrecognized tool token {token!r}")
    return errors, warnings


def agent_name(path: Path, text: str) -> str:
    block, _ = leading_frontmatter(text)
    if block:
        name = frontmatter_values(block).get("name")
        if name:
            return name
    return path.name[: -len(".agent.md")]


def instruction_issues(path: Path) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    warnings: list[str] = []
    label = path.as_posix()
    text = path.read_text(encoding="utf-8")
    lines = text.splitlines()

    if ABSOLUTE_LINK.search(strip_code(text)):
        errors.append(f"{label}: absolute file:/// link (use a repo-relative link)")

    if path.name == AGENTS_MD.name and not any(line.startswith("## ") for line in lines):
        errors.append(f"{label}: no '## ' section heading found")

    in_fence = False
    for line in lines:
        if line.lstrip().startswith("```"):
            in_fence = not in_fence
            continue
        if not in_fence and "\t" in line:
            warnings.append(f"{label}: tab character outside code fences")
            break

    if len(lines) > MAX_INSTRUCTION_LINES:
        warnings.append(
            f"{label}: {len(lines)} lines exceeds the {MAX_INSTRUCTION_LINES}-line context budget"
        )

    seen: dict[str, int] = {}
    for line in lines:
        stripped = line.strip()
        if stripped.startswith(("- ", "* ")) and len(stripped) >= DUP_BULLET_MIN_LEN:
            seen[stripped] = seen.get(stripped, 0) + 1
    for bullet, count in seen.items():
        if count > 1:
            warnings.append(f"{label}: duplicated bullet x{count}: {bullet[:60]!r}")
    return errors, warnings


def mcp_issues(path: Path) -> tuple[list[str], list[str]]:
    """Validate that .vscode/mcp.json is portable across all platforms and hosts."""
    errors: list[str] = []
    warnings: list[str] = []
    label = path.as_posix()
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
    except Exception as exc:
        return [f"{label}: malformed JSON: {exc}"], warnings

    servers = data.get("servers")
    if not isinstance(servers, dict) or not servers:
        return [f"{label}: missing or empty 'servers' dictionary"], warnings

    for name, cfg in servers.items():
        if not isinstance(cfg, dict):
            errors.append(f"{label}: server {name!r} configuration is not an object")
            continue
        cmd = cfg.get("command")
        if not isinstance(cmd, str) or not cmd.strip():
            errors.append(f"{label}: server {name!r} missing valid string 'command'")
            continue

        # Reject host-specific Windows drive letters (e.g. C:/...)
        if len(cmd) > 1 and cmd[1] == ":" and cmd[0].isalpha():
            errors.append(
                f"{label}: server {name!r} has hardcoded Windows drive path {cmd!r} "
                "(use portable bare executable name resolved through PATH)"
            )

        # Reject hardcoded user home directories (/home/..., /Users/..., \\Users\\...)
        if cmd.startswith(("/home/", "/Users/")) or "\\Users\\" in cmd or "/Users/" in cmd:
            errors.append(
                f"{label}: server {name!r} has hardcoded user home directory {cmd!r} "
                "(use portable bare executable name resolved through PATH)"
            )

        # Reject hardcoded .exe extension in command for cross-platform portability
        if cmd.lower().endswith(".exe"):
            errors.append(
                f"{label}: server {name!r} has hardcoded '.exe' extension {cmd!r} "
                "(use bare executable name without .exe)"
            )

        # Reject unexpanded ${userHome}
        if "${userHome}" in cmd:
            errors.append(
                f"{label}: server {name!r} uses ${{userHome}} in command {cmd!r} "
                "(unsupported by editor process spawner on Windows)"
            )

    return errors, warnings


def collect_issues(root: Path) -> tuple[list[str], list[str]]:
    errors: list[str] = []
    warnings: list[str] = []

    agents_dir = root / AGENTS_DIR
    if agents_dir.is_dir():
        names: dict[str, str] = {}
        for path in sorted(agents_dir.glob("*.agent.md")):
            file_errors, file_warnings = agent_issues(path)
            errors.extend(file_errors)
            warnings.extend(file_warnings)
            name = agent_name(path, path.read_text(encoding="utf-8"))
            if name in names:
                errors.append(
                    f"{path.as_posix()}: duplicate agent name {name!r} "
                    f"(also {names[name]})"
                )
            else:
                names[name] = path.as_posix()

    instructions = [root / AGENTS_MD]
    if (root / INSTRUCTIONS_DIR).is_dir():
        instructions.extend(sorted((root / INSTRUCTIONS_DIR).glob("*.instructions.md")))
    for path in instructions:
        if not path.is_file():
            warnings.append(f"{path.as_posix()}: instruction file not found")
            continue
        file_errors, file_warnings = instruction_issues(path)
        errors.extend(file_errors)
        warnings.extend(file_warnings)

    mcp_file = root / MCP_JSON
    if mcp_file.is_file():
        file_errors, file_warnings = mcp_issues(mcp_file)
        errors.extend(file_errors)
        warnings.extend(file_warnings)

    return errors, warnings


GOOD_AGENT = """\
---
name: "Demo Agent"
description: "Use when demonstrating the customization lint."
tools: [read, search, 'demo-server/*']
---
Body.
"""

BAD_AGENT = "---\nname: 'Demo'\ndescription:\ntools: read, search\n---\nBody.\n"

GOOD_AGENTS_MD = "# Agents\n\n## Build\n\n- A bullet long enough to be counted once.\n"


def self_test() -> int:
    with tempfile.TemporaryDirectory(prefix="agent-lint-") as tmp:
        root = Path(tmp)
        agents = root / AGENTS_DIR
        agents.mkdir(parents=True)
        (agents / "demo.agent.md").write_text(GOOD_AGENT, encoding="utf-8")
        (root / AGENTS_MD).write_text(GOOD_AGENTS_MD, encoding="utf-8")
        errors, warnings = collect_issues(root)
        if errors or warnings:
            print(f"self-test failed: clean fixture reported {errors} {warnings}", file=sys.stderr)
            return 1

        # Blank description, malformed tools, absolute link, duplicate name, non-portable MCP.
        (agents / "bad.agent.md").write_text(BAD_AGENT, encoding="utf-8")
        (agents / "dup.agent.md").write_text(GOOD_AGENT, encoding="utf-8")
        (root / AGENTS_MD).write_text(
            "# Agents\n\n- [x](file:///Users/someone/repo/README.md)\n", encoding="utf-8"
        )
        vscode_dir = root / ".vscode"
        vscode_dir.mkdir(parents=True, exist_ok=True)
        (vscode_dir / "mcp.json").write_text(
            json.dumps({"servers": {"test": {"command": "C:/Users/cbert/.cargo/bin/test.exe"}}}),
            encoding="utf-8",
        )
        errors, warnings = collect_issues(root)
        joined = " | ".join(errors)
        for expected in ("description", "malformed 'tools'", "file:///", "duplicate agent name", "hardcoded Windows drive path"):
            if expected not in joined:
                print(f"self-test failed: {expected!r} not detected in {errors}", file=sys.stderr)
                return 1
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo-root", type=Path, default=None)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    root = (args.repo_root or repo_root()).resolve()
    if not root.is_dir():
        print(f"repo root not found: {root}", file=sys.stderr)
        return 2

    errors, warnings = collect_issues(root)
    if args.json:
        print(json.dumps({"repo_root": str(root), "errors": errors, "warnings": warnings}, indent=2))
    else:
        for warning in warnings:
            print(f"  warn: {warning}")
        for error in errors:
            print(f"  error: {error}")
    print(
        f"customization lint: {len(errors)} error(s), {len(warnings)} warning(s)"
    )
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
