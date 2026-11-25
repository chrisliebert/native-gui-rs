---
name: go-live
description: 'Resume and drive the Native GUI single-repo go-live: prepare chrisliebert/native-gui-rs for public GitHub visibility and publish its 10 workspace crates (1.0.0) to crates.io. The Native Contract book already lives in its own repository, so no multi-repo split is performed. Detects status with scripts/go_live_status.py. Use for "continue the go-live", "make Native GUI public", "publish to crates.io", or "where are we on going public".'
argument-hint: '(none — detects the current phase) or a phase number to inspect'
---

# Go-live (Single-Repository Launch & Crates.io Publish)

One command, resumable: every invocation detects where the launch stands, executes the
next safe chunk of work, and ends with a concise verification report. **Detect, act,
report — stop and ask for confirmation before any external or irreversible operation
listed under Guardrails.**

*The Native Contract* book already lives in its own separate repository
(`../the-native-contract`), so **this repository (`chrisliebert/native-gui-rs`) stays
one unified public monorepo** — no multi-repo split into `native-gui-apps` /
`native-gui-tools` / `native-gui-template`, no submodule cutover, and no export-map
relocation is performed.

Authoritative references:
- [Go-Live Package](../../../docs/roadmaps/go-live/README.md) — strategy & locked single-repo decisions
- [Consolidated Plan](../../../docs/roadmaps/go-live/go-live-plan.md) — phase scope & cross-cutting gates
- [`scripts/go_live_status.py`](../../../scripts/go_live_status.py) — live state detector
- [Risk Assessment](../../../docs/roadmaps/go-live/risk-assessment.md) — R-01..R-14 mitigations
- [Legal Review Package](../../../docs/roadmaps/go-live/legal-review-package.md) — MIT license, CLA/DCO, disclosure & trademark gates
- [Release Announcement Plan](../../../docs/roadmaps/go-live/release-announcement.md) — blog post, press copy, social sequencing
- [Five-Year Outlook](../../../docs/roadmaps/go-live/five-year-outlook.md) — post-launch adoption horizon

## Decisions

1. **Single public monorepo (`chrisliebert/native-gui-rs`)** — library crates (`crates/*`),
   examples and WYSIWYG designer (`apps/*`), developer tooling (`tools/*`), starter template
   (`starter-template/`), and cross-platform screenshot gallery stay together in one repo.
2. **Book already split out** — *The Native Contract* lives in `../the-native-contract`;
   public library READMEs and crates remain clean and standalone.
3. **License posture** — workspace crates publish under `MIT` (`LICENSE` plus per-crate
   `LICENSE` and `README.md` across all 10 publishable crates).
4. **Topological crates.io release** — all 10 `1.0.0` workspace crates publish in strict
   dependency order (`native-gui-core` first, `native-gui` facade last).

## Target Layout (Single Repository)

| Path | Role in Public Release | Packaging Status |
|---|---|---|
| `crates/*` (10 crates) | Shared core, backends (Mock, GTK4, Win32, Cocoa, Web, TUI), host/showcase helpers, `native-gui` facade | Published `1.0.0` on crates.io |
| `apps/native-gui-builder` | WYSIWYG visual designer | Workspace app (`publish = false` / `cargo install --path`) |
| `apps/native-gui-examples` | Reference applications and widget/layout tours | Workspace examples (`publish = false`) |
| `tools/*` | MCP server, size probe, helper scripts | Developer tools (`publish = false`) |
| `starter-template/` | `cargo-generate` app template | Points to `native-gui = "1.0"` once published |
| `docs/screenshots/` | Five-platform visual gallery (`linux`, `windows`, `macos`, `web`, `tui`) | Repository documentation & CI baselines |

## Every Invocation

1. Detect current state with `scripts/go_live_status.py`:
   - Offline readiness check (Phase 1): `python3 scripts/go_live_status.py --offline --verbose`
   - Online GitHub/crates.io probe (Phases 2–3): `python3 scripts/go_live_status.py --verbose`
2. Inspect the active phase and complete the next bounded chunk cleanly without
   breaking builds or weakening tests/budgets.
