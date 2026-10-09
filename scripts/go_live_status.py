#!/usr/bin/env python3
"""Detect where the Native GUI go-live (repository split) stands and say what to do next.

Driven by the `go-live` skill. The split turns this private monorepo into:

  native-gui          public  core library crates, widget examples, public docs (canonical, Option A)
  native-gui-apps     public  application examples, native-gui-builder (WYSIWYG editor), screenshot gallery
  native-gui-tools    public  MCP server, size probe, generic checkers
  native-gui-template public  cargo-generate starter template
  lab          private this repository (chrisliebert/native-gui-rs), kept as is: full history, book,
                       reviews, business, backlog, lab-only skills; public repos as submodules

Public repos live under a GitHub organization recorded with --org (e.g. native-gui-project).

Each phase is detected from repository state (files, manifests, remotes, crates.io),
plus a few manual checkpoints recorded with --mark in private/go-live/state.json.

Usage:
  python3 scripts/go_live_status.py            # phase report + next actions
  python3 scripts/go_live_status.py --verbose  # also list the files behind each failing check
  python3 scripts/go_live_status.py --json
  python3 scripts/go_live_status.py --offline  # skip GitHub / crates.io probes
  python3 scripts/go_live_status.py --org native-gui-project   # record the public GitHub org
  python3 scripts/go_live_status.py --mark trial-export --note "all four builds green"
  python3 scripts/go_live_status.py --export /tmp/native-gui-go-live   # trial export + leak scan
  python3 scripts/go_live_status.py --scan-root PATH            # leak-scan any directory
  python3 scripts/go_live_status.py --self-test
"""

from __future__ import annotations

import argparse
import datetime as _dt
import fnmatch
import json
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from pathlib import Path

LAB_SLUG = "chrisliebert/native-gui-rs"
PUBLIC_REPOS = ("native-gui", "native-gui-apps", "native-gui-tools", "native-gui-template")
LAB_KEY = "lab"
GOVERNANCE_FILES = ("LICENSE", "GOVERNANCE.md", "SECURITY.md", "CODE_OF_CONDUCT.md")
CRATES = ("native-gui-core", "native-gui-mock", "native-gui-gtk", "native-gui-win32", "native-gui-cocoa", "native-gui")

STATE_PATH = "private/go-live/state.json"
EXPORT_MAP_PATH = "private/go-live/export-map.json"
OVERLAY_DIR = "private/go-live/overlays"

# Phase 1: everything that must leave the public surface, and where it goes in the monorepo.
PRIVATE_MOVES = (
    ("book", "private/book"),
    ("docs/defense", "private/defense"),
    ("docs/business", "private/business"),
    ("docs/marketing", "private/marketing"),
    ("docs/customer-validation.md", "private/business/customer-validation.md"),
    ("blog", "private/blog"),
    ("scripts/check_book.py", "private/scripts/check_book.py"),
    ("scripts/check_book_samples.py", "private/scripts/check_book_samples.py"),
    ("scripts/check_book_samples_test.py", "private/scripts/check_book_samples_test.py"),
    ("scripts/generate_audiobook.py", "private/scripts/generate_audiobook.py"),
    ("scripts/generate_audiobook_test.py", "private/scripts/generate_audiobook_test.py"),
    ("scripts/analyze_audiobook.py", "private/scripts/analyze_audiobook.py"),
    ("scripts/analyze_audiobook_test.py", "private/scripts/analyze_audiobook_test.py"),
)

LAB_ONLY_SKILLS = ("phd-review", "dev-cycle", "dispatch-wave", "gallery-review", "book-update", "go-live")

# Paths that are lab-only regardless of phase (used when no export map exists yet).
LAB_ONLY_PREFIXES = (
    ("private/", "docs/backlog.md", "docs/archive/backlog-archive.md", "docs/guides/dev-cycle.md",
     "scripts/go_live_status.py", "scripts/check_public_leaks.py", "scripts/public-leak-patterns.txt")
    + tuple(old if old.endswith(".py") or old.endswith(".md") else old + "/" for old, _ in PRIVATE_MOVES)
    + tuple(f"{tree}/skills/{s}/" for tree in (".agents", ".github") for s in LAB_ONLY_SKILLS)
)

