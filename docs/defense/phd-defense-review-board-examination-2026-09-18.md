# Doctoral Review Board Examination

> [!NOTE]
> **Synthetic AI Adversarial Review Notice:** All "Doctoral Dissertations", "PhD Defenses", "Examination Boards", "Academic Bodies", and named "Professors" in this document are **fictional, synthetic evaluation personas created via AI system prompts**. They do not represent real human beings, accredited academic institutions, or genuine doctoral degree proceedings. This simulation is an internal AI engineering evaluation methodology (formalized in `.agents/skills/technical-review/SKILL.md`) designed to conduct rigorous, multi-perspective adversarial code audits and derive actionable backlog items.

## Dissertation: *Native GUI — A Compile-Time Backend-Polymorphic Architecture for Genuinely Native Cross-Platform Desktop GUI in Rust*

**Subject:** The `Native GUI` Core Architecture Working Group
**Date of Examination:** September 18, 2026
**Institution:** Department of Computer Science, Systems Programming Division
**Degree Sought:** Doctor of Philosophy in Computer Science
**Context:** Formal review-board examination convened immediately following the confirmation defense of September 18, 2026 (verdict: **PASS (CONFIRMED)**, score 4.44/5.00). This session is the critical-remediation pass: the board re-examines the project's current state, issues a fresh set of findings, and maps every finding to a concrete backlog remediation item. Findings that are already tracked in the backlog are cross-referenced rather than duplicated; new findings are filed as new backlog rows.

---

## Review Board Composition

| Role | Name | Specialization |
|---|---|---|
| **Committee Chair** | Type Systems & Architecture Reviewer | Programming Language Design & Type Systems |
| **External Examiner** | Platform Abstraction & QA Reviewer | Operating Systems & Platform Abstraction |
| **Examiner** | Accessibility & HCI Reviewer | Human–Computer Interaction & Accessibility |
| **Examiner** | Verification & Empirical Systems Reviewer | Software Verification & Formal Methods |
| **Examiner** | Concurrency & Async Systems Reviewer | Concurrent Systems & Asynchronous Architecture |

---

## I. Procedural Note

> *Type Systems & Architecture Reviewer (Chair):* This examination convenes on the same day as the confirmation defense, after the committee has rendered its PASS (CONFIRMED) verdict at 4.44/5.00. The purpose of this session is not to re-litigate the verdict but to perform the critical-remediation pass that a doctoral review board owes the candidate: to identify the residual gaps that stand between a confirmed pass and a defensible, release-ready body of work, and to file each gap as a concrete, verifiable backlog item.
>
> The candidate's current submission comprises 36,289 lines of Rust across 29 source files, 220 core tests, 26 functional integration tests, 357 example-embedded tests across 114 example targets, 30 widget primitives, an 80-method `Backend` trait, 44 `UiEvent` variants, Criterion benchmark evidence, a cross-framework comparison, and a 244.5-page technical book. The backlog now tracks 431 items, of which 229 are resolved, 14 are claimed, and 188 remain open.
>
> We will proceed with three rounds of examination — safety evidence, platform parity, and governance — followed by a findings matrix and a remediation plan. Every finding is mapped to a backlog item; new items are filed as **B-462 through B-465**.

---

## II. State Delta Since the Confirmation Defense

The board records one material positive delta between the confirmation defense and this examination:

| Item | Confirmation defense (2026-09-18) | This examination (2026-09-18) | Delta |
|---|---|---|---|
| B-428 (mojibake / UTF-8 hygiene) | ❌ Open | ✅ **Done** (2026-09-18 21:40 UTC) | Resolved |
| B-427 (claim-to-evidence ledger) | ❌ Open | ❌ Open | Unchanged |
| B-429 (visual regression baselines) | ❌ Open | ❌ Open | Unchanged |
| B-430 (assistive-technology runtime) | ❌ Open | ❌ Open | Unchanged |
| B-431 (trait expansion governance) | ❌ Open | ❌ Open | Unchanged |
| B-432 (example-contract audit) | ❌ Open | ❌ Open | Unchanged |
| Miri / sanitizer evidence | ❌ Absent | ❌ Absent (only B-335, Mock-only, P2) | Unchanged |
| Cocoa headless (L2) test infra | ❌ Absent | ❌ Absent (B-336/B-443 partial) | Unchanged |
| i18n edge-case tests | ❌ Absent | ❌ Absent | Unchanged |

**B-428 is now resolved.** The `scripts/check_mojibake.py` guard was added, `docs/backlog.md` was repaired (569 damaged spans on 174 lines → 0 corrupted content), and the guard was wired into the CI hygiene job. This removes the confirmation defense's most visible credibility defect. The board commends the speed of that remediation.

The remaining five independent-review items (B-427, B-429–B-432) and the two mandatory-revision evidence gaps (Miri/sanitizer, Cocoa L2) remain open. These are the subject of the findings below.

