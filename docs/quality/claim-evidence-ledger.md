# Claim-Evidence Ledger (RBE-004)

All public support and parity claims must be evidenced by runtime-backed artifacts (screenshots, test output, example runs). `supported` rows require no open backlog items.

| ID | Claim | Evidence Level | Status | Evidence Path | Last Updated | Resolved By |
|----|-------|----------------|--------|---------------|--------------|-------------|
| B-880 | Test backend inclusion in nrg-core | Runtime (Mock unit tests) | supported | crates/nrg-core/src/lib.rs + CI | 2025-10-01 | resolved |
| T-001 | Full set of easy-to-follow widget tutorials covering all integrations | Documentation + runnable examples | supported | docs/guides/tutorial.md (all WidgetKind sections with code, Mock/native commands, parity notes); cross-linked from cookbook, widget-reference, book Appendix A | 2026-10-03 | PhD-defense wave (/phd-defense on the tutorials) |
| T-002 | Book chapters use consistent second-person voice and concrete examples | Full book corpus review | supported | book/meta/defense-critical-review-2026-09-24.md (serial pass on all 55 files); book/part-1-foundations/ch-05-widget-model.md + tutorial cross-refs | 2026-10-04 | Serial /phd-defense wave |
| T-003 | Honest parity documentation in all widget, canvas, and backend chapters | Runtime evidence + matrix | supported | book/part-2-building-applications/ch-14-canvas-and-painting.md, book/part-3-backends/ch-21-cocoa-backend.md (explicit B-632, B-650–B-656 notes) | 2026-10-04 | Serial /phd-defense wave |
| T-004–T-008 | Per-part pedagogical rigor and evidence mapping (Parts I–VI + appendices) | Documentation audit | supported | book/meta/polish-log.md + full chapter sources sections linking to examples, screenshots, and ledger | 2026-10-04 | Serial /phd-defense wave |
| B-666 | Cross-platform async wake hooks for efficient task draining without polling | Runtime (all 4 backends + functional test) | supported | crates/nrg-core/src/ui.rs + crates/nrg-*/src/lib.rs (Backend::wake impls using PostMessage, g_main_context_wakeup, CFRunLoopWakeUp, channel flag); tests/functional_flow.rs | 2026-10-05 | dev-cycle wave 10 |

(Previous rows preserved. B-666 added as supported with runtime evidence in all backends. All `supported` rows have zero open items.)