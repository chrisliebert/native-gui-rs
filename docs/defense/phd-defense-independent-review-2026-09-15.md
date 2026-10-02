# Independent PhD Review Board Report

> [!NOTE]
> **Synthetic AI Adversarial Review Notice:** All "Doctoral Dissertations", "PhD Defenses", "Examination Boards", "Academic Bodies", and named "Professors" in this document are **fictional, synthetic evaluation personas created via AI system prompts**. They do not represent real human beings, accredited academic institutions, or genuine doctoral degree proceedings. This simulation is an internal AI engineering evaluation methodology (formalized in `.agents/skills/phd-review/SKILL.md`) designed to conduct rigorous, multi-perspective adversarial code audits and derive actionable backlog items.

## Dissertation Under Review

**Project:** native-gui-rs
**Thesis:** A compile-time backend-polymorphic architecture for genuinely native cross-platform desktop GUI in Rust
**Review Date:** 2026-09-15
**Review Type:** Independent second-board examination after the original defense and remediation review

This report is intentionally independent from the prior defense committee. It accepts the previous board's evidence as part of the record, but it does not inherit that board's scoring or assumptions. The mandate is to stress-test the project from a different angle: release truthfulness, evidence reproducibility, documentation integrity, accessibility validation, and long-term maintainability.

---

## Review Board

| Role | Reviewer | Specialty | Review Lens |
|---|---|---|---|
| Chair | Prof. Amara Ndlovu | Empirical software engineering and release governance | Whether the project can substantiate every public claim with repeatable evidence |
| External Examiner | Prof. Julian Moreau | Human-computer interaction and assistive technology | Whether native fidelity includes actual user-facing accessibility behavior |
| Examiner | Prof. Priya Raman | Secure systems, supply chain, and unsafe-code governance | Whether FFI, build, and dependency practices are auditable enough for adopters |
| Examiner | Prof. Erik Hoffmann | Large-scale Rust architecture and maintainability | Whether backend growth and trait expansion remain sustainable |
| Examiner | Prof. Mei-Ling Chen | Developer experience and technical communication | Whether the documentation teaches users accurately without requiring issue-tracker fluency |

---

## Executive Verdict

The independent board agrees that native-gui-rs is a serious and unusually well-evidenced systems project. Its strongest contributions are the shared `Ui<B: Backend>` model, the Mock backend as a headless semantic reference, a disciplined typed error surface, and a test culture that has grown beyond ordinary library expectations.

The board does not recommend architectural reversal. It does, however, finds that the next risk is not invention; it is governance. The project now has enough capabilities, examples, generated docs, screenshots, backlog rows, and book chapters that drift itself has become a technical risk. A strong system can still lose adopter trust if public pages overstate platform parity, if generated evidence cannot be reproduced cleanly, or if the backlog and book contain visible encoding damage.

**Verdict:** Pass with independent governance revisions.

**Overall score:** 4.18 / 5.00

The score is deliberately lower than the prior re-examination score because this board weights release readiness and external reproducibility more heavily than internal architecture.

---

## Examination Findings

### IND-001: Claim-to-evidence drift in public-facing docs

The README is careful in many places: it labels macOS as "Cocoa backend in active development" and explicitly says Android and iOS are not supported today. The testing matrix is also honest that Cocoa is `MATRIX-007` L0 compile-only.

The problem is that the wider documentation set now contains multiple high-level artifacts whose titles or summaries can be read as stronger claims than the evidence supports. The cross-platform screenshot matrix advertises a 5-platform visual comparison, while Android and iOS are planned rather than current support lanes. Advanced-control plans repeatedly describe Mock, GTK4, Win32, and Cocoa conformance as the target, but Cocoa remains compile-only for existing CI and not runtime-equivalent.

**Board analysis:** This is not a marketing typo. It is a release governance issue. A project whose central promise is "native fidelity" must maintain a mechanical link between public claims and evidence level: Mock, compile-only native, native smoke, screenshot evidence, assistive-technology evidence, or production-ready parity.

**Remediation AR:** B-427.

### IND-002: Documentation encoding corruption is visible enough to damage trust

Several docs and backlog rows display mojibake artifacts such as `ΓÇ`, `Ãƒ`, and related sequences. These appear in high-traffic files including the README/backlog outputs and backend contributor documentation. The underlying content is usually recoverable, but the presentation suggests that some prior automation rewrote UTF-8 text through the wrong code page.

**Board analysis:** This is a credibility defect, not merely cosmetic. The project asks contributors to trust precise contracts around Unicode, IME, accessibility names, and platform text behavior. Visible encoding damage in project governance files weakens that claim.

