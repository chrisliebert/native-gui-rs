# Native GUI Go-Live Plan (Consolidated)

> **Status:** Planning baseline (2026-10-05) · **Builds on:** the `go-live` skill +
> [`scripts/go_live_status.py`](../../../scripts/go_live_status.py)
>
> This is the consolidated, phase-by-phase plan for taking `native-gui` public on GitHub and
> publishing 1.0.0 to crates.io. It defines strategy and sequencing; the
> [`go-live` skill](../../../.agents/skills/go-live/SKILL.md) is the executable runbook,
> and [`scripts/go_live_status.py`](../../../scripts/go_live_status.py) detects live
> phase state. The locked decisions in the package README govern; keep this plan, skill,
> and status detector synchronized when changing them.

---

## 0. Current state (2026-10-05)

| Fact | Evidence |
|---|---|
| Single private monorepo at `chrisliebert/native-gui-rs`, branch `main` | `.git/config` |
| **Phase 1 not started** — no `private/` directory; `book/`, `docs/defense/`, `docs/business/`, `docs/marketing/`, `blog/`, and the book/audiobook scripts are all at the repo root | `list_files` of repo root |
| Workspace version is already `1.0.0` | [`Cargo.toml`](../../../Cargo.toml) `[workspace.package]` |
| `CHANGELOG.md` still reads `[Unreleased]` + `[0.1.1]` + `[0.1.0]` — **not** reconciled to 1.0.0 | [`CHANGELOG.md`](../../../CHANGELOG.md) |
| Not yet on crates.io (README says install-from-git) | [`README.md`](../../../README.md) |
| `ADOPTERS.md` lists 3 internal examples as "production apps" | [`ADOPTERS.md`](../../../ADOPTERS.md) |
| `EULA-DRAFT.md` is a draft with placeholders (`[STATE/JURISDICTION]`, `[ARBITRATION BODY]`, `legal@[domain]`, `[URL]`) | [`docs/business/EULA-DRAFT.md`](../../../docs/business/EULA-DRAFT.md) |
| No `SECURITY.md`, no `CODE_OF_CONDUCT.md`, no standalone CLA | repo root listing |
| `FUNDING.yml` present (`github: [chrisliebert]`) but Sponsors onboarding unverified | [`.github/FUNDING.yml`](../../../.github/FUNDING.yml) |
| PRD says 26 widgets; README says 32 (drift) | [`prd.md`](../../../prd.md) vs [`README.md`](../../../README.md) |
| `launch-blog-post.md` marked "Historical draft (2026-09-17)" | [`docs/business/launch-blog-post.md`](../../../docs/business/launch-blog-post.md) |

**Implication:** the go-live work is dominated by the repository split (phases 1–7)
before any `cargo publish` (phase 8). The crates.io 1.0.0 publication is the *capstone*,
not the first step.

---

## 1. The 8-phase plan

Each phase below states: **goal**, **concrete actions** (the bounded chunks the skill
executes), **verification**, and **exit criteria** (what flips the phase to done in
`go_live_status.py`).

### Phase 1 — Quarantine private material under `private/`

**Goal:** move every lab-only path out of the public surface so later phases only ever
touch public files.

**Actions (one bounded chunk each):**
1. `git mv` each path in `PRIVATE_MOVES` (see the script):
   - `book/` → `private/book/`
   - `docs/defense/` → `private/defense/`
   - `docs/business/` → `private/business/`
   - `docs/customer-validation.md` → `private/business/customer-validation.md`
   - `docs/marketing/` → `private/marketing/`
   - `blog/` → `private/blog/`
   - book/audiobook scripts → `private/scripts/`
2. Repair everything that hard-codes the old paths:
   - the moved scripts' roots
   - [`scripts/check_all.py`](../../../scripts/check_all.py), [`scripts/check_mojibake.py`](../../../scripts/check_mojibake.py) and other hygiene globs
   - [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) (point the book steps at `private/scripts/`)
   - the `book-update` skill
   - [`docs/README.md`](../../../docs/README.md)
   - the book's relative links into the repo (one more `../`; `private/scripts/check_book.py` reports them)

