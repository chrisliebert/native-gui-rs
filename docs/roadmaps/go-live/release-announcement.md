# Native GUI Release Announcement Plan

> **Status:** Single-repo launch plan (updated 2026-11-24) · **Trigger:** Repository public on
> GitHub (`chrisliebert/native-gui-rs`) and `1.0.0` crates live and indexed on crates.io
>
> **Principle:** announce **evidenced** capability only ([`risk-assessment.md`](risk-assessment.md)
> R-05). Every number, widget count, benchmark, and platform state must trace directly to
> verified tests, [`BENCHMARKS.md`](../../../BENCHMARKS.md), or
> [`testing-matrix.md`](../../quality/testing-matrix.md). Under-claiming is always safer than
> over-claiming at launch.

---

## 1. What is being announced

Two coupled milestones framed as one unified release story:

1. **`chrisliebert/native-gui-rs` is open-source on GitHub** — a single unified MIT-licensed
   repository containing all 10 workspace crates, flagship reference apps (`apps/native-gui-examples`),
   the WYSIWYG designer (`apps/native-gui-builder`), developer tools (`tools/`),
   [`starter-template/`](../../../starter-template/Cargo.toml), and the five-platform
   screenshot gallery. (*The Native Contract* book remains in its own separate repository.)
2. **Native GUI `1.0.0` is live on crates.io** — `cargo add native-gui` works directly from
   crates.io, supported by [`starter-template/`](../../../starter-template/Cargo.toml) and `docs.rs`.

Core narrative: *"Write once. Ship native. Test anywhere."* — one shared, backend-agnostic Rust
widget API backed by genuine OS controls on Windows (Win32), Linux (GTK4), and macOS
(Cocoa/AppKit), alongside Web/DOM, TUI, and a headless Mock backend for deterministic,
display-free CI testing.

---

## 2. Pre-announcement verification checklist

Before publishing externally (complete across Phases 1–3):

- [ ] [`README.md`](../../../README.md): quick-start snippet compiles under `guide_doctests`,
      `34` `WidgetKind` variants stated accurately, install examples match crates.io `1.0.0`.
- [ ] [`CHANGELOG.md`](../../../CHANGELOG.md): `1.0.0` highlights accurately describe shipped widgets,
      backends, layout behavior, and developer tools.
- [ ] [`ADOPTERS.md`](../../../ADOPTERS.md): clearly distinguishes first-party example apps from
      external production adopters (never overstates adoption).
- [ ] [`blog/posts/launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md):
      re-verify every cited metric against [`BENCHMARKS.md`](../../../BENCHMARKS.md) and the
      latest `tools/size-probe` output prior to posting.
- [ ] [`docs/screenshot-gallery.md`](../../screenshot-gallery.md): links resolve cleanly and visual
      regression/glitch checks reflect refreshed captures for changed UI code.
- [ ] [`SECURITY.md`](../../../SECURITY.md), [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md),
      [`GOVERNANCE.md`](../../../GOVERNANCE.md), [`CONTRIBUTING.md`](../../../CONTRIBUTING.md),
      and [`.github/PULL_REQUEST_TEMPLATE.md`](../../../.github/PULL_REQUEST_TEMPLATE.md) are live.
- [ ] [`.github/FUNDING.yml`](../../../.github/FUNDING.yml) points to an onboarded Sponsors
      profile (or has been removed before launch to prevent 404s).
- [ ] All 10 crates return HTTP 200 on crates.io and `docs.rs` builds render cleanly.
- [ ] [`starter-template/Cargo.toml`](../../../starter-template/Cargo.toml) uses
      `native-gui = "1.0"` from crates.io and passes `python3 scripts/check_dx_metrics.py --run`.

---

## 3. Channel plan (sequenced)

### Stage 1 — Phase 2 (Repo public on GitHub, pre-publish staging)

- [ ] Verify all links resolve on GitHub web view (`README.md`, `docs/README.md`,
      `docs/screenshot-gallery.md`, `ADOPTERS.md`, `CONTRIBUTING.md`).
- [ ] Confirm automated `push` / `pull_request` workflows in `.github/workflows/ci.yml` run green.
- [ ] Stage final blog copy and community posts without posting publicly until crates.io indexes `1.0.0`.

### Stage 2 — Phase 3 (`1.0.0` live on crates.io — launch day)

- [ ] Publish GitHub `v1.0.0` tag and Release notes citing verified binaries/checksums & [`CHANGELOG.md`](../../../CHANGELOG.md).
- [ ] Publish [`blog/posts/launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md).
- [ ] Verify crate pages (`native-gui`, `native-gui-core`) render README, MIT license, and `docs.rs` links cleanly on crates.io.
- [ ] **Short launch thread (5 concise, technical posts):**
      1. **The pitch:** one safe Rust API compiling directly to Win32, GTK4, and Cocoa OS controls — no embedded browser shell or custom software renderer.
      2. **Real backends + targets:** Win32, GTK4, Cocoa, plus Web/DOM, TUI, and a headless Mock backend in one cargo workspace.
      3. **Deterministic CI testing:** run layout assertions, dialog/file-picker flows, keyboard/focus traversal, and event-loop state machines completely headless with zero X11/Wayland/HWND setup.
      4. **Lean feature gating:** opt out of default features and enable only needed backends and widget families (verified automatically by `tools/size-probe`).
      5. **Try it in 60 seconds:** `cargo add native-gui` + `starter-template/` + [`tutorial.md`](../../guides/tutorial.md) + screenshot gallery.
