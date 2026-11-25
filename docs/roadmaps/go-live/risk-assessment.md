# Native GUI Go-Live Risk Assessment

> **Status:** Single-repo launch baseline (updated 2026-11-24) · **Scope:** the 3-phase
> single-repo go-live ([`go-live-plan.md`](go-live-plan.md)) and its cross-cutting workstreams.
>
> **Method:** Each risk is scored for **Likelihood** (L) and **Impact** (I) on a 1–5 scale
> (5 = most likely / most severe). **Score = L × I.** Bands: **Critical >= 15**,
> **High 10–14**, **Medium 5–9**, **Low <= 4.** Every risk carries an owner, concrete
> mitigations, and kill/rollback criteria.

---

## 1. Risk register

| ID | Risk | L | I | Score | Band | Phase(s) | Owner |
|---|---|---|---|---|---|---|---|
| **R-01** | **Secrets or unreviewed internal material exposed when flipping `chrisliebert/native-gui-rs` public** | 2 | 5 | 10 | **High** | 1–2 | maintainer |
| **R-02** | **Irreversible `cargo publish` of a wrong/incomplete `1.0.0` crate** (crates.io versions are immutable) | 2 | 5 | 10 | **High** | 3 | maintainer |
| **R-03** | **Legal exposure from contributor terms or unclear MIT-core vs future optional commercial boundary** | 3 | 4 | 12 | **High** | 1–2 | counsel + maintainer |
| **R-04** | **Single-maintainer bus factor** across desktop backends, CI matrix, and multi-year roadmap | 4 | 4 | 16 | **Critical** | all | maintainer |
| **R-05** | **Overstated capability claims** (widget count drift, `ADOPTERS.md`, stale benchmarks, unverified host claims) | 2 | 4 | 8 | **Medium** | 1–3 | maintainer |
| **R-07** | **Public attack surface & missing automated PR checks** (disabled `push`/`pull_request` triggers in `ci.yml`) | 3 | 4 | 12 | **High** | 1–2 | maintainer |
| **R-09** | **Version / `starter-template` drift** during transition from git dep to crates.io `1.0.0` | 2 | 4 | 8 | **Medium** | 1, 3 | maintainer |
| **R-10** | **Funding button 404s / Sponsors onboarding incomplete** when repository becomes public | 2 | 2 | 4 | **Low** | 1–2 | maintainer |
| **R-11** | **Announcement misfires** (stale benchmarks, broken gallery links, or announcing prior to crates.io indexing) | 2 | 3 | 6 | **Medium** | 3 | maintainer |
| **R-12** | **Published `.crate` tarball differs from local workspace** (missing `README.md`/`LICENSE`/embedded assets) | 2 | 4 | 8 | **Medium** | 1, 3 | maintainer |
| **R-13** | **Cross-platform visual or runtime regressions** (e.g. macOS/Win32 runtime capture pending after code edits) | 2 | 3 | 6 | **Medium** | 1–2 | maintainer |
| **R-14** | **crates.io name squatting / availability conflicts** across the 10 workspace crates | 1 | 4 | 4 | **Low** | 3 | maintainer |
| **R-15** | **Scope creep during launch stabilization** — speculative refactors destabilizing the green baseline | 2 | 3 | 6 | **Medium** | all | maintainer |

*(Historical multi-repo split risks `R-06` ("Repo cutover breaks private lab") and `R-08`
("Export map misassignment") were retired because *The Native Contract* book already lives in
its separate repository `../the-native-contract` and `chrisliebert/native-gui-rs` remains
one unified public monorepo.)*

---

## 2. Critical and High risks — detail

### R-04 · Single-maintainer bus factor (Critical, 16)

**Why it matters:** Sustaining Win32, GTK4, Cocoa, Web, TUI, Mock, WYSIWYG builder, and CI
across multiple operating systems creates single-maintainer capacity risk once public issues
and pull requests begin arriving.

