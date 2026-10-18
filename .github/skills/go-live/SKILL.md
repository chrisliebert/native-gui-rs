---
name: go-live
description: 'Resume and drive the Native GUI go-live: split this private monorepo into public Native GUI (core), native-gui-apps, native-gui-tools, native-gui-template repos under a GitHub organization, while this repository stays private as the lab (book, reviews, business, backlog). Detects the current phase with scripts/go_live_status.py, executes the next bounded chunk of that phase, and tells the user exactly what comes next. Use for "/go-live", "continue the go-live", "repo split", "make Native GUI public", "publish to crates.io", or "where are we on going public".'
argument-hint: '(none — detects the current phase) or a phase number to inspect'
---

# Go-live (repository split)

One command, resumable: every invocation detects where the split stands, does the next
safe chunk of work, and ends with a status report. **Detect, act, report — do not ask the
user questions except the explicit confirmations listed under Guardrails.**

The [Go-Live Package](../../../docs/roadmaps/go-live/README.md) is authoritative for
strategy and locked decisions; its [consolidated plan](../../../docs/roadmaps/go-live/go-live-plan.md)
defines phase scope and cross-cutting gates. This skill is the executable procedure,
while [`go_live_status.py`](../../../scripts/go_live_status.py) is authoritative for
detected phase and repository state. Consult the [risk assessment](../../../docs/roadmaps/go-live/risk-assessment.md),
[legal review package](../../../docs/roadmaps/go-live/legal-review-package.md),
[release announcement plan](../../../docs/roadmaps/go-live/release-announcement.md),
and [five-year outlook](../../../docs/roadmaps/go-live/five-year-outlook.md) where
relevant. If a runbook step conflicts with a locked decision, stop and reconcile the
documents; do not follow a stale instruction.

## Decisions (locked 2026-10-05 by the maintainer)

1. **Option A** — the public `native-gui` repo is canonical for library code. External PRs land
   there; the lab (this repo) consumes it as a submodule.
2. **Strip backlog ids** (`B-nnn`) from everything public — code comments, docs, manifests.
3. **Screenshots leave core** — the gallery and `docs/screenshots/` move to `native-gui-apps`.
4. **Agent surface splits** — public repos keep a scrubbed `AGENTS.md` and the generic skills
   (`add-widget`, `test-matrix`, `cocoa-backend`, `macos-dev`, `macos-verify`); the lab keeps
   `phd-review`, `dev-cycle`, `dispatch-wave`, `gallery-review`, `book-update`, `go-live`.
5. **The book is private** (possible commercial publication). No public file may link to it,
   name it, or mention the review archive.

6. **This repository stays the private lab** (2026-10-05): `chrisliebert/native-gui-rs` keeps its
   name, history, and visibility. Nothing is renamed or transferred.
7. **Public repos live under a GitHub organization** (candidates `native-gui-project`,
   `native-gui-foundation`; recorded with `--org`). "Foundation" is reserved for the display
   name only once a legal entity or fiscal host exists.

Public repos start from a **fresh snapshot commit**, never filtered history: older revisions
of public files contain review links and backlog ids. Full history stays private here.

## Target topology

| Repo | Visibility | Contents |
|---|---|---|
| `native-gui` | public | `crates/*` (core, mock + `e2e` feature, gtk, win32, cocoa), a few `gui_widget_*` examples in `crates/native-gui/examples/`, public docs (reference, guides, platforms, decisions, quality), core CI and hygiene scripts |
| `native-gui-apps` | public | `apps/native-gui-examples` (+ `common/`), `apps/native-gui-builder` (WYSIWYG), screenshots + gallery, capture scripts |
| `native-gui-tools` | public | `tools/mcp`, `tools/python-mcp-server`, `tools/size-probe` |
| `native-gui-template` | public | `starter-template` (cargo-generate) |
| lab = `chrisliebert/native-gui-rs` (this repo) | **private** | everything else: `private/` (book, reviews, business, marketing, blog), backlog + archive, lab-only skills, this skill and script; the four public repos as submodules; `.cargo/config.toml` `[patch]` pointing git deps at the local `native-gui/` submodule |

## Every invocation

1. Detect state from the script, not the plan's dated baseline: run
   `python3 scripts/go_live_status.py --offline --verbose` in phases 1–5; from phase 6
   onward run `python3 scripts/go_live_status.py --verbose` without `--offline`. Read the
   reported current phase and failing checks. At Phase 6, do not proceed until the
   maintainer has selected and created the GitHub org and recorded it with
   `python3 scripts/go_live_status.py --org <org>`. After cutover the script stays at the
   private lab root.
