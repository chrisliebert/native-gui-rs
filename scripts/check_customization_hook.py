#!/usr/bin/env python3
"""PostToolUse hook: lint agent-customization files after a tool edits one.

Wired by ``.github/hooks/customization-lint.json`` (B-854). The VS Code *Local*
hook format has **no matcher property** -- every command registered for an event
runs on every occurrence -- so the filter has to live inside the script. The
harness passes the event as JSON on stdin:

    { "tool_name": ..., "tool_input": {...}, "tool_use_id": ...,
      "hook_event_name": "PostToolUse", "timestamp": ..., "cwd": ..., ... }

Reference: https://code.visualstudio.com/docs/agents/reference/hooks-reference

Contract this script implements:

* **Fail open.** Any unreadable, missing or unexpected payload exits 0 without
  running anything. A broken hook must never wedge an agent session.
* **Always exit 0.** The reference maps exit 2 to a blocking error and any other
  non-zero value to a per-call warning; neither is appropriate for a lint that
  the agent can simply fix. Failures are reported through ``systemMessage`` on
  stdout instead, which the harness surfaces without changing the event
  decision.
* **Cheap when irrelevant.** The common case (a tool call that did not touch a
  customization file) does no subprocess work at all.

Usage:
    python scripts/check_customization_hook.py            # hook entry point
    python scripts/check_customization_hook.py --self-test
"""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent

#: Directories whose contents are customization surfaces.
SKILL_PREFIXES = (".agents/skills/", ".github/skills/")
AGENT_PREFIXES = (".github/agents/", ".github/instructions/")
#: Individual files that are customization surfaces.
EXACT_PATHS = (
    "AGENTS.md",
    ".github/copilot-instructions.md",
    "docs/guides/agent-verification-contract.md",
)
#: File-name suffixes that identify a customization file anywhere in the tree.
NAME_SUFFIXES = (".agent.md", ".instructions.md", ".prompt.md")
#: Linters to run once a customization file is known to have been touched.
LINTERS = (
    "scripts/check_skill_parity.py",
    "scripts/check_agent_customization.py",
    "scripts/check_agent_guidance.py",
)


def normalize(candidate: str) -> str:
    """Return a repo-relative, forward-slashed form of a path-like string."""
    text = candidate.strip().replace("\\", "/")
    while text.startswith("./"):
        text = text[2:]
    return text


def is_customization_path(candidate: str) -> bool:
    """True when ``candidate`` names a customization file or lives in one."""
    path = normalize(candidate)
    if not path:
        return False
    if path in EXACT_PATHS:
        return True
    if path.startswith(SKILL_PREFIXES) or path.startswith(AGENT_PREFIXES):
        return True
    if path.endswith(NAME_SUFFIXES):
        return True
    return path == "SKILL.md" or path.endswith("/SKILL.md")


def _collect_strings(value: object, out: list[str]) -> None:
    if isinstance(value, str):
        out.append(value)
    elif isinstance(value, dict):
        for item in value.values():
            _collect_strings(item, out)
    elif isinstance(value, (list, tuple)):
        for item in value:
            _collect_strings(item, out)


def touched_customizations(payload: dict) -> list[str]:
    """Repo-relative customization paths named by the tool's arguments.

    Only ``tool_input`` is inspected: ``tool_response`` often carries whole file
    bodies, and matching a customization path inside file *content* would fire
    the linters for unrelated edits.
    """
    values: list[str] = []
    _collect_strings(payload.get("tool_input"), values)
    return sorted({normalize(value) for value in values if is_customization_path(value)})


def run_linters() -> list[str]:
    """Run each linter; return a one-line summary per failure."""
    failures: list[str] = []
    for relative in LINTERS:
        script = REPO_ROOT / relative
        if not script.is_file():
            continue
        try:
            proc = subprocess.run(
                [sys.executable, str(script)],
                cwd=str(REPO_ROOT),
                capture_output=True,
                text=True,
                timeout=25,
            )
        except (OSError, subprocess.SubprocessError) as error:  # pragma: no cover
            failures.append(f"{relative}: {error}")
            continue
        if proc.returncode != 0:
            lines = [line.strip() for line in (proc.stdout + proc.stderr).splitlines()]
            detail = next((line for line in lines if line), "failed")
            failures.append(f"{relative}: {detail}")
    return failures


def self_test() -> int:
    problems: list[str] = []

    def expect(condition: bool, message: str) -> None:
        if not condition:
            problems.append(message)

    # The filter must recognise every customization surface.
    expect(is_customization_path("AGENTS.md"), "AGENTS.md not matched")
    expect(is_customization_path(".github/copilot-instructions.md"), "copilot-instructions not matched")
    expect(
        is_customization_path("docs/guides/agent-verification-contract.md"),
        "verification contract not matched",
    )
    expect(is_customization_path(".agents/skills/add-widget/SKILL.md"), "agents skill not matched")
    expect(is_customization_path(".github\\skills\\dev-cycle\\SKILL.md"), "windows path not matched")
    expect(is_customization_path("./.github/agents/backlog-dev.agent.md"), "agent file not matched")
    expect(is_customization_path(".github/instructions/rust.instructions.md"), "instructions not matched")
    expect(is_customization_path("docs/style.prompt.md"), "prompt file not matched")

    # ... and must leave ordinary source and doc edits alone.
    for ordinary in (
        "crates/native-gui-core/src/ui.rs",
        "docs/backlog.md",
        "scripts/check_content_shrink.py",
        "docs/README.md",
        "NOTSKILL.md",
        "book/part-1-foundations/ch-05-widget-model.md",
    ):
        expect(not is_customization_path(ordinary), f"{ordinary} matched but should not")

    # Payload extraction walks nested tool arguments and normalises separators.
    payload = {
        "tool_name": "editFiles",
        "tool_input": {
            "files": [{"path": ".agents/skills/dev-cycle/SKILL.md"}],
            "explanation": "tweak the cycle",
        },
    }
    expect(
        touched_customizations(payload) == [".agents/skills/dev-cycle/SKILL.md"],
        "nested tool_input was not extracted",
    )
    expect(
        touched_customizations({"tool_name": "runInTerminal", "tool_input": {"command": "cargo test"}}) == [],
        "an unrelated tool call was treated as a customization edit",
    )
    expect(
        touched_customizations({"tool_input": {"content": "see AGENTS.md for details"}}) == [],
        "content text was matched as a path",
    )

    if problems:
        print("customization_hook self-test: FAIL")
        for problem in problems:
            print(f"  - {problem}")
        return 1
    print("customization_hook self-test: OK")
    return 0


def main(argv: list[str]) -> int:
    if "--self-test" in argv:
        return self_test()

    try:
        raw = sys.stdin.read()
    except (OSError, UnicodeDecodeError):
        return 0
    if not raw.strip():
        return 0

    try:
        payload = json.loads(raw)
    except json.JSONDecodeError:
        return 0
    if not isinstance(payload, dict):
        return 0

    touched = touched_customizations(payload)
    if not touched:
        return 0

    failures = run_linters()
    if failures:
        summary = "; ".join(failures)[:400]
        print(
            json.dumps(
                {
                    "systemMessage": (
                        "Customization lint failed after editing "
                        + ", ".join(touched[:3])
                        + " - "
                        + summary
                    )
                }
            )
        )
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