LEAK_PATTERNS = {
    # Phase 2 categories.
    "review-archive": re.compile(
        r"(?i)\bph\.?\s?d\b|dissertation|docs/defense|defen[cs]e[- ](board|committee|examination|archive|review)"
    ),
    "business": re.compile(r"(?i)docs/business|native-gui[- ]assurance|monetiz"),
    "book": re.compile(r"The Native Contract|(?<![\w.~-])book/(?=[\w.-])"),
    "backlog-id": re.compile(r"\bB-\d{3,4}\b"),
    # Phase 4 category.
    "lab-ref": re.compile(
        r"docs/backlog\.md|backlog-archive|\b(" + "|".join(re.escape(s) for s in LAB_ONLY_SKILLS) + r")\b"
    ),
}
PHASE2_CATEGORIES = ("review-archive", "business", "book", "backlog-id")
MAX_SCAN_BYTES = 2_000_000


# --------------------------------------------------------------------------- helpers


def repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def tracked_files(root: Path) -> list[str]:
    try:
        out = subprocess.run(
            ["git", "-C", str(root), "ls-files", "-z"], capture_output=True, check=True
        ).stdout.decode("utf-8", "replace")
        files = [f for f in out.split("\0") if f]
    except (OSError, subprocess.CalledProcessError):
        files = [str(p.relative_to(root)) for p in root.rglob("*") if p.is_file() and ".git" not in p.parts]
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


def scan(root: Path, files, categories=tuple(LEAK_PATTERNS)) -> dict[str, dict[str, int]]:
    hits: dict[str, dict[str, int]] = {c: {} for c in categories}
    for rel in files:
        text = read_text(root / rel)
        if text is None:
            continue
        for cat in categories:
            n = len(LEAK_PATTERNS[cat].findall(text))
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
    r = subprocess.run(["git", "-C", str(root), "rev-parse", "--short", "HEAD"], capture_output=True, text=True)
    return r.stdout.strip() or "unknown"


def is_lab_mode(root: Path) -> bool:
    gm = root / ".gitmodules"
    return gm.is_file() and re.search(r"(?m)^\s*path\s*=\s*native-gui\s*$", gm.read_text(encoding="utf-8")) is not None


# --------------------------------------------------------------------------- export map


def assign(files, export_map: dict):
    """Map each tracked file to exactly one repo. Returns (by_repo, unassigned, ambiguous).

    Map shape: {"repos": {"<repo>": [rule, ...]}} where a rule is a path, a directory
    prefix ending in "/", an fnmatch glob, or {"from": "<prefix>/", "to": "<prefix>/"}
    to relocate a subtree. The "lab" key collects everything that stays private.
    """
    by_repo: dict[str, list[tuple[str, str]]] = {r: [] for r in export_map.get("repos", {})}
    unassigned, ambiguous = [], []
    for rel in files:
        matches = []
        for repo, rules in export_map.get("repos", {}).items():
            for rule in rules:
                if isinstance(rule, dict):
                    src, dst = rule["from"], rule.get("to", "")
                    if rel.startswith(src):
                        matches.append((repo, dst + rel[len(src):]))
                        break
                elif (rule.endswith("/") and rel.startswith(rule)) or rel == rule or fnmatch.fnmatchcase(rel, rule):
                    matches.append((repo, rel))
                    break
        if not matches:
            unassigned.append(rel)
        elif len(matches) > 1:
            ambiguous.append((rel, [m[0] for m in matches]))
        else:
            by_repo[matches[0][0]].append((rel, matches[0][1]))
    return by_repo, unassigned, ambiguous


def public_files(root: Path, files) -> list[str]:
    export_map = load_json(root / EXPORT_MAP_PATH, None)
    if export_map:
        by_repo, unassigned, _ = assign(files, export_map)
        out = [src for repo in PUBLIC_REPOS for src, _ in by_repo.get(repo, [])]
        return sorted(set(out) | {f for f in unassigned if not under(f, LAB_ONLY_PREFIXES)})
    return [f for f in files if not under(f, LAB_ONLY_PREFIXES)]


