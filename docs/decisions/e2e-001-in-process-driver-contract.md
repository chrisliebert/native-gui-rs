# E2E-001 ADR: Owned in-process automation with honest capabilities

- **Date:** 2026-10-03
- **Status:** Accepted design contract for B-754; initial implementation in B-755/B-756
- **Owner:** Native GUI maintainers; implementation owners are B-755-B-767 claimants
- **Epic:** B-753 in the [live backlog](../backlog.md)
- **Normative detail:** [E2E design](../design/e2e-testing-framework.md)
- **Execution plan:** [M19](../roadmaps/product-improvements-roadmap.md#m19-native-end-to-end-automation)

## Context

The following context and numbered decisions record the design baseline.
Current implementation status: Mock core and initial native adapters have
landed, with GTK action/readback runtime evidence and compile-only Win32
button activation. See [M19](../roadmaps/product-improvements-roadmap.md#m19-native-end-to-end-automation)
for remaining action, readiness, capture, dialog, and parity gates.

The shared Backend/Ui contract supports widget creation, setters, limited
activation and event delivery, while Mock supplies injection fixtures.
AccessibilitySpec already supplies role/name metadata. These are foundations,
not a portable locator/input/capture framework. Ui's widget map is private;
WidgetId is local to one Ui; automation names/test-ids do not exist as general
WidgetSpec metadata.

Native work is thread-affine. GTK confirmation is asynchronous, but Win32
MessageBoxW and Cocoa NSAlert runModal block. Ui returns a confirm token only
after its backend call returns; sequential activate-then-wait cannot automate
those blocking dialogs. Event-loop wake hooks are not proof of nested-modal
progress. The Win32 capture helper is private test code with assertions, not a
reusable error-returning screenshot API.

The [CAP-026 capture ADR](cap-026-screen-capture-contract.md) is also a proposal;
its broader desktop targets and proposed error/type names are not implemented
prerequisites for E2E.

## Decision

1. Define `native_gui::e2e` behind an opt-in feature named `e2e`. This ADR adds neither
   the feature nor its module. No native backend, remote transport or artifact
   writer is activated automatically by the proposed feature.
2. Driver owns Ui and the application's event handler on the UI thread.
   Element is a detached, non-Send/non-Sync, session-bound WidgetId handle;
   operations revalidate it through Driver. One event owner preserves normal
   callbacks, dispatch order and application effects.
3. Locators address shared IDs, separate explicit automation name/test-id
   bindings, effective accessible role+label, kind/text and scoped parent
   chains. Enumeration must use the authoritative shared graph, not ID probing
   or foreign desktop accessibility scraping.
4. Native actions require a proven native path. Distinguish Simulated,
   SemanticNative and separately requested HardwareNative fidelity. No silent
   `set_*` fallback may count as native input.
5. Query `Capability::{Supported, Unsupported}` per operation/target.
   Unsupported E2E actions/capture return current
   `GuiError::UnsupportedWidget("e2e.<operation>")`; query reasons provide
   detail. Existing unrelated UnsupportedCapability behavior is preserved.
   Invalid input/timeouts use explicit current Backend errors, not fictional
   new variants or panics.
6. Waits use a finite monotonic deadline, bounded service slices and no replay
   after uncertain side effects. A separate harness process watchdog covers
   blocking callbacks; polling an unbounded dispatcher is not sufficient.
7. Discover all owned secondary windows and transient native dialogs.
   Pre-arm one-shot bounded dialog plans before potentially blocking activation;
   adapters service native modal loops without reborrowing Ui. Unsupported
   modal families remain unsupported until their native fixtures pass.
8. Capture owns RGBA8 bytes, scope/scale and provenance. Window, Widget,
   Dialog and surface-relative Region targets exclude desktop/foreign windows.
   B-757 reconciles types with CAP-026 without assuming that proposal landed.
9. Artifact writes require explicit policy, bounded output, path confinement
   and secret handling. Remote automation is separate B-765 with its own
   proposed opt-in and security review; no listener belongs to base `e2e`.

These are design decisions, not claims that native actions or captures work
today. Exact Backend method internals and native synthesis/capture mechanisms
remain child implementation choices subject to the normative design criteria.

## Alternatives Considered

| Alternative | Why not the base contract |
|---|---|
| External WebDriver/OS accessibility only | Does not expose shared identity or deterministic Mock; adds permission/process boundaries before core conformance |
| Setter plus event injection on every backend | Can bypass native behavior and turn model-only tests into false E2E evidence |
| Worker-thread Driver sharing Ui/native pointers | Violates GTK/AppKit thread ownership and mutable borrowing; UiProxy is not a driver RPC |
| Activate, then enumerate any desktop dialog | Cannot progress blocking modals and risks driving another application's surface |
| One backend-wide supported flag | Hides per-widget, permission, target and fidelity differences |
| Ship CAP-026 desktop capture as E2E fallback | Widens capture scope/permissions and assumes an unimplemented design |

## Consequences and Gates

- API syntax is portable; supported actions and fidelity remain explicit.
  Mock evidence never establishes native input, pixels or modal behavior.
- B-755 needs identity/registry/enumeration plus app-handler integration;
  B-756/B-757 extend Backend with honest defaults. No unconditional Send/Sync
  guarantee or new GuiError variant is implied.
- B-761 must demonstrate modal ownership and UI-thread scheduling; B-762 must
  demonstrate bounded waits and watchdog behavior. Otherwise refuse the
  affected capability rather than weakening the thread contract.
- Native runtime/permission/capture acceptance is host-gated. Compilation or
  documentation checks cannot close those gates.
- B-767 owns later book/changelog/claims updates. B-754 completes only the
  design, this ADR and M19, leaving source/manifests untouched.

## Reconsideration

Reopen this ADR if bounded native pumping cannot meet the design's controlled
timeout fixture, modal servicing requires reentrant Ui access, shared capture
types conflict with CAP-026, or a transport extends beyond the in-process trust
boundary. Maintainers resolve the contract before the affected child advertises
support; unsupported capabilities remain explicit meanwhile.
