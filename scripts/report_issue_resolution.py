#!/usr/bin/env python3
"""Format or post a GitHub issue comment when a backlog item is resolved off ``main``.

When a backlog item linked to one or more GitHub issues is resolved on a branch
other than ``main``, this helper formats a consistent comment containing the
branch, commit, backlog ID, summary, and platform verification matrix, and
posts it via ``gh issue comment`` when ``--post`` is passed.

Usage::

    # Preview without posting (default):
    python scripts/report_issue_resolution.py --backlog-id B-1793 \\
        --platform Mock=runtime-verified --platform Win32=runtime-verified \\
        --platform GTK4="not run:Linux host required" --platform Cocoa=compile-only

    # Post comments to every GitHub issue linked to B-1793:
    python scripts/report_issue_resolution.py --backlog-id B-1793 --post \\
        --platform Mock=runtime-verified --platform Win32=runtime-verified

    # Explicit issue numbers (no backlog lookup needed):
    python scripts/report_issue_resolution.py --issue 95 --issue 96 --post \\
        --summary "Fixed scroll deltas and opt-in focus." \\
        --platform Win32=runtime-verified --platform Cocoa=compile-only

    # Offline fixtures:
    python scripts/report_issue_resolution.py --self-test
"""

from __future__ import annotations

import argparse
import io
import json
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Callable

sys.dont_write_bytecode = True

from check_backlog import extract_github_issues, split_row_cells, ROW_RE
from planning_dir import resolve_planning_dir

DEFAULT_PLATFORMS: tuple[str, ...] = ("Mock", "Win32", "GTK4", "Cocoa", "Web", "TUI")
VALID_PLATFORM_STATUSES: frozenset[str] = frozenset(
    {
        "runtime-verified",
        "verified",
        "compile-only",
        "not run",
        "hypothesis",
        "failed",
        "n/a",
    }
)


def detect_git_branch(cwd: Path | None = None) -> str:
    try:
        out = subprocess.check_output(
            ["git", "branch", "--show-current"],
            cwd=cwd,
            text=True,
            stderr=subprocess.DEVNULL,
        )
        branch = out.strip()
        return branch if branch else "DETACHED"
    except (OSError, subprocess.CalledProcessError):
        return ""


def detect_git_commit(cwd: Path | None = None) -> str:
    try:
        return subprocess.check_output(
            ["git", "rev-parse", "--short", "HEAD"],
            cwd=cwd,
            text=True,
            stderr=subprocess.DEVNULL,
        ).strip()
    except (OSError, subprocess.CalledProcessError):
        return ""


def parse_platform_entry(raw: str) -> tuple[str, str, str]:
    """Parse ``Platform=status[:notes]`` into ``(platform, status, notes)``."""
    if "=" not in raw:
        raise ValueError(
            f"invalid --platform value {raw!r}; expected Platform=status[:notes]"
        )
    platform, rest = raw.split("=", 1)
    platform = platform.strip()
    if not platform:
        raise ValueError(f"empty platform name in {raw!r}")
    if ":" in rest:
        status, notes = rest.split(":", 1)
    else:
        status, notes = rest, ""
    status = status.strip().lower()
    notes = notes.strip()
    if status not in VALID_PLATFORM_STATUSES:
        allowed = ", ".join(sorted(VALID_PLATFORM_STATUSES))
        raise ValueError(
            f"invalid platform status {status!r} for {platform}; expected one of: {allowed}"
        )
    return platform, status, notes


def lookup_backlog_row(planning_root: Path, backlog_id: str) -> dict | None:
    """Find ``backlog_id`` in ``backlog.md`` (or ``backlog-archive.md``)."""
    for filename in ("backlog.md", "backlog-archive.md"):
        path = planning_root / filename
        if not path.is_file():
            continue
        text = path.read_text(encoding="utf-8")
        for line in text.splitlines():
            match = ROW_RE.match(line)
            if not match or match.group(1) != backlog_id:
                continue
            cells = split_row_cells(line)
            if len(cells) != 8:
                return None
            return {
                "id": cells[0],
                "priority": cells[1],
                "item": cells[2],
                "source": cells[3],
                "status": cells[4],
                "claimed_by": cells[5],
                "plan": cells[6],
                "notes": cells[7],
                "github_issues": extract_github_issues(cells),
                "file": str(path),
            }
    return None


def build_platform_matrix(entries: list[tuple[str, str, str]]) -> list[tuple[str, str, str]]:
    """Merge user-supplied entries onto the canonical 6-platform order."""
    by_key: dict[str, tuple[str, str, str]] = {}
    order: list[str] = []
    for name in DEFAULT_PLATFORMS:
        key = name.lower()
        by_key[key] = (name, "not run", "")
        order.append(key)
    for platform, status, notes in entries:
        key = platform.lower()
        canonical = by_key[key][0] if key in by_key else platform
        if key not in by_key:
            order.append(key)
        by_key[key] = (canonical, status, notes)
    return [by_key[key] for key in order]