def do_export(root: Path, dest: Path) -> int:
    export_map = load_json(root / EXPORT_MAP_PATH, None)
    if not export_map:
        print(f"error: {EXPORT_MAP_PATH} is missing; author it in phase 3 first", file=sys.stderr)
        return 2
    by_repo, unassigned, ambiguous = assign(tracked_files(root), export_map)
    if unassigned or ambiguous:
        print(f"error: {len(unassigned)} unassigned and {len(ambiguous)} ambiguous files; fix the map", file=sys.stderr)
        for f in unassigned[:20]:
            print(f"  unassigned: {f}", file=sys.stderr)
        for f, repos in ambiguous[:20]:
            print(f"  ambiguous:  {f} -> {', '.join(repos)}", file=sys.stderr)
        return 2
    worst = 0
    for repo in PUBLIC_REPOS:
        out = dest / repo
        if out.exists():
            shutil.rmtree(out)
        for src, dst in by_repo.get(repo, []):
            target = out / dst
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(root / src, target)
        overlay = root / OVERLAY_DIR / repo
        if overlay.is_dir():
            shutil.copytree(overlay, out, dirs_exist_ok=True)
        files = [str(p.relative_to(out)) for p in out.rglob("*") if p.is_file()]
        hits = scan(out, files)
        total = sum(sum(v.values()) for v in hits.values())
        worst = max(worst, total)
        print(f"{repo}: {len(files)} files -> {out}  leaks={total}")
        for cat, per_file in hits.items():
            for f, n in sorted(per_file.items(), key=lambda kv: -kv[1])[:10]:
                print(f"    [{cat}] {f}: {n}")
    print("\nNext: in each export dir run `git init && cargo build --all-targets && cargo test` (native-gui also"
          " `cargo publish --dry-run -p native-gui-core`), then `--mark trial-export` once all are green.")
    return 1 if worst else 0


# --------------------------------------------------------------------------- network probes


def http_status(url: str, timeout: float = 10.0) -> int | None:
    req = urllib.request.Request(url, headers={"User-Agent": "native-gui-go-live-status"}, method="GET")
    try:
        with urllib.request.urlopen(req, timeout=timeout) as resp:
            return resp.status
    except urllib.error.HTTPError as err:
        return err.code
    except (urllib.error.URLError, OSError):
        return None


def remote_exists(slug: str) -> bool | None:
    try:
        r = subprocess.run(
            ["git", "ls-remote", f"git@github.com:{slug}.git", "HEAD"],
            capture_output=True, timeout=20,
        )
    except (OSError, subprocess.TimeoutExpired):
        return None
    return r.returncode == 0


# --------------------------------------------------------------------------- phases


def check(name: str, ok, detail: str = "", files=None) -> dict:
    return {"name": name, "ok": ok, "detail": detail, "files": files or []}


def top(per_file: dict[str, int], n: int = 15) -> list[str]:
    return [f"{f} ({c})" for f, c in sorted(per_file.items(), key=lambda kv: (-kv[1], kv[0]))[:n]]


def phase_quarantine(root: Path, files) -> list[dict]:
    pending = [old for old, new in PRIVATE_MOVES if (root / old).exists() or not (root / new).exists()]
    out = [check("private material moved under private/", not pending,
                 f"{len(pending)} of {len(PRIVATE_MOVES)} paths still to move", pending)]
    stale = []
    for wf in sorted((root / ".github/workflows").glob("*.yml")):
        text = wf.read_text(encoding="utf-8")
        for old, _ in PRIVATE_MOVES:
            needle = old if "." in Path(old).name else old + "/"
            if re.search(rf"(?<![\w.-]){re.escape(needle)}", text):
                stale.append(f"{wf.relative_to(root)} -> {needle}")
    out.append(check("public CI no longer references moved paths", not stale, f"{len(stale)} references", stale))
    return out


def phase_scrub(root: Path, files, hits) -> list[dict]:
    out = []
    for cat in PHASE2_CATEGORIES:
        per = hits[cat]
        out.append(check(f"no '{cat}' references in public files", not per,
                         f"{sum(per.values())} hits in {len(per)} files", top(per)))
    guard = root / "scripts/check_public_leaks.py"
    ci = "\n".join(p.read_text(encoding="utf-8") for p in (root / ".github/workflows").glob("*.yml"))
    out.append(check("leak guard exists and runs in CI", guard.is_file() and "check_public_leaks.py" in ci,
                     "scripts/check_public_leaks.py + a ci.yml step"))
    return out


