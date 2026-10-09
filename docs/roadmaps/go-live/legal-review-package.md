# Native GUI Legal Review Package

> **Status:** Planning baseline (2026-10-05) · **Audience:** qualified legal counsel
>
> **Purpose:** This is a **gap checklist + drafts** for counsel to review, adapt, and
> finalize. The maintainer is **not** providing legal advice and does not self-opine on
> law. Every item below is either (a) a gap that must be closed before the Phase 7
> public flip, or (b) a draft that needs counsel's sign-off. The open-source launch
> does **not** depend on the commercial contract being final — see §7
> fallback.

---

## 0. Scope and posture

- **Core Library** (the `native-gui` crate: Win32, GTK4, Cocoa, Mock backends, shared
  `Ui`/`Backend` API, examples, and public docs) is currently licensed **MIT**. Before
  the first public snapshot, the maintainer must decide whether to keep MIT-only or
  adopt `MIT OR Apache-2.0`; counsel should review the selected license and confirm
  contributor rights and notices. Until that decision is recorded, do not create or
  push public snapshots.
- **Premium Software** (proprietary: advanced controls, visual tooling, infrastructure
  services, compliance packs) is governed by the **EULA** and is **not** part of the
  public launch. It is a separate, later commercial offering.
- The go-live (public repos + crates.io 1.0.0) is an **open-source** event. The legal
  work that is **blocking** for go-live is therefore limited to: license clarity,
  contributor license, governance files, and disclosure. The EULA finalization is
  **blocking only for the commercial offering**, not for the public launch.

---

## 1. Gap checklist

### 1.1 Blocking for the public launch (Phase 7 flip)

| # | Gap | Current state | Required action | Owner |
|---|---|---|---|---|
| L-01 | **Core license text** | [`LICENSE`](../../../LICENSE) currently contains the MIT text and "Copyright (c) 2026 Native GUI contributors" | Counsel confirms the license file(s) match the maintainer's recorded MIT-only or `MIT OR Apache-2.0` choice, use standard text, and identify contributors appropriately | counsel |
| L-02 | **Contributor License Agreement (CLA)** | Only a **summary** in [`EULA-DRAFT.md`](../../../docs/business/EULA-DRAFT.md) Appendix A; no standalone CLA | Counsel drafts a standalone CLA (individual + corporate) that the public `native-gui` repo will require for external PRs (Option A makes external contributions the norm) | counsel |
| L-03 | **Core-license vs Premium boundary** | EULA Preamble states the boundary, but the public README/`LICENSE` do not explain it | Counsel reviews the public-facing wording so a reader cannot confuse the selected open-source core license with the Premium offering; confirm no public file implies Premium is required | counsel |
| L-04 | **`SECURITY.md`** | Absent | Counsel reviews the vulnerability disclosure policy (contact, scope, safe-harbor language, response SLA) for the public repos | counsel + maintainer |
| L-05 | **`CODE_OF_CONDUCT.md`** | Absent | Counsel reviews the contributor covenant for the public repos | counsel |
| L-06 | **Trademark** | "native-gui" name + logo in use; no trademark filing or policy | Counsel advises on trademark search/filing for "native-gui" and the logo, and drafts a short trademark-usage policy for the public repos | counsel |
| L-07 | **Privacy** | No privacy policy; EULA §11 references telemetry/infrastructure/license-verification | Counsel drafts a privacy policy covering any data collected (telemetry, license verification, sponsor/donation data) — required before any data collection goes live | counsel |
| L-08 | **Funding terms** | [`FUNDING.yml`](../../../.github/FUNDING.yml) lists `chrisliebert`; Sponsors onboarding unverified | Counsel confirms the funding/sponsorship terms (tax treatment, no-ownership-of-IP clause) and that the funding button will not create an unintended license grant | counsel |

### 1.2 Blocking for the commercial offering (not the public launch)

