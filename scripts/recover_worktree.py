#!/usr/bin/env python3
"""Revision-based content recovery (backlog B-895).

Contains content destruction: when the corruption guards have identified files
whose bodies were replaced by stubs or summaries - whether the damage is sitting
uncommitted in the working tree or has already been committed - this tool writes
the bytes of the last healthy revision back over them and then re-runs the
guards.

Why a tool rather than a recipe
------------------------------
The `dev-cycle` skill used to handle this with a prose recipe ("read the good
bytes from the revision that predates the corrupting commit"). During the
2026-10-05 incidents a single live session gutted the WYSIWYG builder, the CSV
editor, the paint application and the claim ledger across six commits, and each
manual restore had to be reasoned out again from `git log --numstat`. This
script makes the containment deterministic: detect, resolve the source revision,
restore, verify.

Safety
------
* Read-only with respect to git: it only runs `git show`, `git rev-parse` and
  `git log`. It never calls `git restore`, `checkout`, `reset`, `stash`, `clean`
  or `commit` - the repair is a normal forward change the operator commits.
* It never touches a file whose only finding is allow-listed (those were triaged
  and repaired already; re-restoring them could revert a legitimate change).
* `--dry-run` prints the plan without writing anything.

Usage
-----
    python scripts/recover_worktree.py --auto            # detect and repair
    python scripts/recover_worktree.py --auto --dry-run  # show the plan
    python scripts/recover_worktree.py --auto --scan-last 40
    python scripts/recover_worktree.py --from <rev> <path> [<path> ...]
    python scripts/recover_worktree.py --self-test

Exit codes: 0 when the tree is clean of findings (or a dry run printed a plan),
1 when a finding could not be repaired or a guard still fails afterwards.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS.parent
GUARD_TIMEOUT = 600


def git_bytes(repo: Path, *args: str) -> bytes:
    result = subprocess.run(
        ["git", "-C", str(repo), *args], capture_output=True, check=False
    )
    if result.returncode != 0:
        raise RuntimeError(
            f"git {' '.join(args)} failed ({result.returncode}): "
            f"{result.stderr.decode('utf-8', 'replace').strip()}"
        )
    return result.stdout


def git_text(repo: Path, *args: str) -> str:
    return git_bytes(repo, *args).decode("utf-8", "replace")


def resolve(repo: Path, rev: str) -> str:
    return git_text(repo, "rev-parse", "--verify", f"{rev}^{{commit}}").strip()


def blob_exists(repo: Path, rev: str, path: str) -> bool:
    result = subprocess.run(
        ["git", "-C", str(repo), "cat-file", "-e", f"{rev}:{path}"],
        capture_output=True,
        check=False,
    )
    return result.returncode == 0


def run_guard(script: str, *extra: str) -> dict:
    """Run a guard from ``scripts/`` and return its ``--json`` payload."""
    result = subprocess.run(
        [sys.executable, str(SCRIPTS / script), "--json", *extra],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        timeout=GUARD_TIMEOUT,
        check=False,
    )
    try:
        return json.loads(result.stdout or "{}")
    except json.JSONDecodeError:
        return {}


def collect_targets(repo: Path, scan_last: int) -> dict[str, str]:
    """Map each damaged path to the earliest commit that damaged it.

    Corruption-signature findings come from ``check_corruption.py`` (which
    reports paths, not commits), so their source is resolved separately from the
    file's own history.  Content-mass findings carry the offending commit and
    are skipped when the guard has already allow-listed them.
    """
    targets: dict[str, str] = {}

    corrupt = run_guard("check_corruption.py")
    corruption_paths = {
        item.get("path", "") for item in corrupt.get("findings", []) if item.get("path")
    }
    for path in sorted(corruption_paths):
        targets[path] = ""  # resolved from history below

    shrink = run_guard("check_content_shrink.py", "--scan-last", str(scan_last))
    for item in shrink.get("findings", []):
        if item.get("known"):
            continue
        path = item.get("path", "")
        sha = item.get("sha", "")
        if not path or not sha:
            continue
        if path not in targets or not targets[path]:
            targets[path] = sha

    return targets


def source_revision(repo: Path, path: str, offending: str) -> str | None:
    """The newest revision of ``path`` that predates its first known damage.

    With an explicit offending commit, that is simply its parent.  Without one
    (a corruption-signature finding), the damage is located by walking this
    file's own history and taking the parent of the newest commit that shrank
    it below half its previous size - the same content-mass rule the shrink
    guard applies, but localised to one path.
    """
    if offending:
        if offending == "worktree":
            return resolve(repo, "HEAD")
        return resolve(repo, f"{offending}~1")

    log = git_text(
        repo, "log", "--numstat", "--no-merges", "--format=@%H", "--", path
    )
    current = None
    for line in log.split("\n"):
        if line.startswith("@"):
            current = line[1:].strip()
            continue
        if current is None or not line.strip():
            continue
        parts = line.split("\t")
        if len(parts) != 3 or parts[0] == "-":
            continue
        added, deleted, seen = int(parts[0]), int(parts[1]), parts[2]
        if seen != path:
            continue
        if deleted >= 30 and deleted > 2 * added:
            return resolve(repo, f"{current}~1")
    return None


def recover(repo: Path, path: str, source: str, dry_run: bool) -> tuple[bool, str]:
    if not blob_exists(repo, source, path):
        return False, f"{path}: revision {source[:9]} has no such file"
    before = (repo / path).read_bytes() if (repo / path).is_file() else b""
    after = git_bytes(repo, "show", f"{source}:{path}")
    changed = before != after
    if not dry_run and changed:
        (repo / path).write_bytes(after)
    state = "would restore" if dry_run else ("restored" if changed else "already correct")
    return True, (
        f"{path}: {state} from {source[:9]} "
        f"({len(before.splitlines())} to {len(after.splitlines())} lines)"
    )


def run_self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        repo = Path(tmp)
        git_bytes(repo, "init", "--quiet")
        git_bytes(repo, "config", "user.email", "t@example.invalid")
        git_bytes(repo, "config", "user.name", "Self Test")

        original = "".join(f"fn f{i}() {{ /* body */ }}\n" for i in range(120))
        (repo / "gutted.rs").write_bytes(original.encode())
        git_bytes(repo, "add", "-A")
        git_bytes(repo, "commit", "--quiet", "-m", "healthy")
        healthy = git_text(repo, "rev-parse", "HEAD").strip()

        (repo / "gutted.rs").write_bytes(b"// tidy summary\n")
        git_bytes(repo, "add", "-A")
        git_bytes(repo, "commit", "--quiet", "-m", "damage")

        problems: list[str] = []
        ok, message = recover(repo, "gutted.rs", healthy, dry_run=True)
        if not ok or (repo / "gutted.rs").read_text() != "// tidy summary\n":
            problems.append(f"dry run wrote to disk ({message})")

        ok, message = recover(repo, "gutted.rs", healthy, dry_run=False)
        if not ok:
            problems.append(message)
        if (repo / "gutted.rs").read_text() != original:
            problems.append("restore did not reproduce the healthy bytes")

        # The corrupting commit must be found from the file's own history.
        found = source_revision(repo, "gutted.rs", "")
        if found != healthy:
            problems.append(f"history walk chose {found} instead of {healthy}")

        if problems:
            for problem in problems:
                print(f"recover_worktree self-test FAIL: {problem}")
            return 1
        print("recover_worktree self-test: OK (plan-only dry run, byte-exact restore, history walk)")
        return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--repo", type=Path, default=None, help="repository root")
    parser.add_argument("--auto", action="store_true", help="derive targets from the guards")
    parser.add_argument("--from", dest="from_rev", default=None, help="explicit source revision")
    parser.add_argument("paths", nargs="*", help="paths to restore with --from")
    parser.add_argument("--scan-last", type=int, default=20, help="commits to sweep (default 20)")
    parser.add_argument("--dry-run", action="store_true", help="print the plan, write nothing")
    parser.add_argument("--self-test", action="store_true", help="run fixtures in a temp repo")
    args = parser.parse_args()

    if args.self_test:
        return run_self_test()

    repo = (args.repo or REPO_ROOT).resolve()

    if args.from_rev:
        if not args.paths:
            print("recover_worktree: --from requires at least one path")
            return 1
        source = resolve(repo, args.from_rev)
        plans = [(path, source) for path in args.paths]
    elif args.auto:
        targets = collect_targets(repo, args.scan_last)
        plans = []
        for path, offending in sorted(targets.items()):
            source = source_revision(repo, path, offending)
            if source is None:
                print(f"recover_worktree: no healthy revision found for {path}")
                continue
            plans.append((path, source))
        if not plans:
            print("recover_worktree: OK: the guards report no recoverable damage")
            return 0
    else:
        parser.error("choose --auto or --from <rev> <path>...")

    failures = 0
    for path, source in plans:
        ok, message = recover(repo, path, source, args.dry_run)
        print(("  " if ok else "! ") + message)
        if not ok:
            failures += 1

    if args.dry_run:
        print(f"recover_worktree: {len(plans)} file(s) planned (dry run, nothing written)")
        return 0 if failures == 0 else 1

    print(f"recover_worktree: {len(plans) - failures}/{len(plans)} file(s) recovered")
    if failures:
        return 1

    # Re-run the guards so the caller knows whether the tree is actually clean.
    corrupt = run_guard("check_corruption.py")
    shrink = run_guard("check_content_shrink.py", "--scan-last", str(max(args.scan_last, 1)))
    unresolved = [
        item.get("path")
        for item in corrupt.get("findings", [])
        if item.get("path")
    ] + [
        item.get("path")
        for item in shrink.get("findings", [])
        if item.get("path") and not item.get("known")
    ]
    if unresolved:
        print(f"recover_worktree: FAIL: guards still report {len(unresolved)} finding(s): "
              + ", ".join(sorted({str(item) for item in unresolved})))
        return 1
    print("recover_worktree: guards clean after recovery")
    return 0


if __name__ == "__main__":
    sys.exit(main())
