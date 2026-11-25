# Native GUI Go-Live Plan (Consolidated)

> **Status:** Single-repository launch plan (updated 2026-11-24) · **Builds on:** the `go-live` skill +
> [`scripts/go_live_status.py`](../../../scripts/go_live_status.py)
>
> *The Native Contract* book already lives in its own repository (`../the-native-contract`).
> Everything in `chrisliebert/native-gui-rs` stays together in **one single public monorepo** —
> there is no multi-repo code/app/tool/template split, no submodule cutover, and no export-map
> relocation. The [`go-live` skill](../../../.agents/skills/go-live/SKILL.md) is the executable
> runbook, and [`scripts/go_live_status.py`](../../../scripts/go_live_status.py) detects live
> phase state automatically.

---

## 0. Current launch baseline

| Fact | Evidence |
|---|---|
| Single repository at `chrisliebert/native-gui-rs`, branch `main` | `.git/config` |
| *The Native Contract* book already separated in `../the-native-contract` | [`LICENSE`](../../../LICENSE) & [`docs/README.md`](../../README.md) |
| Workspace version unified at `1.0.0` across 10 publishable crates | [`Cargo.toml`](../../../Cargo.toml) `[workspace.package]` |
| Crate metadata, per-crate `LICENSE`/`README.md`, and self-contained showcase assets present | [`scripts/package-allowlist.txt`](../../../scripts/package-allowlist.txt) |
| Public governance files present (`LICENSE`, `GOVERNANCE.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `.github/PULL_REQUEST_TEMPLATE.md`) | Repo root + `.github/` |
| [`CHANGELOG.md`](../../../CHANGELOG.md) and [`ADOPTERS.md`](../../../ADOPTERS.md) reconciled for `1.0.0` honest status | [`CHANGELOG.md`](../../../CHANGELOG.md), [`ADOPTERS.md`](../../../ADOPTERS.md) |
| [`starter-template/Cargo.toml`](../../../starter-template/Cargo.toml) targets git during pre-publish testing and switches to crates.io `1.0` in Phase 3 | [`starter-template/Cargo.toml`](../../../starter-template/Cargo.toml) |
| [`FUNDING.yml`](../../../.github/FUNDING.yml) points to `github: [chrisliebert]` (Sponsors onboarding requires maintainer verification) | [`.github/FUNDING.yml`](../../../.github/FUNDING.yml) |
| PR/push triggers currently commented out in [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) | `.github/workflows/ci.yml` lines 4–8 |

**Implication:** removing the deprecated multi-repo split reduces go-live from an 8-phase
split operation to **3 clean, focused phases** centered on CI readiness, final public-repo
verification, and strict topological crates.io `1.0.0` publication.

---

## 1. The 3-phase single-repo plan

Each phase states: **goal**, **concrete actions** (bounded units executed via the
[`go-live` skill](../../../.agents/skills/go-live/SKILL.md)), **verification**, and **exit
criteria** checked by [`scripts/go_live_status.py`](../../../scripts/go_live_status.py).

### Phase 1 — Launch Readiness (`readiness`)

**Goal:** ensure the single repository builds cleanly across all profiles, passes local tests
and hygiene guards, packages every workspace crate cleanly, exposes complete governance and
contributor documentation, and enables automated public CI on pushes and pull requests.

**Actions:**
1. **Governance, licensing, and community health:**
   - Verify [`LICENSE`](../../../LICENSE) (MIT license, explicitly noting *The Native Contract*
     book resides in its own repository) matches all 10 per-crate `LICENSE` files.
   - Verify [`GOVERNANCE.md`](../../../GOVERNANCE.md), [`SECURITY.md`](../../../SECURITY.md),
     [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md), [`CONTRIBUTING.md`](../../../CONTRIBUTING.md),
     and [`.github/PULL_REQUEST_TEMPLATE.md`](../../../.github/PULL_REQUEST_TEMPLATE.md) are
     present, accurate, and contain zero broken internal links.
   - Verify [`ADOPTERS.md`](../../../ADOPTERS.md) clearly distinguishes first-party showcase apps
     from external production adopters (never over-claiming adoption).
   - Confirm `.github/FUNDING.yml` points to an onboarded GitHub Sponsors profile (or remove
     `.github/FUNDING.yml` before the public flip so the Sponsor button never 404s).
2. **CI triggers & full verification parity:**
   - Uncomment `push:` and `pull_request:` triggers in [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml)
     so external PRs and branch pushes run checks automatically.
   - Keep `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`,
     `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`, `guide_doctests`, `check_all.py`,
     `check_doc_drift.py`, `tools/size-probe`, and platform test suites green.
   - Refresh platform screenshots cleanly whenever UI/layout code changes (`linux` GTK4, `tui`,
     and cross-OS Windows/macOS captures on their respective runners).
3. **Standalone packaging & dependency audit:**
   - Run `python3 scripts/check_package_allowlist.py` (`10 crates`) and `cargo package --allow-dirty`
     to verify every crate packages standalone without missing assets (`crates/native-gui-showcase/assets/image.png`),
     uncommitted path dependencies, or missing `README.md`/`LICENSE` files.
   - Run secret/hygiene checks (`python3 scripts/go_live_status.py --scan-root . --verbose` and
     `gitleaks detect --no-git` if installed).

**Verification:** `python3 scripts/go_live_status.py --offline --verbose` reports all Phase 1
readiness checks green once `ci.yml` push/PR triggers are active.

**Exit criteria:** governance files present, all 10 crates ready with per-crate `README.md`/`LICENSE`,
zero detected secrets or workspace link breakage, and active push/PR CI triggers.

---

### Phase 2 — Final Review and Public GitHub Flip (`public`)

**Goal:** run a clean-room pre-public audit of `chrisliebert/native-gui-rs`, confirm branch
protection and community settings, and flip the GitHub repository to public visibility.

**Actions:**
1. **Final pre-flip validation sweep:**
   - Run full host test suites (`cargo test`, `cargo test -p native-gui-core --all-features`,
     `cargo test -p native-gui-examples --examples`, `cargo test -p native-gui-builder`,
     `cargo test -p native-gui-mcp`, `cargo test --doc`, `nextest` GTK lib suite, GTK integration tests).
   - Run `python3 scripts/check_all.py`, `python3 scripts/check_doc_drift.py`,
     `python3 scripts/audit_visual_glitches.py --lane all`, and `python3 scripts/visual_regression.py`
     for host-runnable lanes.
   - Run `python3 scripts/go_live_status.py --scan-root . --verbose` and inspect the output carefully.
   - Perform a manual pass over root `README.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, and screenshot
     gallery links to verify accurate claims, honest platform states, and zero internal artifacts.
2. **Record final pre-public scan checkpoint:**
   ```bash
   python3 scripts/go_live_status.py --mark final-scan --note "final review clean"
   ```
   Commit prepared release changes cleanly on `main` (only when ready to publish — never commit
   without verifying clean `git diff --check` and `git status`).
3. **Flip GitHub visibility (explicit maintainer confirmation required):**
   ```bash
   gh repo edit chrisliebert/native-gui-rs --visibility public --accept-visibility-change-consequences
   ```
4. **Post-flip GitHub configuration:**
   - Confirm branch protection on `main` requires CI status checks before merge.
   - Verify issue templates, PR template, Security Advisories, and optional Sponsor button render cleanly.
   - Confirm CI workflow runs green on the public `main` branch across Ubuntu, Windows, and macOS runners.

**Verification:** `python3 scripts/go_live_status.py` (online, without `--offline`) confirms
`chrisliebert/native-gui-rs` responds HTTP 200 publicly and `final-scan` mark is recorded.

**Exit criteria:** `chrisliebert/native-gui-rs` is public on GitHub, CI workflows run cleanly on
hosted OS runners, and no secrets or broken links appear.

---

### Phase 3 — Crates.io `1.0.0` Publication & Launch Announcement (`publish`)

**Goal:** publish all 10 workspace crates (`1.0.0`) to crates.io in dependency order, verify
`docs.rs` documentation rendering, update `starter-template/` to depend on crates.io `1.0`,
and publish the coordinated launch announcement.

**Actions (explicit confirmation required for `cargo login` and every `cargo publish`):**
1. **Dry-run publish verification:**
   - Confirm crate names on `https://crates.io/api/v1/crates/<name>` (risk R-14).
   - Verify `cargo package --list` and `cargo publish --dry-run` on workspace crates (`-p native-gui-core`, etc.).
2. **Strict topological publication order (pause after each tier until crates.io indexes):**
   - **Tier 1 (Foundation):**
     `cargo publish -p native-gui-core`
   - **Tier 2 (Host, Backends, Showcase):**
     `cargo publish -p native-gui-host`
     `cargo publish -p native-gui-mock`
     `cargo publish -p native-gui-gtk`
     `cargo publish -p native-gui-win32`
     `cargo publish -p native-gui-cocoa`
     `cargo publish -p native-gui-showcase`
   - **Tier 3 (TUI & Web Backends):**
     `cargo publish -p native-gui-tui`
     `cargo publish -p native-gui-web`
   - **Tier 4 (Top-level Umbrella Crate):**
     `cargo publish -p native-gui`
3. **Verify `docs.rs` & external consumption:**
   - Confirm `docs.rs/native-gui/1.0.0` and `docs.rs/native-gui-core/1.0.0` build cleanly without feature failures.
4. **Update `starter-template/Cargo.toml` to crates.io dependency:**
   ```toml
   native-gui = { version = "1.0", default-features = false, features = ["mock", "routes"] }
   ```
   Verify `python3 scripts/check_dx_metrics.py --run` compiles cleanly against the published registry crate, then mark:
   ```bash
   python3 scripts/go_live_status.py --mark template-on-crates-io
   ```
5. **Execute launch announcement sequence:**
   - Tag release commit (`v1.0.0`) and create GitHub Release with release notes anchored to [`CHANGELOG.md`](../../../CHANGELOG.md).
   - Publish [`blog/posts/launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md) and outreach posts per [`release-announcement.md`](release-announcement.md).

**Verification:** `python3 scripts/go_live_status.py` confirms all 10 crates return HTTP 200 on
crates.io and `template-on-crates-io` is marked.

**Exit criteria:** all 10 crates (`1.0.0`) live on crates.io, `docs.rs` builds green,
`starter-template/` installs cleanly from crates.io, and launch announcement is live.

---

## 2. Cross-cutting workstreams

These workstreams run alongside Phases 1–3 and must be satisfied prior to their gate phase:

### 2.1 Version, Widget Count, & Benchmark Accuracy (before Phase 2)
- Ensure `Cargo.toml` workspace version (`1.0.0`), `CHANGELOG.md`, `README.md` (`34` `WidgetKind`
  variants across `10` workspace crates), `BENCHMARKS.md`, and `testing-matrix.md` match current
  test output and `tools/size-probe` measurements verbatim.
- Ensure every example and doctest (`guide_doctests`) referenced in public docs compiles cleanly.

### 2.2 Public Governance & Security Readiness (before Phase 2)
- Keep [`LICENSE`](../../../LICENSE), [`SECURITY.md`](../../../SECURITY.md),
  [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md), [`GOVERNANCE.md`](../../../GOVERNANCE.md),
  [`CONTRIBUTING.md`](../../../CONTRIBUTING.md), and [`.github/PULL_REQUEST_TEMPLATE.md`](../../../.github/PULL_REQUEST_TEMPLATE.md)
  consistent and complete.

### 2.3 Honest Adopters & Working Sponsorship (before Phase 2)
- Verify [`ADOPTERS.md`](../../../ADOPTERS.md) separates first-party reference applications cleanly
  from external adopters.
- Confirm `.github/FUNDING.yml` points to an active Sponsors profile (or remove it prior to flip).

### 2.4 Legal & Licensing Separation (see [`legal-review-package.md`](legal-review-package.md))
- Confirm MIT core license posture across root `LICENSE` and all 10 crates (`MIT` vs `MIT OR Apache-2.0`
  decision finalized before immutable `1.0.0` publish).
- Keep any optional future commercial/Assurance services strictly separate and non-blocking for open-source launch.

### 2.5 Coordinated Launch Announcement (prepare in Phase 1–2; publish after Phase 3 indexing)
- Verify [`blog/posts/launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md)
  and channel drafts in [`release-announcement.md`](release-announcement.md) only cite observed,
  reproducible numbers and honest platform coverage states.

---

## 3. Sequencing summary

```mermaid
flowchart TD
    P1["Phase 1: Launch Readiness (Governance, CI triggers, packaging, size-probe, checks)"] --> P2["Phase 2: Final scan + flip chrisliebert/native-gui-rs public"]
    P2 --> P3["Phase 3: Publish 10 crates (1.0.0) in 4 tiers + update starter-template"]
    P3 --> ANN["Publish Launch Announcement + GitHub v1.0.0 Release"]

    W1["2.1 Accuracy & Doctests"] -.-> P2
    W2["2.2 Governance & Security"] -.-> P2
    W3["2.3 Adopters & Funding"] -.-> P2
    W4["2.4 Counsel Review (Core MIT / CLA)"] -.-> P3
    W5["2.5 Announcement Prep"] -.-> P3
```

**Critical path:** Phase 1 → Phase 2 → Phase 3 → Public Announcement.
Cross-cutting workstreams feed into Phase 2 and Phase 3 gates rather than blocking cleanup work.

---

## 4. Definition of done (go-live complete)

- [ ] `python3 scripts/go_live_status.py` reports Phases 1, 2, and 3 complete.
- [ ] `chrisliebert/native-gui-rs` is public on GitHub with `push`/`pull_request` CI running green across OS runners.
- [ ] All 10 crates (`1.0.0`) live on crates.io and indexed; `docs.rs` renders cleanly.
- [ ] `starter-template/Cargo.toml` points to `native-gui = "1.0"` on crates.io and passes `check_dx_metrics.py --run`.
- [ ] Governance files (`LICENSE`, `GOVERNANCE.md`, `SECURITY.md`, `CODE_OF_CONDUCT.md`, `.github/PULL_REQUEST_TEMPLATE.md`) live and linked cleanly.
- [ ] `ADOPTERS.md` honest and `.github/FUNDING.yml` verified non-404ing.
- [ ] Open-source license/contributor posture confirmed cleanly (without blocking on deferred commercial items).
- [ ] Launch blog post and channel announcements published after crates.io indexing completes.
