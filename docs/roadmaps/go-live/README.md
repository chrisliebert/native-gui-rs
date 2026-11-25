# Native GUI Go-Live Package

> **Status:** Single-repository launch plan (updated 2026-11-24) · **Owner:** maintainer
>
> This directory holds the consolidated go-live plan for making `chrisliebert/native-gui-rs`
> public on GitHub and publishing `1.0.0` to crates.io. *The Native Contract* book already
> lives in its own separate repository (`../the-native-contract`), so no multi-repo code
> split is performed here.
>
> This package defines strategy and gates; the [`go-live` skill](../../../.agents/skills/go-live/SKILL.md)
> is the executable runbook; and [`scripts/go_live_status.py`](../../../scripts/go_live_status.py)
> reports live repository and crates.io status. Keep all three synchronized when gates change.

## What is in this package

| File | Purpose |
|---|---|
| [`go-live-plan.md`](go-live-plan.md) | The consolidated 3-phase single-repo plan: readiness gates, public repository flip, and crates.io `1.0.0` publication. |
| [`risk-assessment.md`](risk-assessment.md) | Risk register: likelihood/impact, owners, mitigations, and rollback criteria for public launch and crates.io publish. |
| [`five-year-outlook.md`](five-year-outlook.md) | 2026–2031 outlook rebaselined around open-source launch and adoption. |
| [`legal-review-package.md`](legal-review-package.md) | Gap checklist and drafts for qualified counsel (core MIT license vs future commercial EULA, CLA, governance, trademark, privacy, funding). |
| [`release-announcement.md`](release-announcement.md) | Announcement plan: launch blog post, press/social copy, proof points, and channel sequencing. |

## Decisions

1. **Single public monorepo (`chrisliebert/native-gui-rs`)** — `crates/`, `apps/`, `tools/`,
   `starter-template/`, `docs/`, and `.github/` stay together in one repository.
2. **Book already split out** — *The Native Contract* lives in its sibling repository
   (`../the-native-contract`), separate from the open-source codebase.
3. **License** — workspace crates use `MIT` (`LICENSE` and per-crate `LICENSE` files). Counsel
   reviews contributor terms (CLA) and trademark/funding notices prior to commercial expansion.
4. **Publish `1.0.0` to crates.io in dependency order** — `native-gui-core`,
   `native-gui-host`, `native-gui-mock`, `native-gui-gtk`, `native-gui-win32`,
   `native-gui-cocoa`, `native-gui-showcase`, `native-gui-tui`, `native-gui-web`,
   and `native-gui`.

## Phase map (from `scripts/go_live_status.py`)

| Phase | Key | Title |
|---|---|---|
| 1 | `readiness` | Verify public readiness, governance, CI triggers, packaging, and hygiene |
| 2 | `public` | Complete final review (`--mark final-scan`) and flip `chrisliebert/native-gui-rs` public |
| 3 | `publish` | Publish crates (`1.0.0`) to crates.io and switch `starter-template` off git deps |

## How to drive this

```bash
# Detect local launch readiness (offline):
python3 scripts/go_live_status.py --offline --verbose

# Probe GitHub public status and crates.io publication:
python3 scripts/go_live_status.py --verbose
```

## Guardrails

- **Ask for explicit confirmation** before external or irreversible steps: making the repository
  public (`gh repo edit ... --visibility public`), `cargo login`, `cargo publish`, or adding
  crates.io owners.
- Never force-push or run destructive git commands.
- Keep verification and capability claims strictly backed by executed checks and `testing-matrix.md`.
