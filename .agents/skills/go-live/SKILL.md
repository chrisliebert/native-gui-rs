---
name: go-live
description: 'Resume and drive the nrg go-live: split this private monorepo into public nrg (core), nrg-apps, nrg-tools, nrg-template repos under a GitHub organization, while this repository stays private as the lab (book, reviews, business, backlog). Detects the current phase with scripts/go_live_status.py, executes the next bounded chunk of that phase, and tells the user exactly what comes next. Use for "/go-live", "continue the go-live", "repo split", "make nrg public", "publish to crates.io", or "where are we on going public".'
argument-hint: '(none — detects the current phase) or a phase number to inspect'
---

# Go-live (repository split)

One command, resumable: every invocation detects where the split stands, does the next
safe chunk of work, and ends with a status report. **Detect, act, report — do not ask the
user questions except the explicit confirmations listed under Guardrails.**

## Decisions (locked 2026-10-05 by the maintainer)

1. **Option A** — the public `nrg` repo is canonical for library code. External PRs land
   there; the lab (this repo) consumes it as a submodule.
2. **Strip backlog ids** (`B-nnn`) from everything public — code comments, docs, manifests.
3. **Screenshots leave core** — the gallery and `docs/screenshots/` move to `nrg-apps`.
4. **Agent surface splits** — public repos keep a scrubbed `AGENTS.md` and the generic skills
   (`add-widget`, `test-matrix`, `cocoa-backend`, `macos-dev`, `macos-verify`); the lab keeps
   `phd-review`, `dev-cycle`, `dispatch-wave`, `gallery-review`, `book-update`, `go-live`.
5. **The book is private** (possible commercial publication). No public file may link to it,
   name it, or mention the review archive.

6. **This repository stays the private lab** (2026-10-05): `chrisliebert/nrg` keeps its
   name, history, and visibility. Nothing is renamed or transferred.
7. **Public repos live under a GitHub organization** (candidates `nrg-project`,
   `nrg-foundation`; recorded with `--org`). "Foundation" is reserved for the display
   name only once a legal entity or fiscal host exists.

Public repos start from a **fresh snapshot commit**, never filtered history: older revisions
of public files contain review links and backlog ids. Full history stays private here.

## Target topology

| Repo | Visibility | Contents |
|---|---|---|
| `nrg` | public | `crates/*` (core, mock + `e2e` feature, gtk, win32, cocoa), a few `gui_widget_*` examples in `crates/nrg/examples/`, public docs (reference, guides, platforms, decisions, quality), core CI and hygiene scripts |
| `nrg-apps` | public | `apps/nrg-examples` (+ `common/`), `apps/nrg-builder` (WYSIWYG), screenshots + gallery, capture scripts |
| `nrg-tools` | public | `tools/mcp`, `tools/python-mcp-server`, `tools/size-probe` |
| `nrg-template` | public | `starter-template` (cargo-generate) |
| lab = `chrisliebert/nrg` (this repo) | **private** | everything else: `private/` (book, reviews, business, marketing, blog), backlog + archive, lab-only skills, this skill and script; the four public repos as submodules; `.cargo/config.toml` `[patch]` pointing git deps at the local `nrg/` submodule |

## Every invocation

1. `python3 scripts/go_live_status.py --offline` (phases 1–5 need no network). From phase 6
   on, run it without `--offline`. Add `--verbose` to see the files behind every failing check.
   In the lab after cutover the script lives at the lab root, same path.
2. Ensure a backlog row exists for the current phase: query `docs/backlog.md` for an item
   starting `go-live phase N`; append one (P1, source `B-952`) if missing, then claim it
   with the backlog MCP tools. One phase row at a time.
3. Do **one bounded chunk** of the current phase's runbook below (a file group, a crate, a
   category of leaks) — enough to make visible progress, small enough to verify.
4. Keep the monorepo green after every chunk: `cargo test`, `cargo check --examples`,
   `cargo check -p nrg-builder --all-targets`, `python3 scripts/check_all.py`, and on Linux
   `cargo check --features gtk --lib --examples`. Commit the chunk (with the Copilot trailer).
5. Re-run the status script; when the phase flips to done, mark its backlog row done.
6. Report: current phase, what changed this session, the check deltas (e.g. backlog-id
   hits 5180 → 4310), and the **single next action** — or the confirmation you need.

## Guardrails