def format_resolution_comment(
    *,
    branch: str,
    commit: str,
    backlog_id: str | None,
    summary: str,
    platforms: list[tuple[str, str, str]],
) -> str:
    header_parts = [f"Resolved on `{branch}`"]
    if commit:
        header_parts.append(f"(commit `{commit}`)")
    if backlog_id:
        header_parts.append(f"— backlog `{backlog_id}`")
    lines = [" ".join(header_parts) + "."]
    if summary.strip():
        lines.extend(["", summary.strip()])
    lines.extend(
        [
            "",
            "### Platform Verification Matrix",
            "",
            "| Platform | Status | Notes |",
            "| --- | --- | --- |",
        ]
    )
    for name, status, notes in build_platform_matrix(platforms):
        safe_notes = notes.replace("|", "\\|") if notes else "—"
        lines.append(f"| {name} | `{status}` | {safe_notes} |")
    lines.append("")
    lines.append(
        "Leaving open until merged to `main` and any pending platform checks are complete."
    )
    return "\n".join(lines)


def post_comment(issue: int, body: str) -> str:
    out = subprocess.check_output(
        ["gh", "issue", "comment", str(issue), "--body", body],
        text=True,
    )
    return out.strip()


def run(
    argv: list[str] | None = None,
    *,
    comment_fn: Callable[[int, str], str] = post_comment,
    stdout=None,
    stderr=None,
) -> int:
    out_stream = sys.stdout if stdout is None else stdout
    err_stream = sys.stderr if stderr is None else stderr
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--backlog-id", help="Backlog row id (e.g. B-1793) to pull issue links from.")
    parser.add_argument(
        "--issue",
        type=int,
        action="append",
        default=[],
        help="GitHub issue number (repeatable). Merged with any links found in --backlog-id.",
    )
    parser.add_argument("--branch", help="Git branch name (defaults to current git branch).")
    parser.add_argument("--commit", help="Commit hash (defaults to git rev-parse --short HEAD).")
    parser.add_argument("--summary", help="One-line or short summary (defaults to row Notes/Result).")
    parser.add_argument(
        "--platform",
        action="append",
        default=[],
        help="Platform verification entry: Platform=status[:notes] (repeatable).",
    )
    parser.add_argument("--post", action="store_true", help="Post via `gh issue comment` (default is dry-run).")
    parser.add_argument(
        "--force-main",
        action="store_true",
        help="Allow posting even when the resolved branch is `main`.",
    )
    parser.add_argument("--no-prompt", action="store_true", help="Do not prompt for NATIVE_GUI_PLANNING_DIR.")
    parser.add_argument("--json", action="store_true", help="Emit machine-readable JSON output.")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()

    try:
        platform_entries = [parse_platform_entry(item) for item in args.platform]
    except ValueError as err:
        print(f"error: {err}", file=err_stream)
        return 2

    issues = set(args.issue)
    summary = args.summary or ""
    row = None
    if args.backlog_id:
        planning_root = resolve_planning_dir(prompt=not args.no_prompt, stderr=err_stream)
        row = lookup_backlog_row(planning_root, args.backlog_id)
        if row is None:
            print(
                f"error: backlog row {args.backlog_id} not found under {planning_root}",
                file=err_stream,
            )
            return 2
        issues.update(row["github_issues"])
        if not summary:
            summary = row["notes"] or row["item"]

    issue_list = sorted(i for i in issues if i > 0)
    if not issue_list:
        print("error: no GitHub issues specified or linked on the backlog row", file=err_stream)
        return 2

    branch = (args.branch if args.branch is not None else detect_git_branch()).strip()
    if not branch:
        print("error: could not determine git branch; pass --branch", file=err_stream)
        return 2
    commit = (args.commit if args.commit is not None else detect_git_commit()).strip()

    body = format_resolution_comment(
        branch=branch,
        commit=commit,
        backlog_id=args.backlog_id,
        summary=summary,
        platforms=platform_entries,
    )

    is_main = branch == "main"
    posted: list[dict[str, object]] = []
    skipped_reason = ""
    if args.post:
        if is_main and not args.force_main:
            skipped_reason = "branch is 'main'; non-main comment rule does not require posting (pass --force-main to override)"
        else:
            for issue in issue_list:
                try:
                    url = comment_fn(issue, body)
                except (OSError, subprocess.CalledProcessError) as err:
                    print(f"error: failed to post comment on issue #{issue}: {err}", file=err_stream)
                    return 1
                posted.append({"issue": issue, "url": url})

    result = {
        "backlog_id": args.backlog_id,
        "branch": branch,
        "commit": commit,
        "is_main": is_main,
        "issues": issue_list,
        "posted": posted,
        "skipped_reason": skipped_reason,
        "body": body,
    }
    if args.json:
        print(json.dumps(result, indent=2), file=out_stream)
    else:
        if posted:
            for item in posted:
                print(f"commented #{item['issue']}: {item['url']}", file=out_stream)
        elif skipped_reason:
            print(f"skipped: {skipped_reason}", file=out_stream)
        else:
            print(f"dry-run for issue(s) {', '.join(f'#{n}' for n in issue_list)}:\n", file=out_stream)
            print(body, file=out_stream)
    return 0