def phase_decouple(root: Path, files) -> list[dict]:
    rel_paths = []
    for rel in files:
        if rel.endswith("Cargo.toml") and rel.startswith(("apps/", "tools/", "starter-template/")):
            if re.search(r'path\s*=\s*"(\.\./)+crates', (root / rel).read_text(encoding="utf-8")):
                rel_paths.append(rel)
    out = [check("apps/tools have no relative path deps into crates/", not rel_paths,
                 "use `workspace = true` (overlay rewrites to git/version)", rel_paths)]
    core_examples = [f for f in files if re.match(r"crates/native-gui/examples/gui_widget_\w+\.rs$", f)]
    out.append(check("core keeps widget examples in crates/native-gui/examples/", bool(core_examples),
                     f"{len(core_examples)} gui_widget_* examples"))
    shots = [f for f in files if f.startswith("docs/screenshots/") or f == "docs/screenshot-gallery.md"]
    out.append(check("screenshots + gallery moved out of core docs/", not shots, f"{len(shots)} files remain"))
    export_map = load_json(root / EXPORT_MAP_PATH, None)
    if not export_map:
        out.append(check("export map authored", False, f"{EXPORT_MAP_PATH} missing"))
    else:
        _, unassigned, ambiguous = assign(files, export_map)
        out.append(check("export map assigns every tracked file once", not unassigned and not ambiguous,
                         f"{len(unassigned)} unassigned, {len(ambiguous)} ambiguous",
                         unassigned[:15] + [f"{f} -> {r}" for f, r in ambiguous[:15]]))
    missing = [r for r in ("native-gui", "native-gui-apps", "native-gui-tools") if not (root / OVERLAY_DIR / r / "Cargo.toml").is_file()]
    out.append(check("standalone Cargo.toml overlays for Native GUI, native-gui-apps, native-gui-tools", not missing,
                     f"missing: {', '.join(missing) or 'none'}"))
    out.append(governance_check(root))
    return out


def governance_check(root: Path) -> dict:
    """Public native-gui needs governance files and a DCO sign-off rule (overlay wins over the root copy)."""
    def find(name: str) -> Path | None:
        for base in (root / OVERLAY_DIR / "native-gui", root):
            if (base / name).is_file():
                return base / name
        return None

    missing = [f for f in GOVERNANCE_FILES if find(f) is None]
    contributing = find("CONTRIBUTING.md")
    if contributing is None or "Signed-off-by" not in contributing.read_text(encoding="utf-8"):
        missing.append("CONTRIBUTING.md DCO sign-off section")
    return check("governance files + DCO for public native-gui", not missing,
                 f"missing: {', '.join(missing) or 'none'}", missing)


def phase_agents(root: Path, files, hits) -> list[dict]:
    per = hits["lab-ref"]
    out = [check("public files never point at the backlog or lab-only skills", not per,
                 f"{sum(per.values())} hits in {len(per)} files", top(per))]
    out.append(check("lab agent instructions exist (private/AGENTS.md)", (root / "private/AGENTS.md").is_file()))
    mcp_src = root / "tools/mcp/src"
    configurable = mcp_src.is_dir() and any(
        "NATIVE_GUI_BACKLOG_PATH" in (p.read_text(encoding="utf-8")) for p in mcp_src.rglob("*.rs"))
    out.append(check("MCP backlog path configurable (NATIVE_GUI_BACKLOG_PATH)", configurable,
                     "native-gui-tools must not hard-code docs/backlog.md"))
    return out


def phase_trial(root: Path, state) -> list[dict]:
    mark = state["marks"].get("trial-export")
    detail = f"marked at {mark['head']} ({mark['at']})" if mark else "run --export, build every repo, then --mark"
    return [check("trial export builds green and leak-free", bool(mark), detail)]