| # | Gap | Current state | Required action | Owner |
|---|---|---|---|---|
| L-09 | **EULA placeholders** | [`EULA-DRAFT.md`](../../../docs/business/EULA-DRAFT.md) §12.1 `[STATE/JURISDICTION]`, §12.2 `[ARBITRATION BODY]` + `[CITY, STATE]`, §12.7/§13 `legal@[domain]`, `[URL]` | Counsel fills all placeholders and finalizes the EULA | counsel |
| L-10 | **EULA enforceability** | Draft marked "NOT a binding legal document" | Counsel reviews the full EULA (definitions, license grant, restrictions, warranty disclaimer, liability cap, term/termination, export, US Gov) for enforceability in the chosen jurisdiction | counsel |
| L-11 | **Native GUI Assurance services agreement** | [`native-gui-assurance.md`](../../../docs/business/native-gui-assurance.md) is a services offering, separate from the EULA | Counsel drafts a separate services agreement/SOW (the EULA explicitly disclaims covering Assurance) | counsel |
| L-12 | **Compliance Packs** | EULA §3.5 lists IEC 62304, Section 508/WCAG, Gov/Defense/ITAR packs | Counsel reviews the claims made about these packs so they are not over-stated (ties to risk R-05) | counsel |
| L-13 | **Seat/subscription counting** | EULA §1 defines "Seat"; FAQ asks how seat counting works | Counsel confirms the seat-counting and transfer terms are clear and enforceable | counsel |

---

## 2. Drafts for counsel

### 2.1 Standalone CLA (draft skeleton)

The EULA Appendix A summary is the starting point. Counsel should expand it into a
standalone CLA with:

- **Individual CLA** and **Corporate CLA** variants (external PRs under Option A will
  come from both individuals and companies).
- The four representations from Appendix A, made precise:
  1. Perpetual, worldwide, non-exclusive, royalty-free, irrevocable license to use,
     reproduce, modify, distribute, and sublicense the contribution under MIT and/or any
     future license.
  2. Representation of legal right to grant the license and originality/right to submit.
  3. Acknowledgement that the contribution becomes part of the MIT Core Library and may
     be incorporated into Premium Software (no free Premium license conferred).
  4. No support obligation.
- **Ownership of pre-existing IP** — clarify that the CLA covers only the contribution,
  not the contributor's other work.
- **No warranty / disclaimer** from the contributor.
- A mechanism for enforcement (e.g., a CLA bot or manual check on PRs) — counsel to
  advise on the standard approach.

### 2.2 `SECURITY.md` (draft skeleton)

- **Scope:** the `native-gui` crate and its public dependencies; explicitly exclude Premium
  Software (governed by the EULA).
- **Reporting:** a dedicated security contact (not the public issue tracker); encrypted
  reporting option (PGP key).
- **Safe harbor:** a statement that good-faith vulnerability reporting will not be
  subject to legal action.
- **Response SLA:** acknowledgement window and target fix window (counsel to confirm the
  language is appropriate).
- **Coordinated disclosure:** the process for public disclosure after a fix ships.

### 2.3 `CODE_OF_CONDUCT.md` (draft skeleton)

- Adopt the Contributor Covenant (version to be confirmed by counsel) or an equivalent.
- Scope: the public repos, issue tracker, and any community channels.
- Enforcement roles and reporting channel.
- A note that the private lab (`chrisliebert/native-gui-rs`) is not subject to the public CoC.

### 2.4 Trademark-usage policy (draft skeleton)

- Statement of what "native-gui" and the logo may and may not be used for by third parties.
- A "native-gui is a trademark of [holder]" line for the public repos.
- Guidance for adopters listing native-gui in their `ADOPTERS`/credits.

### 2.5 Privacy policy (draft skeleton)

- What data is collected (if any) by the open-source project vs the Premium offering.
- Telemetry (EULA §11.1), license verification (§11.3), and sponsor/donation data.
- Data subject rights and contact.
- A clear statement that the MIT core collects **no** data by default.