def self_test() -> int:
    # parse_platform_entry
    assert parse_platform_entry("Win32=runtime-verified:184 passed") == (
        "Win32",
        "runtime-verified",
        "184 passed",
    )
    assert parse_platform_entry("Cocoa=compile-only") == ("Cocoa", "compile-only", "")
    try:
        parse_platform_entry("Win32=maybe")
    except ValueError:
        pass
    else:
        raise AssertionError("invalid status must raise ValueError")

    # format_resolution_comment
    body = format_resolution_comment(
        branch="release/1.0.1",
        commit="abc1234",
        backlog_id="B-1793",
        summary="Wrapped labels stay unclipped.",
        platforms=[
            ("Win32", "runtime-verified", "184/0/0"),
            ("Cocoa", "compile-only", "aarch64-apple-darwin"),
        ],
    )
    assert "Resolved on `release/1.0.1` (commit `abc1234`) — backlog `B-1793`." in body
    assert "| Win32 | `runtime-verified` | 184/0/0 |" in body
    assert "| Cocoa | `compile-only` | aarch64-apple-darwin |" in body
    assert "| GTK4 | `not run` | — |" in body
    assert "| Mock | `not run` | — |" in body

    # End-to-end with temp backlog + fake commenter.
    with tempfile.TemporaryDirectory(prefix="report-issue-") as tmp:
        root = Path(tmp)
        (root / "backlog.md").write_text(
            "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |\n"
            "| --- | --- | --- | --- | --- | --- | --- | --- |\n"
            "| B-001 | P1 | Fix scroll | GH: #95, #96 | done | | plan | Fixed scroll delta |\n",
            encoding="utf-8",
        )
        old_env = sys.modules["os"].environ.get("NATIVE_GUI_PLANNING_DIR")
        sys.modules["os"].environ["NATIVE_GUI_PLANNING_DIR"] = str(root)
        try:
            calls: list[tuple[int, str]] = []

            def fake_post(issue: int, text: str) -> str:
                calls.append((issue, text))
                return f"https://github.com/example/repo/issues/{issue}#issuecomment-1"

            # Dry run never calls commenter.
            out = io.StringIO()
            rc = run(
                [
                    "--backlog-id", "B-001",
                    "--branch", "release/1.0.1",
                    "--commit", "deadbee",
                    "--platform", "Win32=runtime-verified:passed",
                    "--no-prompt",
                ],
                comment_fn=fake_post,
                stdout=out,
                stderr=io.StringIO(),
            )
            assert rc == 0 and not calls, (rc, calls)
            assert "dry-run for issue(s) #95, #96" in out.getvalue()

            # main branch skips posting unless --force-main.
            out = io.StringIO()
            rc = run(
                [
                    "--backlog-id", "B-001",
                    "--branch", "main",
                    "--commit", "deadbee",
                    "--post",
                    "--no-prompt",
                ],
                comment_fn=fake_post,
                stdout=out,
                stderr=io.StringIO(),
            )
            assert rc == 0 and not calls, (rc, calls)
            assert "branch is 'main'" in out.getvalue()

            # Non-main branch posts to every linked issue.
            out = io.StringIO()
            rc = run(
                [
                    "--backlog-id", "B-001",
                    "--branch", "release/1.0.1",
                    "--commit", "deadbee",
                    "--platform", "Win32=runtime-verified:passed",
                    "--post",
                    "--json",
                    "--no-prompt",
                ],
                comment_fn=fake_post,
                stdout=out,
                stderr=io.StringIO(),
            )
            assert rc == 0, rc
            assert [c[0] for c in calls] == [95, 96], calls
            payload = json.loads(out.getvalue())
            assert len(payload["posted"]) == 2
        finally:
            if old_env is None:
                sys.modules["os"].environ.pop("NATIVE_GUI_PLANNING_DIR", None)
            else:
                sys.modules["os"].environ["NATIVE_GUI_PLANNING_DIR"] = old_env

    print("report_issue_resolution self-test: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(run())