def phase_cutover(root: Path, state, offline: bool) -> list[dict]:
    org = state.get("org")
    out = [check("public GitHub org chosen", bool(org), org or "run --org <name> after creating the org")]
    origin = subprocess.run(["git", "-C", str(root), "remote", "get-url", "origin"], capture_output=True, text=True)
    url = origin.stdout.strip().removesuffix(".git")
    out.append(check(f"this checkout is the lab ({LAB_SLUG})", url.endswith(LAB_SLUG),
                     url or "no origin"))
    gm = (root / ".gitmodules").read_text(encoding="utf-8") if (root / ".gitmodules").is_file() else ""
    missing = [r for r in PUBLIC_REPOS if not re.search(rf"(?m)^\s*path\s*=\s*{re.escape(r)}\s*$", gm)]
    out.append(check("public repos are submodules of the lab", not missing, f"missing: {', '.join(missing) or 'none'}"))
    for repo in PUBLIC_REPOS:
        ok = None if offline or not org else remote_exists(f"{org}/{repo}")
        out.append(check(f"remote {org or '<org>'}/{repo} exists", ok if org else False,
                         "skipped (--offline)" if offline and org else ""))
    return out


def phase_public(root: Path, state, offline: bool) -> list[dict]:
    out = []
    if is_lab_mode(root):
        leaks = {}
        for repo in PUBLIC_REPOS:
            sub = root / repo
            if sub.is_dir():
                h = scan(sub, tracked_files(sub))
                n = sum(sum(v.values()) for v in h.values())
                if n:
                    leaks[repo] = n
        out.append(check("public submodules leak-free", not leaks,
                         ", ".join(f"{r}: {n}" for r, n in leaks.items()) or "clean"))
    out.append(check("final pre-flip review marked", "final-scan" in state["marks"],
                     "fresh clones scanned + secrets checked, then --mark final-scan"))
    org = state.get("org") or "<org>"
    for repo in PUBLIC_REPOS:
        code = None if offline else http_status(f"https://github.com/{org}/{repo}")
        out.append(check(f"{org}/{repo} is public", None if offline else code == 200,
                         "skipped (--offline)" if offline else f"HTTP {code}"))
    code = None if offline else http_status(f"https://github.com/{LAB_SLUG}")
    out.append(check(f"lab {LAB_SLUG} stays private", None if offline else code == 404,
                     "skipped (--offline)" if offline else f"HTTP {code}"))
    return out


def phase_publish(root: Path, state, offline: bool) -> list[dict]:
    out = []
    for crate in CRATES:
        code = None if offline else http_status(f"https://crates.io/api/v1/crates/{crate}")
        out.append(check(f"{crate} on crates.io", None if offline else code == 200,
                         "skipped (--offline)" if offline else f"HTTP {code}"))
    out.append(check("starter template depends on the crates.io release", "template-on-crates-io" in state["marks"],
                     "--mark template-on-crates-io after native-gui-template is switched"))
    return out


PHASES = (
    (1, "quarantine", "Quarantine private material under private/"),
    (2, "scrub", "Scrub public files and add the leak guard"),
    (3, "decouple", "Decouple apps/tools/screenshots and author the export map"),
    (4, "agents", "Split the agent surface (public vs lab-only)"),
    (5, "trial", "Trial export of every public repo"),
    (6, "cutover", "Cutover: create org repos, push snapshots, wire submodules"),
    (7, "public", "Final review and flip public repos to public"),
    (8, "publish", "Publish crates and point the template at crates.io"),
)