**Verification:** `python3 scripts/go_live_status.py --offline --verbose` shows Phase 1
checks passing; `cargo test`, `cargo check --examples`, `python3 scripts/check_all.py`
all green.

**Exit criteria:** all `PRIVATE_MOVES` paths exist under `private/` and no public CI
references the old paths.

---

### Phase 2 — Scrub public files and add the leak guard

**Goal:** remove every lab-only reference from public files and install a permanent
guard so they cannot return.

**Leak categories (from the script):** `review-archive` (doctoral-review wording,
defense-archive links), `business` (business docs, paid offerings, monetization),
`book` (book links/title), `backlog-id` (`B-nnn`).

**Actions (work from `--verbose` output, highest-count files first; per file choose one):**
- **Scrub in place** — source code and public docs. Strip `B-nnn` tokens but keep the
  explanation (`// B-906: live adapter` → `// Live adapter`; `(B-123, B-456)` → nothing).
  Use a one-off codemod in the session folder, review the diff, never blind-replace.
- **Assign to the lab** — internal artifacts with no public value: `docs/archive/**`,
  internal roadmaps (including `docs/roadmaps/go-live/**` and the five-year execution
  plan), audits, the claim-evidence ledger, `scripts/content-shrink-allowlist.txt`.
  Phase 3's export map records this; classify the go-live package under `"lab"` because
  its detailed legal, business, and repository-split material is not public documentation.
- **Replace with an overlay** — files the public needs a curated version of:
  `CHANGELOG.md` (fresh public 1.0.0 history), `README.md`/`docs/README.md` if scrubbing
  is noisier than rewriting, `.github/FUNDING.yml`. Overlays live in
  `private/go-live/overlays/<repo>/` and are leak-scanned too.

**Final action:** add `scripts/check_public_leaks.py` (neutral wording, `--self-test`,
scans tracked files, honours the export map when present) and wire it into `ci.yml` and
`check_all.py`.

**Verification:** `go_live_status.py --offline --verbose` shows all four leak categories
at zero in public files; the leak guard exists and runs in CI.

**Exit criteria:** no `review-archive`/`business`/`book`/`backlog-id` references in
public files; leak guard present and wired into CI.

> **Note for the legal package:** the `CHANGELOG.md` overlay (fresh public 1.0.0 history)
> is authored here. It must reconcile the current `[Unreleased]`/`[0.1.1]`/`[0.1.0]`
> entries into a single, honest `1.0.0` release entry. See
> [`legal-review-package.md`](legal-review-package.md) §License & versioning.

---

### Phase 3 — Decouple apps/tools/screenshots and author the export map

**Goal:** make each public repo buildable standalone and define exactly which file goes
where.

**Actions:**
1. Copy a small widget showcase (button, label, text input, list, layout, dialog) into
   `crates/native-gui/examples/gui_widget_*.rs`; update
   [`scripts/check_example_coverage.py`](../../../scripts/check_example_coverage.py).
2. `git mv docs/screenshots apps/screenshots` and `docs/screenshot-gallery.md` →
   `apps/screenshot-gallery.md`; fix `update_screenshot_gallery.py`, capture scripts,
   `verify_screenshot_manifest.sh`, and the MCP `gallery_verify` tool.
3. Make `tools/*/Cargo.toml` use `workspace = true` instead of
   `path = "../../crates/…"` (including the `native_gui_shim`/`native-gui-rs` compat crate —
   decide core vs tools).
4. Write `private/go-live/export-map.json` — `{"repos": {"native-gui": [...], "native-gui-apps":
   [{"from": "apps/", "to": ""}, ...], "native-gui-tools": [{"from": "tools/", "to": ""}],
   "native-gui-template": [{"from": "starter-template/", "to": ""}], "lab": [...]}}`.
   Rules are exact paths, `dir/` prefixes, fnmatch globs, or relocations. **Every
   tracked file must match exactly once**; classify `scripts/` into core hygiene, apps
   capture, tools, or lab.
