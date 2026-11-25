# Native GUI Legal Review Package

> **Status:** Single-repo launch posture (updated 2026-11-24) · **Audience:** qualified legal counsel
>
> **Purpose:** Checklist and reference drafts for counsel to review, adapt, and finalize prior
> to or alongside the public launch of `chrisliebert/native-gui-rs` and crates.io `1.0.0`.
> The maintainer does **not** provide self-service legal advice. Every item below is either
> (a) a pre-launch check for public distribution under MIT, or (b) a commercial item that is
> **explicitly deferred** so it never blocks the open-source `1.0.0` release (see §6 fallback).

---

## 0. Scope and license posture

- **Open-Source Core Monorepo (`chrisliebert/native-gui-rs`):**
  All 10 publishable crates (`native-gui-core`, `native-gui-host`, `native-gui-mock`,
  `native-gui-gtk`, `native-gui-win32`, `native-gui-cocoa`, `native-gui-showcase`,
  `native-gui-tui`, `native-gui-web`, `native-gui`), flagship apps (`apps/native-gui-examples`,
  `apps/native-gui-builder`), developer tools (`tools/`), starter template, and documentation
  are licensed **MIT** across root [`LICENSE`](../../../LICENSE) and per-crate `LICENSE` files.
  Before running immutable `cargo publish` for `1.0.0`, confirm the final open-source license
  choice (`MIT` vs `MIT OR Apache-2.0`).
- **Separate Book Repository (`../the-native-contract`):**
  *The Native Contract* book already lives in its own repository and is explicitly excluded
  from the repository MIT grant in [`LICENSE`](../../../LICENSE).
- **Optional Future Commercial Offering (Deferred):**
  Any future commercial support, Assurance SOWs, proprietary controls, or compliance packs
  remain completely separate from the MIT workspace and are **not** required to build, embed,
  or distribute applications using `native-gui`.

---

## 1. Review checklist

### 1.1 Public open-source launch items

| # | Gap / Item | Current state | Action for counsel / maintainer | Owner |
|---|---|---|---|---|
| **L-01** | **Core license text** | Root [`LICENSE`](../../../LICENSE) and 10 per-crate `LICENSE` files use MIT (`Copyright (c) 2026 Chris Liebert`), excluding `../the-native-contract` | Confirm `MIT` vs `MIT OR Apache-2.0` choice, copyright attribution, and consistent SPDX headers before immutable `1.0.0` publish | maintainer + counsel |
| **L-02** | **Contributor terms (DCO / CLA)** | [`CONTRIBUTING.md`](../../../CONTRIBUTING.md) and `.github/PULL_REQUEST_TEMPLATE.md` present; no standalone CLA finalized | Decide whether standard MIT inbound=outbound, Developer Certificate of Origin (`Signed-off-by:`), or a standalone Individual/Corporate CLA is needed | counsel + maintainer |
| **L-03** | **Open-source vs optional commercial boundary** | Root `README.md`, `LICENSE`, and crate READMEs clearly present MIT open-source usage | Verify public copy never implies a commercial EULA or paid tier is needed to ship production apps | counsel |
| **L-04** | **`SECURITY.md`** | Present at [`SECURITY.md`](../../../SECURITY.md) | Review disclosure contact channel, scope boundaries (excluding OS platform internals), safe-harbor clause, and target response SLA | counsel + maintainer |
| **L-05** | **`CODE_OF_CONDUCT.md`** | Present at [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md) | Confirm Contributor Covenant version, public repo/community scope, and enforcement contact process | counsel |
| **L-06** | **Trademark & attribution guidance** | `"native-gui"` name and brand assets present | Advise on name/trademark usage policy for third parties citing `native-gui` in apps or forks | counsel |
| **L-07** | **Privacy notice** | Open-source workspace crates contain zero telemetry, analytics, or network phone-home by default | Confirm privacy statement matches code behavior; draft standalone notice only if any hosted service ships later | counsel |
| **L-08** | **Sponsorship & funding terms** | [`.github/FUNDING.yml`](../../../.github/FUNDING.yml) lists `github: [chrisliebert]` | Verify GitHub Sponsors onboarding is active (else remove `.github/FUNDING.yml` before public flip) and confirm sponsorship confers no IP assignment or support SLA | maintainer + counsel |

### 1.2 Later commercial items (non-blocking for public launch)

| # | Item | Current status | Required action if ever offered | Owner |
|---|---|---|---|---|
| **L-09** | **Commercial EULA & jurisdictional terms** | Not shipped in public workspace | Complete governing law, arbitration/venue, notices, and warranty disclaimer clauses prior to any paid offering | counsel |
| **L-10** | **Services / Assurance SOWs** | Deferred | Draft separate commercial consulting/support agreements cleanly decoupled from MIT library grants | counsel |
| **L-11** | **Regulated compliance packs** | Not shipped | Legal + engineering audit prior to making any IEC 62304 / WCAG / HIPAA / ITAR readiness claims | counsel + engineering |
| **L-12** | **Licensing / seat definitions** | Deferred | Define entitlement metrics only if commercial add-on software is released | counsel |