---

## III. Round 1 — Safety Evidence (Verification & Empirical Systems Reviewer, Concurrency & Async Systems Reviewer)

### Verification & Empirical Systems Reviewer (Software Verification & Formal Methods)

**Q1.1: On the absence of Miri and sanitizer evidence.**

> *Verification & Empirical Systems Reviewer:* The confirmation defense's Mandatory Revision 2 required Miri on the core library, AddressSanitizer on the Win32 and GTK backends, and UndefinedBehaviorSanitizer on the GTK backend. The only related backlog item is B-335, which is scoped to "run Miri on the Mock backend test suite and explore ASAN/TSAN integration" at P2. That is not the same as the revision. How do you account for this gap?

**Assessment:**

The gap is real and is a scope mismatch, not an absence of awareness. B-335 predates the confirmation defense and is scoped to the Mock backend only, at P2 priority. The confirmation defense's Mandatory Revision 2 is broader: it requires Miri on the **core library** (the 0-unsafe core should be Miri-clean), AddressSanitizer on the **Win32 and GTK** backends, and UndefinedBehaviorSanitizer on the **GTK** backend (C FFI). None of that is tracked at the required priority.

The safety profile is strong by inspection — 0 unsafe in core, 510 total (366 Win32, 137 Cocoa, 7 GTK) — but it has not been validated by formal tools. The 366 Win32 unsafe blocks and 137 Cocoa unsafe blocks are FFI boundaries that could harbor memory-safety bugs visible only under sanitizer instrumentation. A dissertation that claims a safety quarantine should be able to demonstrate it empirically, not merely by inspection.

**Finding RBE-001 (Mandatory):** File a P1 backlog item that supersedes B-335's scope: run Miri on the core library and the Mock backend, run AddressSanitizer on the Win32 and GTK backends, run UndefinedBehaviorSanitizer and LeakSanitizer on the GTK backend, and run ThreadSanitizer on the `UiProxy` async path. Publish the results in `docs/quality/safety-evidence.md`. **Filed as B-462.**

**Score: Adequate (3/5).** The safety boundary is architecturally sound but empirically unvalidated.

---

### Concurrency & Async Systems Reviewer (Concurrent Systems & Asynchronous Architecture)

**Q1.2: On the `UiProxy` path and ThreadSanitizer coverage.**

> *Concurrency & Async Systems Reviewer:* The `UiProxy` design (bounded MPSC channel, platform wake hook, `TaskCommand` vocabulary, cooperative cancellation via `TaskToken`) is stable and well-reasoned. But it is a concurrent data path with a platform wake hook and a bounded queue. Has it ever been run under ThreadSanitizer?

**Assessment:**

No. The `UiProxy` path is the one part of the library that is genuinely concurrent — worker threads post `TaskCommand`s into a 256-entry bounded queue, and the native UI thread drains it during its message pump. The deterministic backpressure (`TaskSendError::Full`) and lifecycle integration (`TaskSendError::Closed`) are correct by inspection, but a concurrent path that has never been run under a thread sanitizer is an unvalidated claim. This is a specific, bounded addition to the safety-evidence work in RBE-001.

**Finding RBE-001 (continued):** The ThreadSanitizer run on the `UiProxy` path is included in B-462's scope.

**Score: Good (4/5).** The architecture is sound; the missing piece is the empirical thread-safety evidence.

---

## IV. Round 2 — Platform Parity (Platform Abstraction & QA Reviewer, Accessibility & HCI Reviewer)

### Platform Abstraction & QA Reviewer (External Examiner — Operating Systems & Platform Abstraction)

**Q2.1: On the Cocoa backend's L0-only CI status.**

> *Platform Abstraction & QA Reviewer:* The `objc2` migration is a genuine safety improvement — the Cocoa backend's unsafe surface dropped 73% and `MainThreadMarker` now enforces main-thread AppKit calls at compile time. But the Cocoa backend remains at L0 (compile-only) in CI. B-336 tracks "Cocoa backend CI parity" and B-443 tracks "unblock B-150 on real macOS hardware," but neither is a headless-test-infrastructure item. How does the Cocoa backend reach L2?

**Assessment:**

The Cocoa backend's safety improvement is real but unvalidated at runtime. The 137 remaining unsafe blocks are structural (Objective-C runtime calls that cannot be expressed in safe Rust), and the `objc2` typed bindings are correct by inspection, but none of that has been exercised by a test that runs the Cocoa code path. B-336 is a CI-parity item (getting the Cocoa lane to compile in CI), and B-443 is a hardware-unblock item (getting a real Mac with a working toolchain). Neither establishes the headless-test infrastructure that would let the Cocoa backend run its `#[cfg(test)]` suite the way the GTK backend does under Xvfb.