5. Overlays per public repo: root `Cargo.toml` (native-gui: crates-only workspace; native-gui-apps and
   native-gui-tools: their own workspace with `native-gui = { git = "https://github.com/<org>/native-gui" }`),
   `README.md`, `LICENSE`, `.github/workflows/ci.yml`, public `AGENTS.md`.

**Verification:** `go_live_status.py --offline --verbose` shows no relative path deps
into `crates/`, core keeps widget examples, screenshots moved out, export map assigns
every tracked file once, and standalone `Cargo.toml` overlays exist.

**Exit criteria:** apps/tools have no relative path deps into `crates/`; export map is
complete and unambiguous; overlays authored.

---

### Phase 4 — Split the agent surface

**Goal:** public repos carry a scrubbed agent surface; the lab keeps its private
tooling.

**Actions:**
- Assign the lab-only skill folders (both `.agents/` and `.github/` trees),
  `docs/guides/dev-cycle.md`, `docs/roadmaps/go-live/**`, and backlog tooling to `lab` in the map.
- Scrub public skills, `AGENTS.md`, `CONTRIBUTING.md`, `.github/agents/*` and
  `check_all.py` of references to the backlog and lab-only skills.
- Write `private/AGENTS.md` (becomes the lab's root `AGENTS.md`: backlog protocol,
  dev-cycle, book upkeep, submodule workflow).
- Make `tools/mcp` read the backlog from `NATIVE_GUI_BACKLOG_PATH` and disable the backlog
  tools when it is unset, so public `native-gui-tools` never mentions the lab backlog.

**Verification:** `go_live_status.py --offline --verbose` shows public files never point
at the backlog or lab-only skills; `private/AGENTS.md` exists; MCP backlog path is
configurable.

**Exit criteria:** agent surface split; MCP backlog path configurable.

---

### Phase 5 — Trial export

**Goal:** prove every public repo builds and is leak-free before any external step.

**Actions:**
1. `python3 scripts/go_live_status.py --export /tmp/native-gui-go-live` copies each public repo
   (map + overlays) and leak-scans it; it must report `leaks=0` everywhere.
2. In each export: `git init -q`, `cargo build --all-targets`, `cargo test`,
   `cargo check --examples`.
3. For `native-gui-apps`/`native-gui-tools` point the git dep at the local export:
   `cargo --config 'patch."https://github.com/<org>/native-gui".native-gui.path="/tmp/native-gui-go-live/native-gui/crates/native-gui"' test`.
4. For `native-gui`: `cargo package --workspace` (or `cargo publish --dry-run -p native-gui-core`).
5. Run a secret scan (`gitleaks detect --no-git` if installed, otherwise grep for
   keys/tokens).
6. When all are green: `--mark trial-export --note "<summary>"` and commit the state
   file.

**Verification:** all four public repos build green and leak-free; secret scan clean.

**Exit criteria:** `trial-export` mark recorded.

---

### Phase 6 — Cutover (confirmation required for each external step)

**Goal:** create the real GitHub repos and wire the lab to consume them.

**Prereqs:** `gh` installed and authenticated; the maintainer has selected and created
the public GitHub organization and recorded it with
`python3 scripts/go_live_status.py --org <org>`. Re-run the export at the final HEAD
first. The private lab remains `chrisliebert/native-gui-rs`; do not rename or transfer it. If the
organization is not selected, stop before any Phase 6 external action.

**Actions (each external step requires explicit confirmation):**
1. Configure organization security (require 2FA, default member permission *read*, the
   maintainer as sole owner).
2. `gh repo create <org>/<repo> --private` for Native GUI, native-gui-apps, native-gui-tools,
   native-gui-template (private until phase 7).
