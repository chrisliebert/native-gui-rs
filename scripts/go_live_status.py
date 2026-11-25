#!/usr/bin/env python3
"""Detect where the Native GUI single-repository go-live stands and what comes next.

The Native Contract book is already split into its own repository
(../the-native-contract), so `chrisliebert/native-gui-rs` launches as a single
public repository without splitting into multiple code/app/tool/template repos.

Phases:
  1. readiness : verify public governance, CI PR/push triggers, crate packaging,
                 leak/secret hygiene, and starter template readiness
  2. public    : record final pre-public scan mark and flip the repo public
  3. publish   : publish workspace crates to crates.io and point starter-template at 1.0

Usage:
  python3 scripts/go_live_status.py            # phase report + next actions
  python3 scripts/go_live_status.py --verbose  # include file-level details
  python3 scripts/go_live_status.py --json
  python3 scripts/go_live_status.py --offline  # skip GitHub / crates.io probes
  python3 scripts/go_live_status.py --mark final-scan --note "ready for public flip"
  python3 scripts/go_live_status.py --scan-root PATH
  python3 scripts/go_live_status.py --self-test
"""

from __future__ import annotations

import argparse
import datetime as _dt
import json
import re
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

REPO_SLUG = "chrisliebert/native-gui-rs"
GOVERNANCE_FILES = (
    "LICENSE",
    "GOVERNANCE.md",
    "SECURITY.md",
    "CODE_OF_CONDUCT.md",
    ".github/PULL_REQUEST_TEMPLATE.md",
)
CRATES = (
    "native-gui-core",
    "native-gui-host",
    "native-gui-mock",
    "native-gui-gtk",
    "native-gui-win32",
    "native-gui-cocoa",
    "native-gui-showcase",
    "native-gui-tui",
    "native-gui-web",
    "native-gui",
)

STATE_PATH = "target/go-live-state.json"

INTERNAL_PREFIXES = (
    "private/",
    "docs/backlog.md",
    "docs/archive/",
    "docs/defense/",
    "docs/marketing/",
    "docs/roadmaps/go-live/",
    "scripts/go_live_status.py",
)

SCAN_PATTERNS = {
    "backlog-id": re.compile(r"\bB-\d{3,4}\b"),
    "secret-token": re.compile(
        r"(?:ghp_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|AKIA[0-9A-Z]{16}|-----BEGIN (?:RSA|EC|OPENSSH|PGP) PRIVATE KEY-----)"
    ),
}
MAX_SCAN_BYTES = 2_000_000


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def tracked_files(root: Path) -> list[str]:
    try:
        out = subprocess.run(
            ["git", "-C", str(root), "ls-files", "-z"],
            capture_output=True,
            check=True,
        ).stdout.decode("utf-8", "replace")
        files = [f for f in out.split("\0") if f]
    except (OSError, subprocess.CalledProcessError):
        files = [
            str(p.relative_to(root))
            for p in root.rglob("*")
            if p.is_file() and ".git" not in p.parts
        ]
    return sorted(f for f in files if (root / f).is_file())


def under(path: str, prefixes) -> bool:
    return any(path == p or (p.endswith("/") and path.startswith(p)) for p in prefixes)


def read_text(path: Path) -> str | None:
    try:
        if path.stat().st_size > MAX_SCAN_BYTES:
            return None
        data = path.read_bytes()
    except OSError:
        return None
    if b"\0" in data[:4096]:
        return None
    return data.decode("utf-8", "replace")


def scan(root: Path, files, categories=tuple(SCAN_PATTERNS)) -> dict[str, dict[str, int]]:
    hits: dict[str, dict[str, int]] = {c: {} for c in categories}
    for rel in files:
        text = read_text(root / rel)
        if text is None:
            continue
        for cat in categories:
            n = len(SCAN_PATTERNS[cat].findall(text))
            if n:
                hits[cat][rel] = n
    return hits


def load_json(path: Path, default):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return default


def load_state(root: Path) -> dict:
    state = load_json(root / STATE_PATH, {})
    state.setdefault("marks", {})
    return state


def save_state(root: Path, state: dict) -> None:
    path = root / STATE_PATH
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(state, indent=2, sort_keys=True) + "\n", encoding="utf-8")


def head_sha(root: Path) -> str:
    r = subprocess.run(
        ["git", "-C", str(root), "rev-parse", "--short", "HEAD"],
        capture_output=True,
        text=True,
    )
    return r.stdout.strip() or "unknown"


def http_status(url: str, timeout: float = 10.0) -> int | None:
    req = urllib.request.Request(
        url, headers={"User-Agent": "native-gui-go-live-status"}, method="GET"
    )
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status
    except urllib.error.HTTPError as err:
        return err.code
    except (urllib.error.URLError, OSError):
        return None


def check(name: str, ok, detail: str = "", files=None) -> dict:
    return {"name": name, "ok": ok, "detail": detail, "files": files or []}


def top(per_file: dict[str, int], n: int = 15) -> list[str]:
    return [
        f"{f} ({c})"
        for f, c in sorted(per_file.items(), key=lambda kv: (-kv[1], kv[0]))[:n]
    ]