---

## 3. License & versioning (cross-cutting)

- **Core license:** confirm the `LICENSE` file(s) reflect the maintainer's recorded
  choice (MIT-only or `MIT OR Apache-2.0`) and use the standard text. The copyright
  line "Native GUI contributors" is acceptable for a multi-contributor project but counsel
  should confirm whether a specific entity should be named.
- **Version:** [`Cargo.toml`](../../../Cargo.toml) is `1.0.0`; [`CHANGELOG.md`](../../../CHANGELOG.md)
  is not reconciled (see [`go-live-plan.md`](go-live-plan.md) workstream 2.1). Counsel
  should confirm the public 1.0.0 changelog overlay makes no legal claims (warranties,
  compliance) that the EULA does not support.
- **Dual-licensing clarity:** the public `README` and `LICENSE` must make it
  unambiguous that the core is MIT and that Premium is a separate, optional, paid
  offering. Counsel to review the exact public wording (risk R-03, R-05).

---

## 4. Funding & sponsorship

- [`FUNDING.yml`](../../../.github/FUNDING.yml) lists `github: [chrisliebert]`. Counsel to
  confirm:
  - GitHub Sponsors onboarding is actually enabled (so the button does not 404 — risk
    R-10).
  - Sponsorship does not create an ownership or license grant over the MIT core.
  - Tax treatment of donations/sponsorship is handled correctly (counsel to advise; the
    maintainer is not a tax advisor).
- Ko-fi (per [`donations-and-sponsorship.md`](../../../docs/business/donations-and-sponsorship.md))
  is a separate channel; counsel to confirm the terms are consistent with the GitHub
  Sponsors terms.

---

## 5. What counsel should NOT need to do for the public launch

To keep the launch unblocked, the following are **out of scope** for the Phase 7 flip
and belong to the later commercial offering:

- Finalizing the full EULA (L-09, L-10) — the MIT core launches without it.
- The Native GUI Assurance services agreement (L-11).
- Compliance Pack claims (L-12).
- Seat/subscription counting (L-13).

These can be finalized in parallel and do not gate the open-source launch.

---

## 6. Fallback if counsel is not available by the target date

The open-source launch **proceeds** with:

- The open-source core (fully licensed by the selected [`LICENSE`](../../../LICENSE)).
- A `SECURITY.md` and `CODE_OF_CONDUCT.md` using standard, well-known templates
  (Contributor Covenant; a standard security-disclosure policy) — these are low-risk
  and do not require bespoke counsel review to be acceptable.
- A CLA using a standard open-source CLA template (e.g., the Linux Foundation CLA or a
  simple individual CLA) — acceptable for launch, refined by counsel later.

The **Premium offering is deferred** until counsel finalizes the EULA, CLA, and
compliance claims. This is the safe, honest position: the library is fully usable under
MIT, and the paid tiers are simply not yet offered.

---

## 7. Sources

- [`LICENSE`](../../../LICENSE) — current core license; confirm it matches the
  maintainer's recorded choice before the public snapshot.
- [`docs/business/EULA-DRAFT.md`](../../../docs/business/EULA-DRAFT.md) — commercial EULA draft (Preamble, §1 Definitions, §12 Governing Law/Dispute, §13 Contact, Appendix A CLA summary, Appendix B FAQ).
- [`docs/business/native-gui-assurance.md`](../../../docs/business/native-gui-assurance.md) — services offering (separate from the EULA).
- [`docs/business/donations-and-sponsorship.md`](../../../docs/business/donations-and-sponsorship.md) — funding setup.
- [`.github/FUNDING.yml`](../../../.github/FUNDING.yml) — funding button wiring.
- [`risk-assessment.md`](risk-assessment.md) — R-03 (legal exposure), R-05 (overstated claims), R-07 (attack surface), R-10 (funding 404).