def evaluate(root: Path, offline: bool = False) -> dict:
    state = load_state(root)
    lab = is_lab_mode(root)
    files = tracked_files(root)
    pub = [] if lab else public_files(root, files)
    overlays = [] if lab else [
        str(f.relative_to(root)) for repo in PUBLIC_REPOS
        for f in (root / OVERLAY_DIR / repo).rglob("*") if f.is_file()
    ]
    pub = sorted(set(pub) | set(overlays))
    hits = scan(root, pub) if not lab else {c: {} for c in LEAK_PATTERNS}
    results = []
    for num, key, title in PHASES:
        if lab and num <= 5:
            checks = [check("completed before cutover (lab mode)", True)]
        elif key == "quarantine":
            checks = phase_quarantine(root, files)
        elif key == "scrub":
            checks = phase_scrub(root, files, hits)
        elif key == "decouple":
            checks = phase_decouple(root, files)
        elif key == "agents":
            checks = phase_agents(root, files, hits)
        elif key == "trial":
            checks = phase_trial(root, state)
        elif key == "cutover":
            checks = phase_cutover(root, state, offline)
        elif key == "public":
            checks = phase_public(root, state, offline)
        else:
            checks = phase_publish(root, state, offline)
        done = all(c["ok"] is True for c in checks)
        results.append({"phase": num, "key": key, "title": title, "done": done, "checks": checks})
    current = next((r for r in results if not r["done"]), None)
    return {
        "mode": "lab" if lab else "monorepo",
        "head": head_sha(root),
        "public_file_count": len(pub),
        "current_phase": current["phase"] if current else None,
        "phases": results,
        "marks": state["marks"],
    }


def render(report: dict, verbose: bool) -> str:
    sym = {True: "✓", False: "✗", None: "?"}
    lines = [f"go-live status — mode={report['mode']} head={report['head']} public files={report['public_file_count']}", ""]
    for p in report["phases"]:
        marker = "▶" if p["phase"] == report["current_phase"] else ("✓" if p["done"] else " ")
        lines.append(f"{marker} Phase {p['phase']}: {p['title']}")
        if p["phase"] == report["current_phase"] or (verbose and not p["done"]):
            for c in p["checks"]:
                lines.append(f"    {sym[c['ok']]} {c['name']}" + (f" — {c['detail']}" if c["detail"] else ""))
                if c["files"] and c["ok"] is not True:
                    lines += [f"        {f}" for f in c["files"]]
    lines.append("")
    if report["current_phase"] is None:
        lines.append("All phases complete. native-gui is live.")
    else:
        lines.append(f"Current phase: {report['current_phase']} — follow that section of the go-live skill.")
    return "\n".join(lines)


# --------------------------------------------------------------------------- self-test