3. Verify locally before reporting:
   - `cargo test`
   - `cargo test -p native-gui-core --all-features`
   - `cargo test -p native-gui-examples --examples`
   - `cargo test --doc` and `cargo test -p native-gui --doc --features e2e`
   - `cargo clippy --all-targets --features bench -- -D warnings`
   - `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
   - `python3 scripts/check_all.py`
   - `python3 scripts/check_doc_drift.py`
   - `python3 scripts/check_package_allowlist.py`
   - On Linux: `xvfb-run -a cargo nextest run --profile ci -p native-gui-gtk --lib` and GTK contract binaries
4. Report current phase, verified changes, exact test counts, and the single next action
   or exact external commands awaiting maintainer confirmation.

## Guardrails

- **Ask for explicit confirmation in the current turn** before any external or
  irreversible step:
  - Flipping `chrisliebert/native-gui-rs` visibility to public (`gh repo edit ... --visibility public`)
  - Enabling/pushing public CI triggers if push permissions apply
  - Running `cargo login`, `cargo publish`, or `cargo owner --add`
  - Force-pushing or destructive git commands (`reset --hard`, `checkout --`)
- Require the maintainer to authenticate `gh` / `cargo login` beforehand; never inspect
  or embed tokens or secrets in tracked files.
- Never claim runtime verification on Win32 or macOS from a non-native host; label
  cross-compiled checks explicitly as `compile-only`.

## Phase Runbook

### Phase 1 — Launch Readiness (`readiness`)

Plan: [Phase 1](../../../docs/roadmaps/go-live/go-live-plan.md#phase-1--launch-readiness-readiness).
Risk gates: [R-01, R-03, R-05, R-07, R-12](../../../docs/roadmaps/go-live/risk-assessment.md).

1. Confirm root governance & community health files exist and match counsel/maintainer decisions:
   - `LICENSE` (MIT, noting book exclusion), `GOVERNANCE.md`, `SECURITY.md`,
     `CODE_OF_CONDUCT.md`, `CONTRIBUTING.md`, `.github/PULL_REQUEST_TEMPLATE.md`.
2. Confirm packaging readiness across all 10 publishable crates:
   - Every crate has `README.md`, `LICENSE`, `repository`, `homepage`, `keywords`, `categories`.
   - Embedded demo/showcase assets stay self-contained inside their crate directory.
   - `python3 scripts/check_package_allowlist.py` and `cargo package --allow-dirty` succeed.
3. Confirm [`.github/workflows/ci.yml`](../../../.github/workflows/ci.yml) uncomments `push:` and
   `pull_request:` triggers so community PRs automatically execute CI.
4. Confirm `.github/FUNDING.yml` points to an onboarded GitHub Sponsors profile (or remove it
   so the Sponsor button does not 404).
5. Confirm `README.md`, `CHANGELOG.md`, `ADOPTERS.md`, and screenshots match current code
   (including recapturing affected platform lanes when UI/layout code changes).

### Phase 2 — Final Review and Public Flip (`public`)

Plan: [Phase 2](../../../docs/roadmaps/go-live/go-live-plan.md#phase-2--final-review-and-public-flip-public).
Risk gates: [R-01, R-07, R-11](../../../docs/roadmaps/go-live/risk-assessment.md).

1. Run a clean final verification pass:
   - `python3 scripts/check_all.py`
   - `python3 scripts/go_live_status.py --scan-root . --verbose`
   - Secret scan (`gitleaks detect --no-git` if installed, plus pattern scan)
   - Verify no unresolved private drafts or broken links remain in public markdown files.
2. Record final scan checkpoint:
   `python3 scripts/go_live_status.py --mark final-scan --note "final scan clean"`
3. Show the command below and stop for explicit maintainer confirmation before flipping visibility:
   `gh repo edit chrisliebert/native-gui-rs --visibility public --accept-visibility-change-consequences`

### Phase 3 — Publish Crates & Announce (`publish`)

Plan: [Phase 3](../../../docs/roadmaps/go-live/go-live-plan.md#phase-3--publish-crates--announce-publish).
Risk gate: [R-02, R-09, R-14](../../../docs/roadmaps/go-live/risk-assessment.md).

1. Run `cargo publish --dry-run` on workspace crates first to verify registry resolution.
2. After explicit confirmation (`cargo login` already completed by maintainer), publish
   `1.0.0` in strict topological order, pausing briefly after each tier so crates.io indexes:
   - Tier 1: `cargo publish -p native-gui-core`
   - Tier 2: `cargo publish -p native-gui-host`, `native-gui-mock`, `native-gui-gtk`,
     `native-gui-win32`, `native-gui-cocoa`, `native-gui-showcase`
   - Tier 3: `cargo publish -p native-gui-tui`, `native-gui-web`
   - Tier 4: `cargo publish -p native-gui`
3. Verify docs.rs builds render cleanly for `native-gui` and `native-gui-core`.
4. Update `starter-template/Cargo.toml` from `git = "https://github.com/chrisliebert/native-gui-rs"`
   to `native-gui = { version = "1.0", default-features = false, features = ["mock", "routes"] }`,
   verify `python3 scripts/check_dx_metrics.py --run`, then run:
   `python3 scripts/go_live_status.py --mark template-on-crates-io`
5. Publish release announcement assets following [release-announcement.md](../../../docs/roadmaps/go-live/release-announcement.md).

## Output Format

End every `/go-live` turn with:
- **Phase**: N — title
- **This session**: what changed + check deltas
- **Verification**: exact commands + observed counts
- **Next**: the single next action, or exact confirmation-gated commands