def ci_triggers_enabled(root: Path) -> bool:
    ci = root / ".github/workflows/ci.yml"
    if not ci.is_file():
        return False
    text = ci.read_text(encoding="utf-8")
    has_push = re.search(r"(?m)^\s*push:\s*$", text) is not None
    has_pr = re.search(r"(?m)^\s*pull_request:\s*$", text) is not None
    return has_push and has_pr


def crates_missing_package_docs(root: Path) -> list[str]:
    missing = []
    for crate in CRATES:
        for req in ("README.md", "LICENSE"):
            if not (root / "crates" / crate / req).is_file():
                missing.append(f"crates/{crate}/{req}")
    return missing


def phase_readiness(root: Path, files) -> list[dict]:
    missing_gov = [f for f in GOVERNANCE_FILES if not (root / f).is_file()]
    contributing = root / "CONTRIBUTING.md"
    if not contributing.is_file():
        missing_gov.append("CONTRIBUTING.md")
    out = [
        check(
            "governance & community health files present",
            not missing_gov,
            f"missing: {', '.join(missing_gov) or 'none'}",
            missing_gov,
        )
    ]

    pkg_missing = crates_missing_package_docs(root)
    out.append(
        check(
            "all 10 workspace crates carry README.md and LICENSE",
            not pkg_missing,
            f"missing: {', '.join(pkg_missing) or 'none'}",
            pkg_missing,
        )
    )

    triggers_ok = ci_triggers_enabled(root)
    out.append(
        check(
            ".github/workflows/ci.yml push/pull_request triggers enabled",
            triggers_ok,
            "uncomment push/pull_request in .github/workflows/ci.yml before going public",
        )
    )

    secret_hits = scan(root, files, categories=("secret-token",))["secret-token"]
    out.append(
        check(
            "no secret/token patterns in tracked files",
            not secret_hits,
            f"{sum(secret_hits.values())} hits in {len(secret_hits)} files",
            top(secret_hits),
        )
    )
    return out


def phase_public(root: Path, state: dict, offline: bool) -> list[dict]:
    out = [
        check(
            "final pre-public review marked",
            "final-scan" in state["marks"],
            "run full checks + secret scan, then --mark final-scan",
        )
    ]
    code = None if offline else http_status(f"https://github.com/{REPO_SLUG}")
    out.append(
        check(
            f"{REPO_SLUG} is public on GitHub",
            None if offline else code == 200,
            "skipped (--offline)" if offline else f"HTTP {code}",
        )
    )
    return out


def template_uses_crates_io(root: Path) -> bool:
    manifest = root / "starter-template/Cargo.toml"
    if not manifest.is_file():
        return False
    text = manifest.read_text(encoding="utf-8")
    has_version = re.search(r'(?m)^native-gui\s*=.*version\s*=\s*"', text) is not None
    has_git_or_path = re.search(r'(?m)^native-gui\s*=.*\b(git|path)\s*=', text) is not None
    return has_version and not has_git_or_path


def phase_publish(root: Path, state: dict, offline: bool) -> list[dict]:
    out = []
    for crate in CRATES:
        code = None if offline else http_status(f"https://crates.io/api/v1/crates/{crate}")
        out.append(
            check(
                f"{crate} on crates.io",
                None if offline else code == 200,
                "skipped (--offline)" if offline else f"HTTP {code}",
            )
        )
    tpl_ok = template_uses_crates_io(root) or "template-on-crates-io" in state["marks"]
    out.append(
        check(
            "starter-template targets published crates.io release",
            tpl_ok,
            "switch starter-template/Cargo.toml from git to crates.io version then --mark template-on-crates-io",
        )
    )
    return out


PHASES = (
    (1, "readiness", "Launch readiness (governance, CI triggers, packaging, hygiene)"),
    (2, "public", "Final scan and flip chrisliebert/native-gui-rs public"),
    (3, "publish", "Publish all 10 crates to crates.io and update starter-template"),
)


def evaluate(root: Path, offline: bool = False) -> dict:
    state = load_state(root)
    files = tracked_files(root)
    pub_files = [f for f in files if not under(f, INTERNAL_PREFIXES)]
    results = []
    for num, key, title in PHASES:
        if key == "readiness":
            checks = phase_readiness(root, files)
        elif key == "public":
            checks = phase_public(root, state, offline)
        else:
            checks = phase_publish(root, state, offline)
        done = all(c["ok"] is True for c in checks)
        results.append(
            {"phase": num, "key": key, "title": title, "done": done, "checks": checks}
        )
    current = next((r for r in results if not r["done"]), None)
    return {
        "mode": "single-repo",
        "repo": REPO_SLUG,
        "head": head_sha(root),
        "tracked_file_count": len(files),
        "public_surface_count": len(pub_files),
        "current_phase": current["phase"] if current else None,
        "phases": results,
        "marks": state["marks"],
    }