**Mitigations:**
- Keep core, backends, apps, builder, and tooling together in **one** repository so
  contributors and reviewers never coordinate across multi-repo submodules.
- Rely on automated, display-free Mock backend E2E tests and `scripts/check_all.py` so
  contributors can verify behavioral changes reliably before maintainer review.
- State long-term investments honestly as capacity-gated in [`five-year-outlook.md`](five-year-outlook.md).
- Keep launch work resumable via [`scripts/go_live_status.py`](../../../scripts/go_live_status.py)
  (`target/go-live-state.json`) and explicit confirmation gates before external actions.

**Kill/rollback:** If capacity is tight during stabilization, hold at the last verified Phase
checkpoint rather than rushing unreviewed external visibility flips or `cargo publish` runs.

---

### R-01 · Secrets or unreviewed internal material exposed at public flip (High, 10)

**Why it matters:** Once `chrisliebert/native-gui-rs` is made public, search engines, bots, and
forks index commit trees rapidly. Removing *The Native Contract* book into `../the-native-contract`
eliminates book coupling, while remaining docs, scripts, and config files still require a clean
scan for credentials, tokens, host-specific paths, or unintended notes.

**Mitigations:**
- Run `python3 scripts/go_live_status.py --scan-root . --verbose` and secret scans
  (`gitleaks detect --no-git` if installed) prior to `--mark final-scan`.
- Verify `.gitignore` covers build outputs, temporary test logs, and local env files.
- Audit `.vscode/mcp.json` portability (`setup_mcp.py`) and check `git status` / `git diff`
  carefully before committing any launch revision.
- Require explicit maintainer confirmation before executing `gh repo edit chrisliebert/native-gui-rs --visibility public`.

**Kill/rollback:** If unintended material or any credential appears after the public flip,
immediately switch visibility back (`gh repo edit ... --visibility private`), rotate affected
credentials, purge history if needed, and re-verify `--scan-root .` before re-opening.

---

### R-02 · Irreversible `cargo publish` of a defective `1.0.0` crate (High, 10)

**Why it matters:** Published versions on crates.io cannot be deleted or replaced in place — a
missing asset (`crates/native-gui-showcase/assets/image.png`), missing crate `README.md`,
broken `--no-default-features` build, or incompatible dependency bound forces a yank and
immediate `1.0.1` bump.

**Mitigations:**
- Enforce `python3 scripts/check_package_allowlist.py` covering all `10` workspace crates.
- Validate standalone tarballs with `cargo package --allow-dirty` and `cargo publish --dry-run`.
- Verify minimal `--no-default-features` and single-backend feature builds compile cleanly
  across core, mock, gtk, win32, cocoa, tui, and web.
- Publish in strict 4-tier topological order (`native-gui-core` → Tier 2 backends/host/showcase
  → Tier 3 `tui`/`web` → Tier 4 `native-gui`), waiting after each tier until crates.io indexes.
- Require explicit confirmation before `cargo login` and every `cargo publish`.

**Kill/rollback:** `cargo yank --version 1.0.0 -p <crate>`, resolve the packaging defect
locally with a regression test, update `CHANGELOG.md`, and publish `1.0.1`.

---

### R-03 · Legal exposure from contributor terms or license boundary (High, 12)

**Why it matters:** Accepting external pull requests and distributing `1.0.0` packages under
MIT requires clear license headers, contributor expectations, security/CoC posture, and zero
ambiguity regarding any optional future commercial services.

**Mitigations:**
- Review [`legal-review-package.md`](legal-review-package.md) with counsel (confirming `MIT`
  vs `MIT OR Apache-2.0`, contributor inbound terms, trademark notes, and Sponsorship wording).
- Keep commercial offerings strictly deferred and omitted from MIT core requirements so users
  never mistake optional commercial support for a runtime dependency.