---

## 2. Draft guidance for counsel review

### 2.1 Contributor license options (inbound contributions)
Because `chrisliebert/native-gui-rs` welcomes external PRs into one unified repository:
1. **Option 1 — Standard MIT inbound = outbound (GitHub Terms):** lowest friction for Rust
   ecosystem contributors; works well when staying MIT (or dual-licensed at creation).
2. **Option 2 — DCO (`Signed-off-by:`):** certifies contributor authority to submit under MIT
   without adding CLA signature bots or legal paperwork for small fixes.
3. **Option 3 — Standalone Individual & Corporate CLA:** appropriate only if retaining rights
   to relicense future add-on modules beyond MIT; requires explicit separation between
   submitted patches and contributors' unrelated employer IP, plus clear warranty disclaimers.

### 2.2 `SECURITY.md` review points ([`SECURITY.md`](../../../SECURITY.md))
- **Scope:** all crates and tooling in `chrisliebert/native-gui-rs`; explicitly distinguishes
  vulnerabilities in upstream OS toolkits (`GTK4`, `Win32`, `AppKit`, system `sqlite`) vs
  `native-gui` wrapper/FFI boundaries.
- **Channel:** GitHub Private Security Advisories (never public GitHub issues for unpatched flaws).
- **Safe Harbor:** good-faith security research adhering to coordinated disclosure guidelines
  is welcomed without threat of legal retaliation.
- **Response Targets:** realistic maintainer triage acknowledgment window and coordinated
  release/advisory timeline after patching.

### 2.3 `CODE_OF_CONDUCT.md` review points ([`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md))
- Uses standard Contributor Covenant expectations covering public repository issues, pull
  requests, discussions, and associated community spaces, with transparent maintainer
  enforcement escalation.

### 2.4 Trademark & third-party naming guidance
- Clarifies factual reference rules ("Built with `native-gui`", crates.io forks renamed cleanly)
  while preserving trademark distinction so third-party packages cannot impersonate official
  releases.

### 2.5 Privacy posture
- Affirm plainly that `native-gui` crates perform **zero** background telemetry, usage
  collection, or license checks at compile time or runtime. (`native-gui` depends only on
  OS GUI APIs, pure Rust layout/utility crates, and explicitly documented optional backend features.)

---

## 3. License & versioning checks before `cargo publish`

- **SPDX metadata parity:** every workspace crate (`crates/*/Cargo.toml`) specifies
  `license.workspace = true` resolving to `MIT` in root `Cargo.toml`, and carries an identical
  copy of `LICENSE` inside its `.crate` package tarball (verified via `cargo package --list`).
- **Third-party dependency licenses:** verify transitive dependency compatibility (e.g., MIT,
  Apache-2.0, MPL-2.0 for optional components, system GTK/Win32/AppKit bindings) before `1.0.0`.
- **Immutable `1.0.0` changelog:** confirm [`CHANGELOG.md`](../../../CHANGELOG.md) describes
  shipped behavior accurately without legally binding warranty or regulatory compliance language.

---

## 4. Funding & sponsorship review

- Confirm GitHub Sponsors profile (`chrisliebert`) is live before retaining `.github/FUNDING.yml`
  (else remove `.github/FUNDING.yml` pre-launch to eliminate 404 risk R-10).
- Add clear notice that GitHub Sponsors / voluntary donations support ongoing open-source
  maintenance and do **not** transfer copyright ownership, alter MIT terms, or create support SLAs.
- Handle tax and accounting treatment appropriately with qualified financial/tax advisors.

---

## 5. Items counsel does NOT need before public launch

The following commercial-only topics remain out of scope for the open-source `1.0.0` release:
- Commercial EULA placeholders or arbitration clauses (`L-09`)
- Enterprise support SOWs (`L-10`)
- Regulatory compliance pack attestations (`L-11`)
- Seat/subscription counting terms (`L-12`)

---

## 6. Fallback if counsel review completes post-launch

Standard open-source industry practice — **MIT** license (`LICENSE` + crate SPDX metadata),
standard **Contributor Covenant** (`CODE_OF_CONDUCT.md`), GitHub Private Security Advisories
(`SECURITY.md`), honest `ADOPTERS.md`, and inbound=outbound MIT contributions — enables a clean,
well-governed `1.0.0` open-source launch while deferring any optional commercial offerings
until formal legal review is finished.

---

## 7. Sources

- [`LICENSE`](../../../LICENSE)
- [`.github/FUNDING.yml`](../../../.github/FUNDING.yml)
- [`SECURITY.md`](../../../SECURITY.md)
- [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md)
- [`GOVERNANCE.md`](../../../GOVERNANCE.md)
- [`CONTRIBUTING.md`](../../../CONTRIBUTING.md)
- [`risk-assessment.md`](risk-assessment.md)