def render(report: dict, verbose: bool) -> str:
    sym = {True: "✓", False: "✗", None: "?"}
    lines = [
        f"go-live status — mode={report['mode']} repo={report['repo']} head={report['head']} tracked={report['tracked_file_count']}",
        "",
    ]
    for p in report["phases"]:
        marker = "▶" if p["phase"] == report["current_phase"] else ("✓" if p["done"] else " ")
        lines.append(f"{marker} Phase {p['phase']}: {p['title']}")
        if p["phase"] == report["current_phase"] or (verbose and not p["done"]):
            for c in p["checks"]:
                lines.append(
                    f"    {sym[c['ok']]} {c['name']}"
                    + (f" — {c['detail']}" if c["detail"] else "")
                )
                if c["files"] and c["ok"] is not True:
                    lines += [f"        {f}" for f in c["files"]]
    lines.append("")
    if report["current_phase"] is None:
        lines.append("All phases complete. native-gui is live.")
    else:
        lines.append(
            f"Current phase: {report['current_phase']} — follow that section of the go-live skill."
        )
    return "\n".join(lines)


def self_test() -> int:
    failures = []

    def expect(cond, msg):
        if not cond:
            failures.append(msg)

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for gov in GOVERNANCE_FILES:
            p = root / gov
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text("ok\n", encoding="utf-8")
        (root / "CONTRIBUTING.md").write_text("ok\n", encoding="utf-8")
        for crate in CRATES:
            cdir = root / "crates" / crate
            cdir.mkdir(parents=True, exist_ok=True)
            (cdir / "README.md").write_text("ok\n", encoding="utf-8")
            (cdir / "LICENSE").write_text("MIT\n", encoding="utf-8")
        (root / ".github/workflows").mkdir(parents=True, exist_ok=True)
        (root / ".github/workflows/ci.yml").write_text(
            "on:\n  # push:\n  workflow_dispatch:\n", encoding="utf-8"
        )
        (root / "starter-template").mkdir(parents=True, exist_ok=True)
        (root / "starter-template/Cargo.toml").write_text(
            'native-gui = { git = "https://github.com/chrisliebert/native-gui-rs" }\n',
            encoding="utf-8",
        )
        subprocess.run(["git", "init", "-q", str(root)], check=True)
        subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)

        rep = evaluate(root, offline=True)
        expect(rep["mode"] == "single-repo", f"mode: {rep['mode']}")
        expect(rep["current_phase"] == 1, f"expected phase 1 while CI triggers commented, got {rep['current_phase']}")

        (root / ".github/workflows/ci.yml").write_text(
            "on:\n  push:\n    branches: ['main']\n  pull_request:\n    branches: ['main']\n",
            encoding="utf-8",
        )
        rep = evaluate(root, offline=True)
        expect(rep["phases"][0]["done"] is True, f"phase 1 should pass once CI triggers active: {rep['phases'][0]}")
        expect(rep["current_phase"] == 2, f"expected phase 2 after readiness, got {rep['current_phase']}")

        save_state(root, {"marks": {"final-scan": {"at": "now", "head": "abc", "note": ""}}})
        rep = evaluate(root, offline=True)
        p2 = {c["name"]: c["ok"] for c in rep["phases"][1]["checks"]}
        expect(p2.get("final pre-public review marked") is True, f"p2 mark: {p2}")

        expect(template_uses_crates_io(root) is False, "git dep starter template must be detected as not on crates.io")
        (root / "starter-template/Cargo.toml").write_text(
            'native-gui = { version = "1.0", default-features = false, features = ["mock", "routes"] }\n',
            encoding="utf-8",
        )
        expect(template_uses_crates_io(root) is True, "crates.io version starter template should pass")

    for f in failures:
        print(f"FAIL: {f}")
    print(f"go_live_status self-test: {'FAIL' if failures else 'ok'} ({len(failures)} failures)")
    return 1 if failures else 0


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(
        description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter
    )
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--offline", action="store_true")
    ap.add_argument(
        "--mark",
        metavar="CHECKPOINT",
        choices=("final-scan", "template-on-crates-io"),
    )
    ap.add_argument("--unmark", metavar="CHECKPOINT")
    ap.add_argument("--note", default="")
    ap.add_argument("--scan-root", metavar="PATH", type=Path)
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args(argv)
    root = repo_root()

    if args.self_test:
        return self_test()
    if args.mark or args.unmark:
        state = load_state(root)
        if args.mark:
            state["marks"][args.mark] = {
                "at": _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
                "head": head_sha(root),
                "note": args.note,
            }
        else:
            state["marks"].pop(args.unmark, None)
        save_state(root, state)
        print(f"recorded in {STATE_PATH}: {sorted(state['marks'])}")
        return 0
    if args.scan_root:
        target = args.scan_root.resolve()
        hits = scan(target, tracked_files(target))
        total = 0
        for cat, per in hits.items():
            total += sum(per.values())
            print(f"{cat}: {sum(per.values())} hits in {len(per)} files")
            for line in top(per, 25 if args.verbose else 5):
                print(f"    {line}")
        return 1 if total else 0

    report = evaluate(root, offline=args.offline)
    print(json.dumps(report, indent=2) if args.json else render(report, args.verbose))
    return 0


if __name__ == "__main__":
    sys.exit(main())
