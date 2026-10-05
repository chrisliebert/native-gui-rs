#!/usr/bin/env python3
"""Content-mass shrink guard (backlog B-888).

Detects in-place gutting: a commit that removes most of a tracked text file's
lines without deleting the file, renaming it, or hand-writing a comparable
replacement in the same commit.

Why this exists
---------------
``scripts/check_corruption.py`` scans for literal placeholder idioms ("full
original content preserved here", an ellipsis-only ``// ...`` comment, ...).
Commit ``9c14dea`` destroyed the entire WYSIWYG builder application and two of
its examples while using none of those idioms -- the replacements read as
ordinary refactor prose -- so the signature guard reported "OK" on a tree whose
application code had been deleted.  Content *mass* is the signal an adversary
cannot counterfeit by choosing better words.

Heuristic
---------
For every entry in a commit's ``--numstat`` table, a file is flagged when all of
these hold:

* it deleted at least ``--min-deleted`` lines (default 30),
* it deleted more than ``--ratio`` times as many lines as it added
  (default 2.0, i.e. deletions dwarf the replacement),
* the entry is not a rename or copy (numstat ``old => new`` forms),
* the path still exists in that commit's tree (a deletion is a deliberate act
  recorded as a whole-file removal, not gutting).

Findings in commits listed in ``scripts/content-shrink-allowlist.txt`` are
reported as ``known`` and do not fail the run -- that file records incidents
that were already triaged and repaired, so the guard keeps failing on *new*
damage instead of on history.

Usage / exit codes
------------------
``python scripts/check_content_shrink.py``                     newest commit only
``python scripts/check_content_shrink.py --scan-last 40``      sweep a range
``python scripts/check_content_shrink.py --repo PATH``         alternate repo
``python scripts/check_content_shrink.py --self-test``         fixtures in a temp repo

Exit 0 when clean or when only allow-listed incidents are found; exit 1 on an
unrecognised finding.  Read-only: it never writes to the repository.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

RECORD = "\x1e"
FIELD = "\x1f"
DEFAULT_RATIO = 2.0
DEFAULT_MIN_DELETED = 30
ALLOWLIST_NAME = "content-shrink-allowlist.txt"
PATH_ALLOWLIST_NAME = "worktree-shrink-allowlist.txt"
WORKTREE = "worktree"


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def git(repo: Path, *args: str) -> str:
    result = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"git {' '.join(args)} failed ({result.returncode}): {result.stderr.strip()}"
        )
    return result.stdout


def parse_log(out: str) -> list[dict]:
    """Parse ``git log --numstat`` output produced with the RECORD/FIELD format."""
    commits: list[dict] = []
    current: dict | None = None
    # Split on "\n" only: str.splitlines() also breaks on \x1c-\x1e, which are
    # the record/field separators this module relies on.
    for line in out.split("\n"):
        if line.startswith(RECORD):
            header = line[1:].split(FIELD)
            sha, date, subject = (header + ["", "", ""])[:3]
            current = {"sha": sha, "date": date, "subject": subject, "files": []}
            commits.append(current)
            continue
        if current is None or not line.strip():
            continue
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        added, deleted, path = parts
        if added == "-" or deleted == "-":
            continue  # binary
        current["files"].append(
            {"added": int(added), "deleted": int(deleted), "path": path}
        )
    return commits


def load_allowlist(repo: Path) -> list[tuple[str, str | None, str]]:
    """Map commit sha (and optional path) -> reason for incidents already triaged.

    Supports path-scoped entries: `<commit-sha> <path> <reason>` (B-901)
    as well as legacy commit-wide entries: `<commit-sha> <reason>`.
    """
    path = repo / "scripts" / ALLOWLIST_NAME
    allowed: list[tuple[str, str | None, str]] = []
    if not path.is_file():
        return allowed
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = line.split(None, 2)
        if len(parts) == 3:
            sha, target_path, reason = parts
            norm_target = target_path.replace("\\", "/").strip("/")
            if "/" in norm_target or "." in norm_target:
                allowed.append((sha.lower(), norm_target, reason.strip()))
                continue
        sha, _, reason = line.partition(" ")
        allowed.append((sha.lower(), None, reason.strip()))
    return allowed


def path_exists_in_commit(repo: Path, sha: str, path: str) -> bool:
    result = subprocess.run(
        ["git", "-C", str(repo), "cat-file", "-e", f"{sha}:{path}"],
        capture_output=True,
        text=True,
        check=False,
    )
    return result.returncode == 0


def is_allowlisted(
    sha: str, path: str, allowlist: list[tuple[str, str | None, str]]
) -> bool:
    """Allowlist entries may be abbreviated commit shas (at least 7 characters).

    If path is specified in the allowlist entry, it must match the finding's path.
    If path is None in the allowlist entry (legacy commit-wide entry), any path
    in that commit matches.
    Shorter prefixes (< 7 chars) are ignored rather than honoured: a two-character
    prefix would silently suppress unrelated commits.
    """
    lowered = sha.lower()
    norm_path = path.replace("\\", "/").strip("/")
    for prefix, allowed_path, _reason in allowlist:
        if len(prefix) >= 7 and lowered.startswith(prefix):
            if allowed_path is None or norm_path == allowed_path:
                return True
    return False


def load_path_allowlist(repo: Path) -> set[str]:
    """Paths whose working-tree shrinkage has already been reviewed.

    The archive tool legitimately shrinks `docs/backlog.md` by more than half, so
    the working-tree rule needs its own list: the commit list cannot help there,
    because no commit is involved.
    """
    path = repo / "scripts" / PATH_ALLOWLIST_NAME
    allowed: set[str] = set()
    if not path.is_file():
        return allowed
    for raw in path.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        allowed.add(line.split(" ")[0])
    return allowed


def worktree_findings(
    repo: Path,
    ratio: float = DEFAULT_RATIO,
    min_deleted: int = DEFAULT_MIN_DELETED,
) -> list[dict]:
    """Files that lost most of their content in the working tree or the index.

    Damage is not always committed. On 2026-10-05 `docs/backlog.md` lost 33 rows
    and `CHANGELOG.md` fell from 876 lines to 20 without either guard noticing,
    because both only looked at commits. One `git diff --numstat HEAD` gives the
    same added/deleted signal for uncommitted work.
    """
    out = git(repo, "diff", "--numstat", "HEAD", "--")
    allowed = load_path_allowlist(repo)
    findings: list[dict] = []
    for line in out.split("\n"):
        parts = line.split("\t")
        if len(parts) != 3:
            continue
        added, deleted, path = parts
        if added == "-" or deleted == "-":
            continue
        if " => " in path or "{" in path or path in allowed:
            continue
        if int(deleted) < min_deleted or int(deleted) <= ratio * int(added):
            continue
        if not (repo / path).is_file():
            continue
        findings.append(
            {
                "sha": WORKTREE,
                "date": "uncommitted",
                "subject": "working tree (or index) versus HEAD",
                "path": path,
                "added": int(added),
                "deleted": int(deleted),
                "known": False,
            }
        )
    return findings


def find_findings(
    repo: Path,
    scan_last: int,
    ratio: float = DEFAULT_RATIO,
    min_deleted: int = DEFAULT_MIN_DELETED,
) -> tuple[list[dict], list[tuple[str, str | None, str]], int]:
    """Return (findings, allowlist, commits_examined).

    A zero commit count means the history is shallow (a depth-1 clone of a
    synthetic merge commit), in which case the guard cannot see anything and
    the caller should say so rather than report a vacuous pass.
    """
    out = git(
        repo,
        "log",
        f"--numstat",
        f"--max-count={scan_last}",
        "--no-merges",
        f"--format={RECORD}%H{FIELD}%ad{FIELD}%s",
        "--date=short",
    )
    allowlist = load_allowlist(repo)
    commits = parse_log(out)
    findings: list[dict] = []
    for commit in commits:
        candidates = [
            entry
            for entry in commit["files"]
            if " => " not in entry["path"]
            and "{" not in entry["path"]
            and entry["deleted"] >= min_deleted
            and entry["deleted"] > ratio * entry["added"]
        ]
        if not candidates:
            continue
        # A legitimate move deletes from one file and creates another, so look
        # for move targets once per commit, and only when it has candidates.
        move_targets = [
            other
            for other in commit["files"]
            if other["added"] > 0
            and " => " not in other["path"]
            and "{" not in other["path"]
            and not path_exists_in_commit(repo, f"{commit['sha']}~1", other["path"])
        ]
        for entry in candidates:
            if not path_exists_in_commit(repo, commit["sha"], entry["path"]):
                continue  # whole-file deletion, not in-place gutting
            if any(
                target["path"] != entry["path"]
                and Path(target["path"]).suffix == Path(entry["path"]).suffix
                and target["added"] >= entry["deleted"] / 2
                for target in move_targets
            ):
                continue  # the content moved into a file this commit created
            findings.append(
                {
                    "sha": commit["sha"],
                    "date": commit["date"],
                    "subject": commit["subject"],
                    "path": entry["path"],
                    "added": entry["added"],
                    "deleted": entry["deleted"],
                    "known": is_allowlisted(commit["sha"], entry["path"], allowlist),
                }
            )
    return findings, allowlist, len(commits)


def run_self_test() -> int:
    """Fixture: a gutted file is flagged, a normal edit and a deletion are not."""
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        git(repo, "init", "--quiet")
        git(repo, "config", "user.email", "t@example.invalid")
        git(repo, "config", "user.name", "Self Test")
        git(repo, "config", "core.autocrlf", "false")

        (repo / "gutted.rs").write_text(
            "".join(f"fn f{i}() {{ /* body */ }}\n" for i in range(120)),
            encoding="utf-8",
        )
        (repo / "edited.rs").write_text(
            "".join(f"fn g{i}() {{ /* body */ }}\n" for i in range(50)),
            encoding="utf-8",
        )
        (repo / "removed.rs").write_text("".join("x\n" for _ in range(40)), encoding="utf-8")
        git(repo, "add", "-A")
        git(repo, "commit", "--quiet", "-m", "seed")

        (repo / "gutted.rs").write_text("// replaced by a tidy summary\n", encoding="utf-8")
        (repo / "edited.rs").write_text(
            "".join(f"fn g{i}() {{ /* body */ }}\n" for i in range(50)) + "fn extra() {}\n",
            encoding="utf-8",
        )
        (repo / "removed.rs").unlink()
        git(repo, "add", "-A")
        git(repo, "commit", "--quiet", "-m", "suspicious")

        findings, _allow, _scanned = find_findings(repo, scan_last=1)
        flagged = {finding["path"] for finding in findings}
        problems: list[str] = []
        if flagged != {"gutted.rs"}:
            problems.append(f"expected only gutted.rs to be flagged, got {sorted(flagged)}")

        # A rename must not be flagged.
        git(repo, "mv", "edited.rs", "renamed.rs")
        git(repo, "commit", "--quiet", "-m", "rename")
        renamed_findings, _allow, _scanned = find_findings(repo, scan_last=1)
        if renamed_findings:
            problems.append("rename was flagged as a shrink")

        # A too-short allowlist prefix must not suppress a real finding.
        (repo / "scripts").mkdir(exist_ok=True)
        (repo / "scripts" / ALLOWLIST_NAME).write_text(
            "ab  prefix too short to be honoured\n", encoding="utf-8"
        )
        still_flagged, _allow, _scanned = find_findings(repo, scan_last=2)
        if {finding["path"] for finding in still_flagged} != {"gutted.rs"}:
            problems.append("a short allowlist prefix suppressed a real finding")
        (repo / "scripts" / ALLOWLIST_NAME).unlink()

        # B-901: Path-scoped allowlisting in multi-file commits.
        # Create a commit that guts two files: gutted_a.rs and gutted_b.rs.
        (repo / "gutted_a.rs").write_text("".join(f"a_{i} = 1\n" for i in range(100)), encoding="utf-8")
        (repo / "gutted_b.rs").write_text("".join(f"b_{i} = 1\n" for i in range(100)), encoding="utf-8")
        git(repo, "add", "-A")
        git(repo, "commit", "--quiet", "-m", "seed-multi")

        (repo / "gutted_a.rs").write_text("// stub a\n", encoding="utf-8")
        (repo / "gutted_b.rs").write_text("// stub b\n", encoding="utf-8")
        git(repo, "add", "-A")
        git(repo, "commit", "--quiet", "-m", "gutted-multi")
        multi_sha = git(repo, "rev-parse", "HEAD").strip()

        # Allowlist ONLY gutted_a.rs using path-scoped syntax: <sha> <path> <reason>
        (repo / "scripts" / ALLOWLIST_NAME).write_text(
            f"{multi_sha[:8]} gutted_a.rs repaired in next commit\n", encoding="utf-8"
        )
        multi_findings, _allow, _ = find_findings(repo, scan_last=1)
        known_paths = {f["path"] for f in multi_findings if f["known"]}
        unknown_paths = {f["path"] for f in multi_findings if not f["known"]}

        if known_paths != {"gutted_a.rs"}:
            problems.append(f"expected gutted_a.rs to be known, got {known_paths}")
        if unknown_paths != {"gutted_b.rs"}:
            problems.append(f"expected gutted_b.rs to be unknown/flagged, got {unknown_paths}")

        # Test fallback commit-wide syntax: <sha> <reason>
        (repo / "scripts" / ALLOWLIST_NAME).write_text(
            f"{multi_sha[:8]} blanket allowlist for all paths\n", encoding="utf-8"
        )
        blanket_findings, _allow, _ = find_findings(repo, scan_last=1)
        if any(not f["known"] for f in blanket_findings):
            problems.append("blanket allowlist failed to match all paths in commit")

        (repo / "scripts" / ALLOWLIST_NAME).unlink()

        if problems:
            for problem in problems:
                print(f"self-test FAIL: {problem}")
            return 1
        print("content_shrink self-test: OK (gutted flagged; edit, delete, rename, and path-allowlist clean)")
        return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=None, help="repository root")
    parser.add_argument(
        "--scan-last",
        type=int,
        default=10,
        metavar="N",
        help="newest N commits to examine (default 10)",
    )
    parser.add_argument("--ratio", type=float, default=DEFAULT_RATIO, help="deleted/added ratio")
    parser.add_argument(
        "--min-deleted", type=int, default=DEFAULT_MIN_DELETED, help="minimum deleted lines"
    )
    parser.add_argument("--self-test", action="store_true", help="run fixtures in a temp repo")
    parser.add_argument("--json", action="store_true", help="machine-readable report")
    parser.add_argument(
        "--no-worktree",
        action="store_true",
        help="skip the uncommitted working-tree/index comparison against HEAD",
    )
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    repo = (args.repo or repo_root()).resolve()
    try:
        findings, allowlist, scanned = find_findings(
            repo, args.scan_last, ratio=args.ratio, min_deleted=args.min_deleted
        )
    except RuntimeError as error:
        print(f"content_shrink: could not scan ({error})")
        return 1

    unknown = [finding for finding in findings if not finding["known"]]
    known = [finding for finding in findings if finding["known"]]

    if not args.no_worktree:
        worktree = worktree_findings(repo, ratio=args.ratio, min_deleted=args.min_deleted)
        findings = findings + worktree
        unknown = unknown + worktree

    if args.json:
        print(json.dumps({"findings": findings, "scanned": scanned}, indent=2))
        return 1 if unknown else 0
    for finding in known:
        print(
            f"content-shrink: known incident {finding['sha'][:9]} ({finding['date']}) "
            f"{finding['path']}: -{finding['deleted']}/+{finding['added']} -- allow-listed"
        )
    if scanned == 0:
        print(
            "content-shrink: WARNING: no commits examined - the clone is probably "
            "shallow, so this run proves nothing (CI uses fetch-depth: 0)"
        )
    if not unknown:
        print(
            f"content-shrink: OK: {scanned} commit(s) scanned, "
            f"{len(known)} allow-listed incident(s), no new content gutting"
        )
        return 0

    print(f"content-shrink: FAIL: {len(unknown)} file(s) lost content with no matching rewrite")
    for finding in unknown:
        print(
            f"  {finding['sha'][:9]} ({finding['date']}) {finding['subject']!r}\n"
            f"    {finding['path']}: {finding['deleted']} lines deleted, "
            f"{finding['added']} added, file still present"
        )
    print(
        "Repair by reading the good bytes from the pre-corruption revision "
        "(`git show <rev>:<path>`) and writing the file back; never patch the stub. "
        f"If this commit was already triaged, add its hash to scripts/{ALLOWLIST_NAME}."
    )
    return 1


if __name__ == "__main__":
    sys.exit(main())