**Kill/rollback:** Proceed with standard MIT open-source governance (`LICENSE`, `SECURITY.md`,
`CODE_OF_CONDUCT.md`, inbound=outbound MIT) and keep any proprietary add-ons deferred until
counsel finalizes their terms.

---

### R-07 · Public attack surface & disabled PR CI triggers (High, 12)

**Why it matters:** Public contributors will submit pull requests touching FFI boundaries
(`windows`, `gtk4`, `objc2`), SQLite/file-picker helpers, or build scripts. Commented-out
`push` and `pull_request` triggers in `.github/workflows/ci.yml` would prevent CI checks from
running automatically on incoming PRs.

**Mitigations:**
- Uncomment `push` and `pull_request` triggers in [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml)
  as an explicit Phase 1 exit criterion verified by `scripts/go_live_status.py`.
- Enforce `safety_comments` (`check_all.py`) across `unsafe` Win32/GTK/Cocoa FFI blocks.
- Keep [`SECURITY.md`](../../../SECURITY.md) active with GitHub Private Security Advisories
  and keep backends opt-in behind minimal feature flags.

**Kill/rollback:** If an incoming issue uncovers a safety or parsing bug post-launch, coordinate
remediation privately via GitHub Security Advisories before releasing a patch version.

---

## 3. Medium and Low risks — summary

| ID | Risk | Mitigation (summary) |
|---|---|---|
| **R-05** | Overstated capability claims | Reconcile `README.md` (`34` widgets), `BENCHMARKS.md`, `ADOPTERS.md`, and `testing-matrix.md` against runnable verification commands and `check_claims.py`. |
| **R-09** | Version / starter-template drift | Verify `workspace.package.version = "1.0.0"`, test `starter-template` cleanly, and run `check_dx_metrics.py --run` immediately after updating `starter-template/Cargo.toml` to `version = "1.0"`. |
| **R-10** | Funding button 404s | Verify GitHub Sponsors onboarding for `chrisliebert` before keeping `.github/FUNDING.yml`, else delete the file prior to public flip. |
| **R-11** | Announcement misfires | Run [`release-announcement.md`](release-announcement.md) §2 verification checklist and announce externally only after Phase 3 crates.io indexing completes. |
| **R-12** | Published `.crate` vs workspace diff | Run `cargo package --list` and `check_package_allowlist.py` across all 10 crates so embedded assets and docs ship inside each `.crate`. |
| **R-13** | Cross-platform visual regressions | Refresh host captures (`linux`, `tui`) visually inspected at actual size after UI code edits; run Windows/macOS/Web captures on hosted runners/macOS CI cleanly rather than fabricating baselines. |
| **R-14** | crates.io name squatting | Query `https://crates.io/api/v1/crates/<name>` for all 10 crate names prior to Phase 3 publish. |
| **R-15** | Launch stabilization scope creep | Restrict remaining pre-launch changes to release readiness, verified bug fixes, formatting, size-probe optimization, and recaptured visual inspections without unrelated feature churn. |

---

## 4. Residual risk and acceptance

After applying these mitigations:
- **R-01** (accidental exposure) and **R-07** (CI/security posture) reduce to Low once
  `ci.yml` triggers, `--scan-root .`, secret scan, and manual governance review complete.
- **R-02** and **R-12** (crate packaging defects) reduce to Low via `check_package_allowlist.py`,
  `cargo package --allow-dirty`, `cargo publish --dry-run`, and 4-tier ordered publish.
- **R-05** and **R-13** (accuracy & visual parity) stay controlled by the Verification Contract
  in `AGENTS.md`: reporting exact host execution vs `compile-only` / `visual pending` on
  unavailable OS targets (`Win32`/`Cocoa`/`Web`).
- **R-04** (single-maintainer bus factor) remains the principal residual risk, mitigated
  structurally by consolidating into one transparent repository and deterministic CI tests.

**Acceptance criterion for go-live:** Zero Critical or High risks remain unmitigated at the
Phase 2 public flip (`final-scan` recorded and Phase 1 readiness green).