2. Ensure a backlog row exists for the current phase: query `docs/backlog.md` for an item
   starting `go-live phase N`; append one (P1, source `B-952`) if missing, then claim it
   with the backlog MCP tools. One phase row at a time.
3. Read the matching phase in the [consolidated plan](../../../docs/roadmaps/go-live/go-live-plan.md)
   and its risk/legal/announcement references below. Do **one bounded chunk** of the
   runbook — enough to make progress, small enough to verify. Respect all gates and
   current decisions in the Go-Live Package.
4. Keep the monorepo green after every chunk: `cargo test`, `cargo check --examples`,
   `cargo check -p native-gui-builder --all-targets`, `python3 scripts/check_all.py`, and on Linux
   `cargo check --features gtk --lib --examples`. Commit the verified chunk with the
   required Copilot co-author trailer.
5. Re-run the status script; when all checks for the phase pass, mark its backlog row
   done. Do not infer completion from a plan checkbox or checkpoint mark alone.
6. Report: current phase, what changed, verification results, meaningful status deltas,
   and the **single next action** — or the exact external commands awaiting confirmation.

## Guardrails

- **Ask for explicit confirmation in the current turn** before any external or irreversible
  step: creating GitHub repos, removing paths assigned to public repos from the lab,
  pushing snapshots, changing visibility, `cargo owner --add`, `cargo publish`, or
  `cargo login`. Show the exact command(s) for the next bounded operation, then stop.
  Do not run `gh auth login`; require the maintainer to authenticate beforehand.
- Never use destructive git (`reset --hard`, `checkout --`, `restore`, force-push). Moves use
  `git mv` so history follows the file.
- Never delete private material — it moves to `private/` (phase 1) or stays in the lab.
- When unsure whether content is public, treat it as lab-only.

## Phase runbook

### Phase 1 — Quarantine private material under `private/`