- **Ask for explicit confirmation in the current turn** before any external or irreversible
  step: renaming/creating GitHub repos, pushing to a new remote, changing visibility,
  `cargo publish`, `cargo login`. Show the exact commands, then stop.
- Never use destructive git (`reset --hard`, `checkout --`, `restore`, force-push). Moves use
  `git mv` so history follows the file.
- Never delete private material — it moves to `private/` (phase 1) or stays in the lab.
- When unsure whether content is public, treat it as lab-only.

## Phase runbook

### Phase 1 — Quarantine private material under `private/`

`git mv` each path in `PRIVATE_MOVES` (see the script): `book/` → `private/book/`,
`docs/defense/` → `private/defense/`, `docs/business/` and `docs/customer-validation.md` →
`private/business/`, `docs/marketing/` → `private/marketing/`, `blog/` → `private/blog/`,
and the book/audiobook scripts → `private/scripts/`. Then repair everything that hard-codes
the old paths: the moved scripts' roots, `scripts/check_all.py`, `scripts/check_mojibake.py`
and other hygiene globs, `.github/workflows/ci.yml` (point the book steps at
`private/scripts/`), the `book-update` skill, `docs/README.md`, and the book's relative links
into the repo (one more `../`; `private/scripts/check_book.py` reports them).

### Phase 2 — Scrub public files and add the leak guard

Work from `--verbose` output, highest-count files first. Per file choose one:

- **Scrub in place** — source code and public docs. Strip `B-nnn` tokens but keep the
  explanation (`// B-906: live adapter` → `// Live adapter`; `(B-123, B-456)` → nothing).
  Use a one-off codemod in the session folder, review the diff, never blind-replace.
- **Assign to the lab** — internal artifacts with no public value: `docs/archive/**`,
  internal roadmaps (e.g. the five-year execution plan), audits, the claim-evidence ledger,
  `scripts/content-shrink-allowlist.txt`. Phase 3's export map records this.
- **Replace with an overlay** — files the public needs a curated version of: `CHANGELOG.md`
  (fresh public 1.0.0 history), `README.md`/`docs/README.md` if scrubbing is noisier than
  rewriting, `.github/FUNDING.yml`. Overlays live in `private/go-live/overlays/<repo>/` and
  are leak-scanned too.

Categories: `review-archive` (doctoral-review wording, defense archive links), `business`
(business docs, paid offerings, monetization), `book` (book links/title), `backlog-id`.
Finally add `scripts/check_public_leaks.py` (neutral wording, `--self-test`, scans tracked
files, honours the export map when present) and wire it into `ci.yml` and `check_all.py`.

### Phase 3 — Decouple apps/tools/screenshots and author the export map

1. Copy a small widget showcase (button, label, text input, list, layout, dialog) into
   `crates/nrg/examples/gui_widget_*.rs`; update `scripts/check_example_coverage.py`.
2. `git mv docs/screenshots apps/screenshots` and `docs/screenshot-gallery.md` →
   `apps/screenshot-gallery.md`; fix `update_screenshot_gallery.py`, capture scripts,
   `verify_screenshot_manifest.sh`, and the MCP `gallery_verify` tool.
3. Make `tools/*/Cargo.toml` use `workspace = true` instead of `path = "../../crates/…"`
   (including the `nrg_shim`/`native-gui-rs` compat crate — decide core vs tools).
4. Write `private/go-live/export-map.json` — `{"repos": {"nrg": [...], "nrg-apps":
   [{"from": "apps/", "to": ""}, ...], "nrg-tools": [{"from": "tools/", "to": ""}],
   "nrg-template": [{"from": "starter-template/", "to": ""}], "lab": [...]}}`. Rules are
   exact paths, `dir/` prefixes, fnmatch globs, or relocations; lab-only content goes under `"lab"`. Every tracked file must
   match exactly once; classify `scripts/` into core hygiene, apps capture, tools, or lab.
5. Overlays per public repo: root `Cargo.toml` (nrg: crates-only workspace; nrg-apps and
   nrg-tools: their own workspace with `nrg = { git = "https://github.com/<org>/nrg" }`),
   `README.md`, `LICENSE`, `.github/workflows/ci.yml`, public `AGENTS.md`.
