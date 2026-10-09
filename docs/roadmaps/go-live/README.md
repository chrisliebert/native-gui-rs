# Native GUI Go-Live Package

> **Status:** Planning baseline (2026-10-05) · **Owner:** maintainer · **Mode:** architect
>
> This directory is the consolidated go-live plan for taking `native-gui` public on GitHub and
> publishing 1.0.0 to crates.io. Its locked decisions and plan are authoritative for
> strategy; the [`go-live` skill](../../../.agents/skills/go-live/SKILL.md) is the
> executable runbook, and [`scripts/go_live_status.py`](../../../scripts/go_live_status.py)
> is authoritative for the detected phase and repository state. Keep all three in sync
> when decisions or phase gates change.

## What is in this package

| File | Purpose |
|---|---|
| [`go-live-plan.md`](go-live-plan.md) | The consolidated 8-phase plan: current state, per-phase actions, the crates.io 1.0.0 publication workstream, and the release-announcement plan. |
| [`risk-assessment.md`](risk-assessment.md) | Risk register: likelihood/impact, owners, mitigations, and kill/rollback criteria. |
| [`five-year-outlook.md`](five-year-outlook.md) | 2026–2031 outlook consolidating the three existing five-year plans, rebaselined around the go-live event. |
| [`legal-review-package.md`](legal-review-package.md) | Gap checklist + drafts for qualified counsel to finalize (EULA, CLA, license, trademark, privacy, funding). |
| [`release-announcement.md`](release-announcement.md) | Announcement plan: press release, launch post, social copy, and channel sequencing. |

## Locked decisions (2026-10-05, maintainer)

These are the current maintainer decisions. Change them here first, then update the
executable skill, state detector, and affected supporting documents in the same change.

1. **Option A** — the public `native-gui` repo is canonical for library code. External PRs land
   there; the existing private lab consumes it as a submodule.
2. **Strip backlog ids** (`B-nnn`) from everything public — code comments, docs, manifests.
3. **Screenshots leave core** — the gallery and `docs/screenshots/` move to `native-gui-apps`.
4. **Agent surface splits** — public repos keep a scrubbed `AGENTS.md` and the generic
   skills; the lab keeps `phd-review`, `dev-cycle`, `dispatch-wave`, `gallery-review`,
   `book-update`, `go-live`.
5. **The book is private** (possible commercial publication). No public file may link to it,
   name it, or mention the review archive.
6. **Keep `chrisliebert/native-gui-rs` private and unchanged.** Do not rename or transfer this
   repository; public repositories are created under a separately selected GitHub org.
   Candidate org names are `native-gui-project` and `native-gui-foundation`; neither is selected yet.
7. **Publish 1.0.0 to crates.io as part of go-live** (PRD goal 2.1).
8. **Legal is a review package for counsel**, not a self-service legal opinion. MIT is
   the current license; the maintainer must resolve the MIT-only versus
   `MIT OR Apache-2.0` choice before the first public snapshot.

## Target topology

| Repo | Visibility | Contents |
|---|---|---|
| `native-gui` | public | `crates/*` (core, mock, gtk, win32, cocoa), a few `gui_widget_*` examples in `crates/native-gui/examples/`, public docs (reference, guides, platforms, decisions, quality), core CI and hygiene scripts |
| `native-gui-apps` | public | `apps/native-gui-examples` (+ `common/`), `apps/native-gui-builder` (WYSIWYG), screenshots + gallery, capture scripts |
| `native-gui-tools` | public | `tools/mcp`, `tools/python-mcp-server`, `tools/size-probe` |
| `native-gui-template` | public | `starter-template` (cargo-generate) |
| `chrisliebert/native-gui-rs` (lab) | **private, unchanged** | everything else: `private/` (book, reviews, business, marketing, blog), backlog + archive, lab-only skills, this skill and script; the four public repos as submodules; `.cargo/config.toml` `[patch]` pointing git deps at the local `native-gui/` submodule |

## Phase map (from `scripts/go_live_status.py`)

| Phase | Key | Title |
|---|---|---|
| 1 | `quarantine` | Quarantine private material under `private/` |
| 2 | `scrub` | Scrub public files and add the leak guard |
| 3 | `decouple` | Decouple apps/tools/screenshots and author the export map |
| 4 | `agents` | Split the agent surface (public vs lab-only) |
| 5 | `trial` | Trial export of every public repo |
| 6 | `cutover` | Create org repos, push snapshots, wire submodules into the unchanged private lab |
| 7 | `public` | Final review and flip public repos to public |
| 8 | `publish` | Publish crates and point the template at crates.io |

**Planning baseline (2026-10-05):** Phase 1 was not started at document creation. This is
historical context, not live status; detect the current state with the script before
acting. At that baseline, no `private/` directory existed;
`book/`, `docs/defense/`, `docs/business/`, `docs/marketing/`, `blog/`, and the
book/audiobook scripts are all still at the repo root. The `go-live` skill's Phase 1
runbook is the first executable chunk.

## How to drive this

```bash
# Detect where the split stands (phases 1-5 need no network):
python3 scripts/go_live_status.py --offline --verbose

# Once phase 6+, drop --offline to probe GitHub / crates.io:
python3 scripts/go_live_status.py --verbose
```

Every invocation of the `go-live` skill: detects the current phase, does **one bounded
chunk** of that phase, keeps the monorepo green, and reports the single next action.
This package defines the strategy and decisions; the skill defines the *how*. The status
script, not this static document, determines current phase and completion.

## Guardrails

- **Ask for explicit confirmation** before any external or irreversible step: renaming/
  creating GitHub repos, removing public-assigned paths during cutover, pushing a
  snapshot, changing visibility, changing crates.io ownership, or publishing crates.
  Show the exact command for the next bounded operation, then stop.
- Never use destructive git (`reset --hard`, `checkout --`, `restore`, force-push). Moves
  use `git mv` so history follows the file.
- Never delete private material — it moves to `private/` (phase 1) or stays in the lab.
- When unsure whether content is public, treat it as lab-only.