Plan: [Phase 1](../../../docs/roadmaps/go-live/go-live-plan.md#phase-1--quarantine-private-material-under-private).
Risk gate: [R-01](../../../docs/roadmaps/go-live/risk-assessment.md) — prevent private
material from entering any public snapshot.

`git mv` each path in `PRIVATE_MOVES` (see the script): `book/` → `private/book/`,
`docs/defense/` → `private/defense/`, `docs/business/` and `docs/customer-validation.md` →
`private/business/`, `docs/marketing/` → `private/marketing/`, `blog/` → `private/blog/`,
and the book/audiobook scripts → `private/scripts/`. Then repair everything that hard-codes
the old paths: the moved scripts' roots, `scripts/check_all.py`, `scripts/check_mojibake.py`
and other hygiene globs, `.github/workflows/ci.yml` (point the book steps at
`private/scripts/`), the `book-update` skill, `docs/README.md`, and the book's relative links
into the repo (one more `../`; `private/scripts/check_book.py` reports them).

### Phase 2 — Scrub public files and add the leak guard

Plan: [Phase 2 and workstream 2.1](../../../docs/roadmaps/go-live/go-live-plan.md#phase-2--scrub-public-files-and-add-the-leak-guard).
Risk gates: [R-01, R-05, R-13](../../../docs/roadmaps/go-live/risk-assessment.md).
Keep `docs/roadmaps/go-live/**` assigned to the private lab in the Phase 3 export map;
its legal, business, and internal repository-split content is not public documentation.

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

Plan: [Phase 3 and workstreams 2.2–2.4](../../../docs/roadmaps/go-live/go-live-plan.md#phase-3--decouple-appstoolsscreenshots-and-author-the-export-map).
Supporting gates: [legal review](../../../docs/roadmaps/go-live/legal-review-package.md),
[R-08](../../../docs/roadmaps/go-live/risk-assessment.md). Before creating the first
public snapshot, obtain and record the maintainer's choice of MIT-only or
`MIT OR Apache-2.0`; stop if undecided. The public org must also be selected before
Phase 6, not guessed from candidate names.

1. Copy a small widget showcase (button, label, text input, list, layout, dialog) into
   `crates/native-gui/examples/gui_widget_*.rs`; update `scripts/check_example_coverage.py`.
2. `git mv docs/screenshots apps/screenshots` and `docs/screenshot-gallery.md` →
   `apps/screenshot-gallery.md`; fix `update_screenshot_gallery.py`, capture scripts,
   `verify_screenshot_manifest.sh`, and the MCP `gallery_verify` tool.
3. Make `tools/*/Cargo.toml` use `workspace = true` instead of `path = "../../crates/…"`
   (including the `native_gui_shim`/`native-gui-rs` compat crate — decide core vs tools).
4. Write `private/go-live/export-map.json` — `{"repos": {"native-gui": [...], "native-gui-apps":
   [{"from": "apps/", "to": ""}, ...], "native-gui-tools": [{"from": "tools/", "to": ""}],
   "native-gui-template": [{"from": "starter-template/", "to": ""}], "lab": [...]}}`. Rules are
   exact paths, `dir/` prefixes, fnmatch globs, or relocations; lab-only content goes under `"lab"`. Every tracked file must
   match exactly once; classify `scripts/` into core hygiene, apps capture, tools, or lab.
5. **Classify each app/example by license intent before it enters the export map.** For every
   `apps/native-gui-examples/examples/gui_*` and `mock_*` twin (and each app-style demo),
   decide one of:
   - **MIT (public):** ships in `native-gui-apps` under the public license (MIT-only or
     `MIT OR Apache-2.0`, whichever the maintainer locked in step 7). These are reference
     implementations and the WYSIWYG builder template.
   - **Reserved for sale (lab-only):** stays out of all public repos. Assign it to `"lab"` in
     the export map so it never appears in a public snapshot. These are the apps you may try
     to sell outright under a separate commercial license (e.g. a time-tracking/invoicing app,
     a POS, a vertical B2B tool). Do not mix MIT-licensed and for-sale code in the same
     public crate or example folder.
   Record the decision in `private/go-live/app-license-intent.json` (schema: `{"apps": {
   "<example-name>": "mit" | "commercial", ...}}`) and keep it in `private/` (lab-only).
   Cross-check: no `"commercial"` app may appear under `"native-gui-apps"` in the export map,
   and no public `LICENSE` may cover commercial-only code.
6. Overlays per public repo: root `Cargo.toml` (native-gui: crates-only workspace; native-gui-apps and
   native-gui-tools: their own workspace with `native-gui = { git = "https://github.com/<org>/native-gui" }`),
   `README.md`, `LICENSE`, `.github/workflows/ci.yml`, public `AGENTS.md`.
7. Governance for public `native-gui` (root or overlay): `GOVERNANCE.md` (BDFL model: maintainer
   decides, path to a steering group later), `SECURITY.md` (private reporting via GitHub
   security advisories), `CODE_OF_CONDUCT.md` (Contributor Covenant 2.1), and a DCO
   section in `CONTRIBUTING.md` requiring `Signed-off-by:` (enforced by the DCO GitHub app).
   **Ask the maintainer once** whether to keep MIT-only or switch to `MIT OR Apache-2.0`
   before the first public snapshot. Record the decision in the Go-Live Package, then
   synchronize crate manifests, `LICENSE` files, overlays, and counsel review. This is a
   hard gate; do not create or push public snapshots while undecided.

### Phase 4 — Split the agent surface

Plan: [Phase 4](../../../docs/roadmaps/go-live/go-live-plan.md#phase-4--split-the-agent-surface).
Keep the full Go-Live Package assigned to `lab` in the export map.

Assign the lab-only skill folders (both `.agents/` and `.github/` trees),
`docs/guides/dev-cycle.md`, and backlog tooling to `"lab"` in the map. Scrub public skills,
`AGENTS.md`, `CONTRIBUTING.md`, `.github/agents/*` and `check_all.py` of references to the
backlog and lab-only skills. Write `private/AGENTS.md` (becomes the lab's root `AGENTS.md`:
backlog protocol, dev-cycle, book upkeep, submodule workflow). Make `tools/mcp` read the
backlog from `NATIVE_GUI_BACKLOG_PATH` and disable the backlog tools when it is unset, so public
`native-gui-tools` never mentions the lab backlog.

### Phase 5 — Trial export

Plan: [Phase 5](../../../docs/roadmaps/go-live/go-live-plan.md#phase-5--trial-export).
Risk gates: [R-01, R-08, R-12](../../../docs/roadmaps/go-live/risk-assessment.md).

`python3 scripts/go_live_status.py --export /tmp/native-gui-go-live` copies each public repo
(map + overlays) and leak-scans it; it must report `leaks=0` everywhere. Then in each
export: `git init -q`, `cargo build --all-targets`, `cargo test`, `cargo check --examples`.
For `native-gui-apps`/`native-gui-tools` point the git dep at the local export:
`cargo --config 'patch."https://github.com/<org>/native-gui".native-gui.path="/tmp/native-gui-go-live/native-gui/crates/native-gui"' test`.
For `native-gui`: `cargo package --workspace` (or `cargo publish --dry-run -p native-gui-core`). Run a
secret scan (`gitleaks detect --no-git` if installed, otherwise grep for keys/tokens). When
all are green: `--mark trial-export --note "<summary>"` and commit the state file.

### Phase 6 — Cutover (confirmation required for each external step)

Plan: [Phase 6](../../../docs/roadmaps/go-live/go-live-plan.md#phase-6--cutover-confirmation-required-for-each-external-step).
Risk gate: [R-06](../../../docs/roadmaps/go-live/risk-assessment.md). Keep this repository
(`chrisliebert/native-gui-rs`) private and unchanged; create public repos under the selected org.
The organization name is not yet selected. Never rename this repository.

Prereqs: `gh` installed and authenticated; the maintainer has selected and created the
organization in the GitHub UI and recorded it with
`python3 scripts/go_live_status.py --org <org>`. Candidate names are `native-gui-project` and
`native-gui-foundation`; neither is selected. Stop if the org is unset. Re-run the export at the
final HEAD first. This repo is **not** renamed — it stays `chrisliebert/native-gui-rs`.

1. Org settings: require 2FA, default member permission *read*, the maintainer as sole owner.
2. `gh repo create <org>/<repo> --private` for Native GUI, native-gui-apps, native-gui-tools, native-gui-template
   (private until phase 7).
3. Per export: `git init -b main && git add -A && git commit -m "Initial public release"`,
   add the remote, push `main`. Enable branch protection.
4. After explicit confirmation, in the lab: `git rm -r` only the paths the verified
   export map assigns to public repos (never lab/private paths), then
   `git submodule add git@github.com:<org>/<repo>.git <repo>` for all four; move
   `private/AGENTS.md` to the root; add `.cargo/config.toml` with
   `[patch."https://github.com/<org>/native-gui"] native-gui = { path = "native-gui/crates/native-gui" }`;
   symlink public skills from `native-gui/.agents/skills/*` into the lab's `.agents/skills/`; set
   `NATIVE_GUI_BACKLOG_PATH` in the lab's `.vscode/mcp.json`; give the lab its own CI.
5. From now on, library changes are PRs to `native-gui`; the lab bumps submodule pointers.

### Phase 7 — Final review and flip public

Plan: [Phase 7 and workstreams 2.2–2.5](../../../docs/roadmaps/go-live/go-live-plan.md#phase-7--final-review-and-flip-public).
Risk gates: [R-01, R-03, R-05, R-07, R-10, R-13](../../../docs/roadmaps/go-live/risk-assessment.md).
Use the [legal review package](../../../docs/roadmaps/go-live/legal-review-package.md)
for counsel gates. EULA finalization gates the later Premium offering, not the open-source
public flip. Prepare the announcement here; do not publish it until Phase 8.

Fresh-clone each public repo to a temp dir and run
`python3 scripts/go_live_status.py --scan-root <clone>` (must be 0), a secret scan, and a
README/LICENSE/links review. Then `--mark final-scan`. With confirmation:
`gh repo edit <org>/<repo> --visibility public --accept-visibility-change-consequences`
for the four public repos. `chrisliebert/native-gui-rs` (the lab) stays private.

### Phase 8 — Publish crates

Plan: [Phase 8](../../../docs/roadmaps/go-live/go-live-plan.md#phase-8--publish-crates-the-100-capstone).
Risk gate: [R-02](../../../docs/roadmaps/go-live/risk-assessment.md). Follow the
[release sequence](../../../docs/roadmaps/go-live/release-announcement.md) only after
all six crates are published and verified.

After explicit confirmation for each external command, `cargo login`, then publish in
dependency order, waiting for each to index: `native-gui-core` → `native-gui-mock` → `native-gui-gtk`,
`native-gui-win32`, `native-gui-cocoa` → `native-gui`. Check docs.rs. With confirmation, add a crates.io
owner team (`cargo owner --add github:<org>:<team>`) so ownership is not tied only to a
personal account and can move to a future legal entity.
Switch `native-gui-apps`/`native-gui-tools` from the git dep to `native-gui = "1.0"`, switch `native-gui-template`
to the crates.io release, then `--mark template-on-crates-io`. Announce.

## Output

End every run with:

- **Phase**: N — title (backlog row id, claimed/done)
- **This session**: what changed + check deltas
- **Verification**: commands + pass/fail
- **Next**: the single next action, or the exact commands awaiting your confirmation