- [ ] **Rust community:** share cleanly in `users.rust-lang.org` and `/r/rust` (following each forum's self-promotion and technical depth guidelines), linking crates.io, `docs.rs`, and the screenshot gallery.
- [ ] **Hacker News / Lobsters:** optional `Show HN: native-gui — Native Win32/GTK4/Cocoa GUIs in Rust with a headless Mock testing backend` when ready for deep technical discussion on FFI tradeoffs, `taffy` native sizing bridges, and retained `CanvasScene` rendering.

### Stage 3 — Week 2 follow-ups

- [ ] Deep dive #1: **Headless Mock backend testing in practice** — writing deterministic UI regression tests (`mock_sqlite_explorer`, `mock_log_viewer`) that run in milliseconds in CI.
- [ ] Deep dive #2: **Lean native binary engineering** — keeping tiny feature-gated binaries via lazy auto-layout dispatch and `tools/size-probe` budgets.
- [ ] Visual tour showcase highlighting real cross-platform screenshots across Linux (GTK4), Windows (Win32), macOS (Cocoa), Web, and TUI.

### Stage 4 — Week 3 contributor & adopter loop

- [ ] Highlight scoped starter contributor issues (`good first issue`): macOS Cocoa runtime verification/capture parity, accessibility/screen-reader polish, and community widget/backend examples.
- [ ] Invite early adopters to test `native-gui` 1.0.0 in internal desktop utilities or cross-platform developer tools and open honest compatibility reports.

---

## 4. Launch blog post structure (evidence-backed)

Ensure [`blog/posts/launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md) covers:

1. **Why native widgets still matter** — system text shaping, IME, OS file/color/font dialogs, accessibility trees, native menus, and tiny idle memory footprints vs webview wrappers.
2. **How `native-gui` structures the problem** — `Ui<B: Backend>` with `34` `WidgetKind` variants, platform adapters in separate backend crates, and a clean unified event model.
3. **The headless Mock backend differentiator** — running full layout calculation, widget trees, dialogs, queues, and state machines deterministically in CI without displays or timing flakiness.
4. **Honest backend coverage** — explicitly stating Linux/Mock CI execution alongside Win32 and macOS host/CI coverage rather than conflating compile checks with native screenshot runtime verification.
5. **Visual gallery & builder** — showcasing real captured apps (`apps/native-gui-examples`, `apps/native-gui-builder`) linked from [`docs/screenshot-gallery.md`](../../screenshot-gallery.md).
6. **Getting started cleanly** — `cargo add native-gui`, feature flags, and contributing guidelines.

---

## 5. Contact & funding verification

- **Public issue tracker & discussions:** `https://github.com/chrisliebert/native-gui-rs/issues`.
- **Security disclosures:** GitHub Security Advisories documented in [`SECURITY.md`](../../../SECURITY.md).
- **Funding button:** confirm GitHub Sponsors onboarding is complete if `.github/FUNDING.yml` stays enabled, keeping any optional future sponsorship clearly distinct from MIT open-source usage rights.

---

## 6. Do-not-say guardrails (risk R-05)

- Do **not** present internal example apps in `apps/native-gui-examples/` as external production adopters.
- Do **not** report a platform as runtime-verified when only cross-compilation (`compile-only`) ran on the host; always report exact observed execution scope per [`testing-matrix.md`](../../quality/testing-matrix.md).
- Do **not** quote stale size or widget numbers from older drafts; quote only current post-edit verified values.
- Do **not** promise fixed shipping dates for capacity-gated long-term ideas (`PropertyGrid` GA, `StyledText` GA, optional `WebView`).
- Do **not** imply any commercial EULA or paid subscription is required to use the MIT-licensed crates.

---

## 7. Sources

- [`launching-native-gui-1-0.md`](../../../blog/posts/launching-native-gui-1-0.md)
- [`BENCHMARKS.md`](../../../BENCHMARKS.md)
- [`testing-matrix.md`](../../quality/testing-matrix.md)
- [`risk-assessment.md`](risk-assessment.md)