3. Per export: `git init -b main && git add -A && git commit -m "Initial public release"`,
   add the remote, push `main`. Enable branch protection.
4. In the lab: remove from the lab worktree the paths the map assigns to public repos
   (never remove lab/private paths), then
   `git submodule add git@github.com:<org>/<repo>.git <repo>` for all four; move
   `private/AGENTS.md` to the root; add `.cargo/config.toml` with
   `[patch."https://github.com/<org>/native-gui"] native-gui = { path = "native-gui/crates/native-gui" }`;
   symlink public skills from `native-gui/.agents/skills/*` into the lab's `.agents/skills/`;
   set `NATIVE_GUI_BACKLOG_PATH` in the lab's `.vscode/mcp.json`; give the lab its own CI.
5. From now on, library changes are PRs to `native-gui`; the lab bumps submodule pointers.

**Verification:** `go_live_status.py` (no `--offline`) confirms this checkout is still
`chrisliebert/native-gui-rs`, records the selected org, and shows all four public repos as
submodules with remotes under that org.

**Exit criteria:** cutover complete; lab consumes the public repos as submodules.

---

### Phase 7 — Final review and flip public

**Goal:** a last clean-room check, then make the repos public.

**Actions:**
1. Fresh-clone each public repo to a temp dir and run
   `python3 scripts/go_live_status.py --scan-root <clone>` (must be 0), a secret scan,
   and a README/LICENSE/links review. Confirm the Phase 7 governance, legal, adopter,
   and funding gates in workstreams 2.2–2.4 and the counsel package.
2. `--mark final-scan`.
3. With confirmation:
   `gh repo edit <org>/<repo> --visibility public
   --accept-visibility-change-consequences` for the four public repos.
   `chrisliebert/native-gui-rs` stays private.

**Verification:** `go_live_status.py` shows all four `<org>` repos return HTTP 200 and
`chrisliebert/native-gui-rs` remains private; `final-scan` mark recorded.

**Exit criteria:** repos are public; lab stays private.

> Prepare public announcement assets at the flip, but publish the announcement only
> after Phase 8 makes 1.0.0 available on crates.io. See
> [`release-announcement.md`](release-announcement.md) for the sequencing.

---

### Phase 8 — Publish crates (the 1.0.0 capstone)

**Goal:** publish 1.0.0 to crates.io and point the template at it.

**Actions (with confirmation, `cargo login` first):**
1. Publish in dependency order, waiting for each to index:
   `native-gui-core` → `native-gui-mock` → `native-gui-gtk`, `native-gui-win32`, `native-gui-cocoa` → `native-gui`.
2. Check docs.rs.
3. Switch `native-gui-apps`/`native-gui-tools` from the git dep to `native-gui = "1.0"`.
4. Switch `native-gui-template` to the crates.io release.
5. `--mark template-on-crates-io`.
6. Announce (see [`release-announcement.md`](release-announcement.md)).

**Verification:** `go_live_status.py` shows all six crates return HTTP 200 on
crates.io and the `template-on-crates-io` mark is recorded.

**Exit criteria:** 1.0.0 is live on crates.io; the template depends on the crates.io
release.

---

## 2. Cross-cutting workstreams

These are not phases; they run alongside the phases and must be complete before the
relevant phase exits.

### 2.1 Version & changelog reconciliation (before Phase 2 overlay)

- Reconcile [`CHANGELOG.md`](../../../CHANGELOG.md) to a single honest `1.0.0` entry.
  The current `[Unreleased]` + `[0.1.1]` + `[0.1.0]` structure must collapse into the
  public 1.0.0 history overlay authored in Phase 2.
- Confirm [`Cargo.toml`](../../../Cargo.toml) `version = "1.0.0"` is the published version
  (it already is).
- Reconcile the PRD (26 widgets) vs README (32 widgets) drift so the public README and
  the claim-evidence ledger agree on the widget count.