6. Governance for public `nrg` (root or overlay): `GOVERNANCE.md` (BDFL model: maintainer
   decides, path to a steering group later), `SECURITY.md` (private reporting via GitHub
   security advisories), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), and a DCO
   section in `CONTRIBUTING.md` requiring `Signed-off-by:` (enforced by the DCO GitHub app).
   **Ask the maintainer once** whether to switch to the Rust-standard `MIT OR Apache-2.0`
   dual license before the first public commit — relicensing later needs every
   contributor's consent.

### Phase 4 — Split the agent surface

Assign the lab-only skill folders (both `.agents/` and `.github/` trees),
`docs/guides/dev-cycle.md`, and backlog tooling to `"lab"` in the map. Scrub public skills,
`AGENTS.md`, `CONTRIBUTING.md`, `.github/agents/*` and `check_all.py` of references to the
backlog and lab-only skills. Write `private/AGENTS.md` (becomes the lab's root `AGENTS.md`:
backlog protocol, dev-cycle, book upkeep, submodule workflow). Make `tools/mcp` read the
backlog from `NRG_BACKLOG_PATH` and disable the backlog tools when it is unset, so public
`nrg-tools` never mentions the lab backlog.

### Phase 5 — Trial export

`python3 scripts/go_live_status.py --export /tmp/nrg-go-live` copies each public repo
(map + overlays) and leak-scans it; it must report `leaks=0` everywhere. Then in each
export: `git init -q`, `cargo build --all-targets`, `cargo test`, `cargo check --examples`.
For `nrg-apps`/`nrg-tools` point the git dep at the local export:
`cargo --config 'patch."https://github.com/<org>/nrg".nrg.path="/tmp/nrg-go-live/nrg/crates/nrg"' test`.
For `nrg`: `cargo package --workspace` (or `cargo publish --dry-run -p nrg-core`). Run a
secret scan (`gitleaks detect --no-git` if installed, otherwise grep for keys/tokens). When
all are green: `--mark trial-export --note "<summary>"` and commit the state file.

### Phase 6 — Cutover (confirmation required for each external step)

Prereqs: `gh` installed and `gh auth login`; the maintainer has created the organization in
the GitHub UI and you have run `python3 scripts/go_live_status.py --org <name>`. Re-run the
export at the final HEAD first. This repo is **not** renamed — it stays `chrisliebert/nrg`.

1. Org settings: require 2FA, default member permission *read*, the maintainer as sole owner.
2. `gh repo create <org>/<repo> --private` for nrg, nrg-apps, nrg-tools, nrg-template
   (private until phase 7).
3. Per export: `git init -b main && git add -A && git commit -m "Initial public release"`,
   add the remote, push `main`. Enable branch protection.
4. In the lab: `git rm -r` every path the map assigns to public repos, then
   `git submodule add git@github.com:<org>/<repo>.git <repo>` for all four; move
   `private/AGENTS.md` to the root; add `.cargo/config.toml` with
   `[patch."https://github.com/<org>/nrg"] nrg = { path = "nrg/crates/nrg" }`;
   symlink public skills from `nrg/.agents/skills/*` into the lab's `.agents/skills/`; set
   `NRG_BACKLOG_PATH` in the lab's `.vscode/mcp.json`; give the lab its own CI.
5. From now on, library changes are PRs to `nrg`; the lab bumps submodule pointers.

### Phase 7 — Final review and flip public

Fresh-clone each public repo to a temp dir and run
`python3 scripts/go_live_status.py --scan-root <clone>` (must be 0), a secret scan, and a
README/LICENSE/links review. Then `--mark final-scan`. With confirmation:
`gh repo edit <org>/<repo> --visibility public --accept-visibility-change-consequences`
for the four public repos. `chrisliebert/nrg` (the lab) stays private.

### Phase 8 — Publish crates

With confirmation, `cargo login`, then publish in dependency order, waiting for each to
index: `nrg-core` → `nrg-mock` → `nrg-gtk`, `nrg-win32`, `nrg-cocoa` → `nrg`. Check docs.rs.
Add a crates.io owner team (`cargo owner --add github:<org>:<team>`) so ownership is not tied
only to a personal account and can move to a future legal entity.
Switch `nrg-apps`/`nrg-tools` from the git dep to `nrg = "1.0"`, switch `nrg-template`
to the crates.io release, then `--mark template-on-crates-io`. Announce.

## Output

End every run with:

- **Phase**: N — title (backlog row id, claimed/done)
- **This session**: what changed + check deltas
- **Verification**: commands + pass/fail
- **Next**: the single next action, or the exact commands awaiting your confirmation