def self_test() -> int:
    failures = []

    def expect(cond, msg):
        if not cond:
            failures.append(msg)

    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "crates/native-gui/src").mkdir(parents=True)
        (root / "crates/native-gui/src/lib.rs").write_text("// see B-123 and the PhD defense board\nfn a() {}\n")
        (root / "docs").mkdir()
        (root / "docs/guide.md").write_text("Read The Native Contract, ../book/ch-1.md, notebook/x stays.\n")
        (root / "docs/defense").mkdir()
        (root / "docs/defense/r.md").write_text("dissertation dissertation\n")
        (root / "docs/backlog.md").write_text("| B-001 | dissertation |\n")
        (root / "README.md").write_text("Run the dev-cycle skill; see docs/backlog.md.\n")
        (root / ".github/workflows").mkdir(parents=True)
        (root / ".github/workflows/ci.yml").write_text("run: python3 scripts/check_book.py\n")
        subprocess.run(["git", "init", "-q", str(root)], check=True)
        subprocess.run(["git", "-C", str(root), "add", "-A"], check=True)

        files = tracked_files(root)
        pub = public_files(root, files)
        expect("docs/defense/r.md" not in pub and "docs/backlog.md" not in pub, f"lab paths leaked into public: {pub}")
        hits = scan(root, pub)
        expect(hits["backlog-id"] == {"crates/native-gui/src/lib.rs": 1}, f"backlog-id: {hits['backlog-id']}")
        expect(hits["review-archive"].get("crates/native-gui/src/lib.rs") == 2, f"review: {hits['review-archive']}")
        expect(hits["book"].get("docs/guide.md") == 2, f"book: {hits['book']}")
        expect(hits["lab-ref"].get("README.md") == 2, f"lab-ref: {hits['lab-ref']}")

        q = phase_quarantine(root, files)
        expect(q[0]["ok"] is False and "docs/defense" in q[0]["files"], "quarantine should flag docs/defense")
        expect(q[1]["ok"] is False, "CI reference to check_book.py should be flagged")

        export_map = {"repos": {
            "native-gui": ["crates/", "README.md", "docs/guide.md", ".github/"],
            "native-gui-apps": [{"from": "apps/", "to": ""}],
            LAB_KEY: ["docs/defense/", "docs/backlog.md", "docs/guide.md"],
        }}
        by_repo, unassigned, ambiguous = assign(files + ["apps/native-gui-examples/Cargo.toml"], export_map)
        expect(unassigned == [], f"unassigned: {unassigned}")
        expect([a[0] for a in ambiguous] == ["docs/guide.md"], f"ambiguous: {ambiguous}")
        expect(("apps/native-gui-examples/Cargo.toml", "native-gui-examples/Cargo.toml") in by_repo["native-gui-apps"], "relocation")

        state = {"marks": {}}
        expect(phase_trial(root, state)[0]["ok"] is False, "trial unmarked should fail")
        state["marks"]["trial-export"] = {"at": "now", "head": "abc", "note": ""}
        expect(phase_trial(root, state)[0]["ok"] is True, "trial marked should pass")

        (root / OVERLAY_DIR / "native-gui").mkdir(parents=True)
        (root / OVERLAY_DIR / "native-gui/CHANGELOG.md").write_text("Fixed B-999.\n")
        report = evaluate(root, offline=True)
        expect(report["current_phase"] == 1 and report["mode"] == "monorepo", f"phase: {report['current_phase']}")
        scrub = {c["name"]: c for c in report["phases"][1]["checks"]}
        expect(any("overlays/native-gui/CHANGELOG.md" in f.replace("\\", "/") for f in scrub["no 'backlog-id' references in public files"]["files"]),
               "overlay files must be leak-scanned")

        (root / ".gitmodules").write_text('[submodule "native-gui"]\n\tpath = native-gui\n\turl = x\n')
        expect(is_lab_mode(root), "lab mode not detected")
        report = evaluate(root, offline=True)
        expect(all(p["done"] for p in report["phases"][:5]), "lab mode should close phases 1-5")
        cut = {c["name"]: c["ok"] for c in report["phases"][5]["checks"]}
        expect(cut.get("public GitHub org chosen") is False, f"org check: {cut}")
        save_state(root, {"marks": {}, "org": "native-gui-project"})
        cut = {c["name"]: c["ok"] for c in evaluate(root, offline=True)["phases"][5]["checks"]}
        expect(cut.get("public GitHub org chosen") is True and "remote native-gui-project/native-gui exists" in cut, f"org: {cut}")
        expect(report["current_phase"] == 6, f"lab phase: {report['current_phase']}")

    for f in failures:
        print(f"FAIL: {f}")
    print(f"go_live_status self-test: {'FAIL' if failures else 'ok'} ({len(failures)} failures)")
    return 1 if failures else 0


# --------------------------------------------------------------------------- main


def main(argv=None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--verbose", action="store_true")
    ap.add_argument("--offline", action="store_true")
    ap.add_argument("--mark", metavar="CHECKPOINT", choices=("trial-export", "final-scan", "template-on-crates-io"))
    ap.add_argument("--unmark", metavar="CHECKPOINT")
    ap.add_argument("--note", default="")
    ap.add_argument("--org", metavar="NAME", help="record the GitHub organization that hosts the public repos")
    ap.add_argument("--export", metavar="DEST", type=Path)
    ap.add_argument("--scan-root", metavar="PATH", type=Path)
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args(argv)
    root = repo_root()

    if args.self_test:
        return self_test()
    if args.org:
        if not re.fullmatch(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?", args.org):
            print(f"error: {args.org!r} is not a valid GitHub organization name", file=sys.stderr)
            return 2
        state = load_state(root)
        state["org"] = args.org
        save_state(root, state)
        print(f"public org recorded in {STATE_PATH}: {args.org}")
        return 0
    if args.mark or args.unmark:
        state = load_state(root)
        if args.mark:
            state["marks"][args.mark] = {
                "at": _dt.datetime.now(_dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
                "head": head_sha(root), "note": args.note,
            }
        else:
            state["marks"].pop(args.unmark, None)
        save_state(root, state)
        print(f"recorded in {STATE_PATH}: {sorted(state['marks'])}")
        return 0
    if args.export:
        return do_export(root, args.export.resolve())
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