### 2.2 Governance files (before Phase 7 flip)

Create the missing public governance files so the repos are not bare when they go
public:
- `SECURITY.md` — vulnerability disclosure policy (contact, scope, response SLA).
- `CODE_OF_CONDUCT.md` — contributor covenant (or equivalent).
- A standalone `CLA` (the EULA-DRAFT Appendix A is only a summary; counsel finalizes the
  real one — see [`legal-review-package.md`](legal-review-package.md)).
- `PULL_REQUEST_TEMPLATE.md` (currently absent from `.github/ISSUE_TEMPLATE/`).

### 2.3 Adopters & funding (before Phase 7 flip)

- [`ADOPTERS.md`](../../../ADOPTERS.md): decide whether the 3 internal examples stay listed
  (honestly labeled as first-party examples) or are removed so the file only lists real
  external adopters. PRD metric 7.2 requires ≥3 real production apps — do not overstate.
- [`FUNDING.yml`](../../../.github/FUNDING.yml): verify GitHub Sponsors onboarding is
  actually enabled before the repos go public, or remove the funding button so it does
  not 404. See [`legal-review-package.md`](legal-review-package.md) §Funding.

### 2.4 Legal (before Phase 7 flip)

- Complete the public-launch legal gates in the [counsel package](legal-review-package.md):
  confirm the selected core license, contributor terms, public governance and
  disclosure documents, trademark wording, privacy requirements, and funding terms.
- Resolve the maintainer's MIT-only versus `MIT OR Apache-2.0` choice before the first
  public snapshot. Counsel reviews the selected core license and confirms the boundary
  with any separate Premium offering is unambiguous in the public `LICENSE` and README.
- Finalizing the EULA placeholders is **not** a public-launch gate; defer the Premium
  offering until counsel completes the commercial-only items in §1.2 of the counsel
  package.

### 2.5 Announcement (prepare at Phase 7; publish after Phase 8)

- Refresh the press release and launch blog post (both currently stale/historical).
- Sequence the channel plan. See [`release-announcement.md`](release-announcement.md).

---

## 3. Sequencing summary

```mermaid
flowchart TD
    P1[Phase 1: Quarantine private material] --> P2[Phase 2: Scrub + leak guard]
    P2 --> P3[Phase 3: Decouple + export map]
    P3 --> P4[Phase 4: Split agent surface]
    P4 --> P5[Phase 5: Trial export]
    P5 --> P6[Phase 6: Cutover - create repos]
    P6 --> P7[Phase 7: Final review + flip public]
    P7 --> P8[Phase 8: Publish 1.0.0 to crates.io]

    W1[Version + changelog reconcile] -.-> P2
    W2[Governance files] -.-> P7
    W3[Adopters + funding] -.-> P7
    W4[Legal finalize] -.-> P7
    W5[Announcement] -.-> P7
    P8 --> ANN[Release announcement goes out]
```

**Critical path:** Phase 1 → 2 → 3 → 4 → 5 → 6 → 7 → 8. The cross-cutting workstreams
(2.1–2.5) are prerequisites for their target phase, not parallel to the whole.

---

## 4. Definition of done (go-live complete)

- [ ] All 8 phases show done in `go_live_status.py`.
- [ ] Four public repos live under the selected org and leak-free; `chrisliebert/native-gui-rs` stays private and unchanged.
- [ ] 1.0.0 published to crates.io (all six crates); docs.rs renders.
- [ ] `native-gui-template` depends on the crates.io release.
- [ ] Public `SECURITY.md`, `CODE_OF_CONDUCT.md`, CLA, PR template present.
- [ ] `ADOPTERS.md` and `FUNDING.yml` are honest and functional.
- [ ] Public-launch legal gates complete; do not offer Premium until the EULA is finalized by counsel.
- [ ] Press release + launch post published; channel plan executed.
- [ ] `CHANGELOG.md` public overlay reconciled to 1.0.0.