**Remediation AR:** B-428.

### IND-003: Screenshot capture exists, but visual regression accountability is incomplete

The project has screenshot capture scripts, manifest verification, and galleries. The prior board correctly identified that this is not the same as regression detection. There is still no blessed-baseline diff gate with reviewable threshold policy, update workflow, and artifact retention rules.

**Board analysis:** Native GUI projects regress visually in ways that ordinary unit tests cannot see: clipped labels, wrong colors after theme changes, invisible focus rings, missing toolbar separators, or stale screenshots. The capture pipeline is valuable, but without baseline comparison the project can prove that images exist, not that the UI remained correct.

**Remediation AR:** B-429, linked to B-329 rather than replacing it.

### IND-004: Accessibility is structurally modeled but not user-verified

The accessibility model maps widget kinds to roles and exposes names/descriptions through the shared API. This is a meaningful foundation. The gap is runtime verification with actual assistive technologies: NVDA on Windows, Orca on Linux, and VoiceOver on macOS.

**Board analysis:** Accessibility cannot be certified solely by internal role mappings. Screen readers exercise name computation, state transitions, focus order, default actions, live regions, and platform adapter quirks. The project should treat assistive-technology runs as L5 evidence rather than as optional manual QA.

**Remediation AR:** B-430, complementing B-332 and B-333.

### IND-005: Backend and trait growth need ownership boundaries before the next capability wave

The `Backend` trait has grown substantially, and the Win32 backend is already large enough that local reasoning is harder than it should be. The previous board identified a method-group index and Win32 modular-refactor plan. This board adds a governance requirement: every new backend method should name its capability family, evidence level, fallback behavior, and parity owner when it is introduced.

**Board analysis:** Large traits are not automatically bad, but unclassified trait growth makes backend authors pay a tax. The project should make trait expansion auditable at the moment of change, not only after the fact in the book.

**Remediation AR:** B-431, complementary to B-414 and B-415.

### IND-006: App-example documentation can outrun executable behavior

The WYSIWYG editor is the clearest instance: docs and matrices describe a rich interaction loop, while the critical review found the native shell had not wired the full interaction state machine. The project has filed B-411, which is the correct immediate remediation.

This board sees a broader pattern risk. Example galleries, PRDs, and coverage ledgers can become aspirational unless generated from executable checks or explicitly labeled as planned.

**Board analysis:** Example apps are not decorative. They are adoption evidence. If a flagship example's docs claim interactions that the native example does not execute, the project needs a general example-contract audit, not just a one-off WYSIWYG fix.

**Remediation AR:** B-432, complementary to B-411.

---

## Scorecard

| Dimension | Score | Rationale |
|---|---:|---|
| Core architecture | 4.6 | Strong compile-time backend boundary, Mock oracle, and typed capability errors |
| Native parity readiness | 3.6 | Win32/GTK strong, Cocoa compile-only/runtime parity remains the main gap |
| Empirical evidence | 4.2 | Benchmarks and CI are strong; screenshots and accessibility need stronger gates |
| Documentation integrity | 3.7 | Book and docs are unusually broad, but claim drift and encoding damage are visible |
| Maintainability | 4.0 | Patterns are disciplined; trait/backend growth now needs explicit governance |
| Release readiness | 3.8 | Credible for informed contributors, not yet airtight for external adopter claims |

**Aggregate:** 4.18 / 5.00

---

## Required Remediation Actions

| AR | Backlog | Required outcome |
|---|---|---|
| IRB-001 | B-427 | Public claims map to explicit evidence levels across README, docs index, testing matrix, galleries, and advanced-control plans |
| IRB-002 | B-428 | Mojibake audit and UTF-8 guard prevent future encoding corruption in docs/backlog/book files |
| IRB-003 | B-429 | Visual regression baseline workflow turns screenshots into pass/fail evidence |
| IRB-004 | B-430 | Assistive-technology runtime test plan defines NVDA, Orca, and VoiceOver evidence gates |
| IRB-005 | B-431 | Backend trait expansion governance requires capability family, fallback, evidence, and parity-owner notes |
| IRB-006 | B-432 | Example-contract audit reconciles galleries/PRDs/coverage ledgers with executable behavior |

---

## Final Recommendation

The project should continue. The architecture is defensible, the implementation is substantial, and the existing remediation pace is high. The next phase should be less about adding another dozen capabilities and more about making the evidence system impossible to misread.

The board's central recommendation is simple: every public claim should carry its evidence level, and every evidence artifact should be reproducible by an external maintainer. If that discipline holds, native-gui-rs can move from impressive research prototype toward a credible production library without losing the honesty that made the earlier defense strong.