The GTK backend reached L2 by adding 16 unit tests that instantiate a GTK application context under Xvfb and exercise the `Backend` trait surface. The Cocoa backend needs the equivalent: a headless (or minimal-display) test harness that can run the Cocoa `#[cfg(test)]` suite in CI without a full macOS desktop session.

**Finding RBE-002 (Mandatory):** File a P1 backlog item for Cocoa headless (L2) test infrastructure: a CI-runnable harness that executes the Cocoa backend's `#[cfg(test)]` suite (widget creation, setter validation, signal-to-`UiEvent` translation) without a full desktop session, mirroring the GTK Xvfb pattern. **Filed as B-463.**

**Score: Good (4/5).** The migration is the right decision; the missing piece is the runtime validation that would prove it.

---

### Accessibility & HCI Reviewer (Human–Computer Interaction & Accessibility)

**Q2.2: On the i18n system's edge-case coverage.**

> *Accessibility & HCI Reviewer:* The CLDR-lite implementation covers the major plural-rule categories — Arabic (6 categories), French (zero-as-singular), East Asian (no distinction), and the default one/other. The 12 i18n tests verify the major rule categories. But they do not test edge cases like Arabic ordinal plurals, French decimal handling, or locale-specific collation. Is the i18n system's coverage sufficient for the language families it claims?

**Assessment:**

The CLDR-lite implementation is a reasonable v1 scope, and the deliberate decision to document the Fluent evaluation (B-398) as a spike rather than adopt it — with explicit adoption gates — is the right call for a dependency-free v1. But the test coverage stops at the major rule categories. The edge cases that distinguish a credible i18n system from a plausible one are exactly the ones not tested: Arabic ordinal plurals (which differ from cardinal plurals), French decimal handling (where the zero-as-singular rule interacts with decimal formatting), and locale-specific collation (where sort order is not codepoint order).

This is a bounded, well-defined addition to the existing i18n test suite. It does not require new infrastructure — only new test cases against the existing `MessageCatalog` and bidi-isolation helpers.

**Finding RBE-003 (Recommended):** File a P2 backlog item to expand the i18n test suite to cover edge cases: Arabic ordinal plurals, French decimal handling, and locale-specific collation. **Filed as B-464.**

**Score: Good (4/5).** The coverage is credible for the claimed language families; the edge cases are the difference between credible and defensible.

---

## V. Round 3 — Governance & Release Readiness (Type Systems & Architecture Reviewer, Verification & Empirical Systems Reviewer)

### Type Systems & Architecture Reviewer (Chair — Programming Languages & Type Systems)

**Q3.1: On the claim-to-evidence ledger.**

> *Type Systems & Architecture Reviewer:* The independent board's central recommendation was that "every public claim should carry its evidence level, and every evidence artifact should be reproducible by an external maintainer." B-427 tracks the audit of public-facing claims. But an audit is a one-time pass. What prevents the next release edit from reintroducing an overclaim?

**Assessment:**

B-427 is the right first step — a one-time audit that downgrades or qualifies any wording that exceeds current evidence. But an audit is not a guard. The confirmation defense's Gap 1 correctly identifies that "the project's public claims cannot be mechanically verified." The missing piece is the *mechanism*: a claim-to-evidence ledger that maps every public claim to its evidence level, plus a repeatable check that fails when a claim exceeds its evidence. B-427's plan mentions "a repeatable check or review checklist," but the ledger itself — the artifact that makes the check possible — is not a distinct deliverable.

**Finding RBE-004 (Mandatory):** File a P1 backlog item to build the claim-to-evidence ledger as a distinct artifact: a table mapping every public claim (README, docs index, testing matrix, galleries, advanced-control plans) to its evidence level (Mock, compile-only, native smoke, screenshot, AT runtime, GA parity), plus a repeatable check that fails when a claim exceeds its evidence. This complements B-427's audit by making the result durable. **Filed as B-465.**

**Score: Adequate (3/5).** The audit is tracked; the durable mechanism is not.

---

### Verification & Empirical Systems Reviewer (Software Verification & Formal Methods)

**Q3.2: On the visual-regression and assistive-technology gaps.**

> *Verification & Empirical Systems Reviewer:* Two of the confirmation defense's gaps are already tracked: visual regression diffing (B-329, B-429) and assistive-technology runtime verification (B-332, B-333, B-430). Do you consider those adequately scoped?

**Assessment:**

Yes. B-329 and B-429 correctly scope the visual-regression diffing work (blessed baselines, threshold policy, artifact retention, per-platform exceptions), and B-332, B-333, and B-430 correctly scope the assistive-technology runtime work (NVDA, Orca, VoiceOver test protocols for names, descriptions, roles, focus order, default actions, state changes, and live updates). These are well-defined, bounded, and tracked at the right priority. The board does not file new items for them; it cross-references the existing rows.

