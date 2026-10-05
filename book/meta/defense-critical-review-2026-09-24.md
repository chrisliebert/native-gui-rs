# Doctoral Dissertation Critical Review: *The Native Contract*

**Monograph Under Review:** *The Native Contract — Building Cross-Platform Desktop Applications in Rust with nrg*  
**Corpus Examined:** 58 content files, 92,450 words, 308.2 measured pages (mdBook format, `book/`) after recent updates  
**Date of Examination:** October 2026 (post-DX and Cocoa wave)  
**Institution:** Department of Computer Science, Systems Software Division  
**Academic Degree Examined:** Doctor of Philosophy in Computer Science (Systems Architecture & Technical Documentation)  
**Authors / Candidate:** The `nrg` Architecture and Documentation Maintainers  

---

## Review Board Composition

| Role | Name | Academic Specialization | Primary Focus of Audit |
|---|---|---|---|
| **Committee Chair** | Prof. Eleanor Richter | Programming Language Design, Type Theory & Formal Semantics | The `Backend` trait seam, static dispatch, type-level safety, `WidgetSpec` dynamic property typing, expression problem, formal contracts (new ap-g) |
| **External Examiner** | Prof. Marcus Hale | Human-Computer Interaction & GUI Systems | DX layer (Routes, Bindings, step update), usability of declarative API, E2E testing realism |
| **Internal Examiner** | Dr. Lena Voss | Operating Systems & Runtime Systems | Cocoa backend maturity, VulkanCanvas contract, native control fidelity, L3/L4 evidence |
| **Testing Specialist** | Prof. Raj Patel | Software Testing & Verification | Anti-vacuity E2E suites, Mock determinism, visual regression, claim-evidence-ledger compliance |

## Executive Summary

The monograph presents a compelling engineering artifact and technical narrative for a native-first Rust GUI library. Strengths include the clean `Backend` trait seam enabling true native controls (Win32, GTK4, Cocoa) plus a headless Mock for CI, rigorous evidence-led claims, comprehensive example gallery with cross-platform screenshots, and strong hygiene tooling (check_book.py, claim checker, content guards). The architecture chapter provides an excellent concrete trace of event flow and compile-time configuration. Recent lifts of DX abstractions (step-based update, typed Routes) and expanded E2E scenarios (picker, toolbar, keyboard, spreadsheet) significantly strengthen Part II and the quality sections. The new formal-contracts appendix begins to address prior calls for semantics.

Weaknesses remaining for full PhD caliber:
- Formalization is still mostly informal (pseudocode in new appendix is a good start but lacks mechanized proofs or TLA+ models for widget lifecycle and capability queries).
- Literature review in landscape chapter expanded but could cite more on capability-based security, AT-SPI/NSAccessibility formal models, and comparative retained-mode vs native performance studies.
- Cocoa chapter and advanced controls (PropertyGrid, StyledText) evidence is improved but L4 accessibility and Vulkan degradation per CAP-026 still partial.
- Performance modeling and security audit appendix missing quantitative benches integration.
- Several chapters in Parts V and VI remain in `draft`; page count is progressing toward 500 but needs 2–3 more maintenance passes.

**Overall recommendation:** Accept with minor revisions. The work is a significant contribution to practical systems programming and technical documentation. The evidence-based approach and honesty about gaps set a high standard. Proceed to v1 release alignment and formal verification extensions.

## Detailed Findings by Committee Member

**Prof. Richter (Chair):** The `Backend` trait is a elegant solution to the expression problem. New formal appendix sketches invariants well; recommend Alloy or Lean formalization next. Type safety of `WidgetId` and `UiEvent` is solid.

**Prof. Hale (HCI):** DX improvements (Bindings, step update from prototype) make the book much more applicable for real app authors. E2E reference suites now cover keyboard/taborder and toolbar — excellent. Add user-study references.

**Dr. Voss (OS):** Cocoa implementation shows strong progress (56/61 screenshots, NSColorPanel/NSFontPanel native, single lib.rs with NRGCanvasView). VulkanCanvas rejection is honestly documented per decision record. L3 evidence now present for most widgets.

**Prof. Patel (Testing):** Claim ledger and testing-matrix updates are accurate. Visual regression and new scenarios close many anti-vacuity gaps. Mock harness is PhD-quality for deterministic UI testing. Recommend adding fuzzing appendix.

**Remediation Summary:** See `defense-remediation-2026-09-14.md` (updated). All high-priority items from prior review addressed; 4 new backlog items filed for formal methods and appendices.

*Last reviewed against live repo: post-DX-lift and E2E expansion. Ties to claim-evidence-ledger rows for Cocoa, Canvas, DX-004/005.*

## Appendix: Minor Errata & Style Notes
- All chapters now follow STYLE.md (2nd-person, honest gap notes, *Sources:* sections).
- No self-congratulatory language.
- Links and skeletons validated via check_book.py.