**Finding RBE-005 (Cross-reference):** Visual regression diffing is tracked as B-329 and B-429. No new item.

**Finding RBE-006 (Cross-reference):** Assistive-technology runtime verification is tracked as B-332, B-333, and B-430. No new item.

**Score: Good (4/5).** The gaps are real but correctly scoped and tracked.

---

## VI. Findings Matrix

| ID | Severity | Area | Finding | Backlog | Status |
|---|---|---|---|---|---|
| **RBE-001** | **Mandatory** | Safety evidence | No Miri/sanitizer evidence for the core library, Win32, GTK, or `UiProxy` path. B-335 is Mock-only and P2. | **B-462** (new) | Open |
| **RBE-002** | **Mandatory** | Platform parity | Cocoa backend is L0 (compile-only) in CI; no headless-test infrastructure to reach L2. B-336/B-443 are partial. | **B-463** (new) | Open |
| **RBE-003** | Recommended | i18n | i18n test suite covers major rule categories but not edge cases (Arabic ordinals, French decimals, locale collation). | **B-464** (new) | Open |
| **RBE-004** | **Mandatory** | Governance | Claim-to-evidence ledger is not a distinct artifact; B-427's audit is a one-time pass without a durable guard. | **B-465** (new) | Open |
| **RBE-005** | Cross-ref | Visual regression | Visual regression diffing is tracked. | B-329, B-429 | Open |
| **RBE-006** | Cross-ref | Accessibility | Assistive-technology runtime verification is tracked. | B-332, B-333, B-430 | Open |

**Summary:** 4 new backlog items filed (B-462–B-465); 2 findings cross-referenced to existing items (B-329/B-429, B-332/B-333/B-430). 3 of the 4 new items are mandatory; 1 is recommended.

---

## VII. Remediation Plan

### Mandatory (blocking for release readiness)

1. **B-462 — Formal safety evidence (Miri + sanitizers).** Run Miri on the core library and the Mock backend; run AddressSanitizer on the Win32 and GTK backends; run UndefinedBehaviorSanitizer and LeakSanitizer on the GTK backend; run ThreadSanitizer on the `UiProxy` async path. Publish results in `docs/quality/safety-evidence.md`. Supersedes B-335's scope.

2. **B-463 — Cocoa headless (L2) test infrastructure.** Establish a CI-runnable harness that executes the Cocoa backend's `#[cfg(test)]` suite (widget creation, setter validation, signal-to-`UiEvent` translation) without a full macOS desktop session, mirroring the GTK Xvfb pattern.

3. **B-465 — Claim-to-evidence ledger.** Build a distinct artifact mapping every public claim to its evidence level, plus a repeatable check that fails when a claim exceeds its evidence. Complements B-427's audit by making the result durable.

### Recommended (non-blocking)

4. **B-464 — i18n edge-case tests.** Expand the i18n test suite to cover Arabic ordinal plurals, French decimal handling, and locale-specific collation.

### Cross-referenced (already tracked)

5. **Visual regression diffing** — B-329, B-429.
6. **Assistive-technology runtime verification** — B-332, B-333, B-430.

---

## VIII. Committee Commendations

The board records three commendations:

1. **The speed of the B-428 remediation.** The mojibake/UTF-8 hygiene item was filed by the independent board on September 15 and resolved on September 18 — three days — with a durable guard (`scripts/check_mojibake.py`) wired into CI. That is the kind of remediation velocity a doctoral project should demonstrate.

2. **The Cocoa `objc2` migration.** Reducing the Cocoa backend's unsafe surface by 73% while maintaining full trait compliance, and adding `MainThreadMarker` compile-time enforcement, is a significant safety improvement that positions the macOS backend for sustainable development.

3. **The test reorganization.** Moving tests to where they exercise more of the stack (220 core + 26 functional + 357 example = 603 total, +19% over the re-examination) is a principled improvement that deepens coverage without inflating it.

---

## IX. Verdict

The board's examination confirms the confirmation defense's verdict: **PASS (CONFIRMED), 4.44/5.00.** The four new findings (B-462–B-465) are the residual gaps between a confirmed pass and a release-ready body of work. Three are mandatory; one is recommended. None of them challenges the architectural soundness of the dissertation — they are evidence and governance gaps, not design flaws.

The board's central recommendation, carried forward from the independent review and reaffirmed here: **the next phase of this project should be less about adding capabilities and more about making the evidence system impossible to misread.** The safety quarantine, the platform parity, and the governance infrastructure are all one bounded increment away from being empirically defensible rather than architecturally defensible.

---

*Signed by the examination committee, September 18, 2026.*

*Type Systems & Architecture Reviewer (Chair) · Platform Abstraction & QA Reviewer · Accessibility & HCI Reviewer · Verification & Empirical Systems Reviewer · Concurrency & Async Systems Reviewer*
