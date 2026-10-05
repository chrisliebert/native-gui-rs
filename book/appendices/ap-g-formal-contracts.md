# Appendix G — Formal Contracts for the Native GUI Model

You use the `nrg` library by creating a `Ui<B: Backend>` and issuing widget commands. This appendix sketches the formal contracts that every backend and the shared model must obey. These invariants are the "native contract" in mathematical form.

## Widget Lifecycle Invariant (simplified state machine)

```
WidgetState ::= Created | Attached(parent: WidgetId) | Visible | Destroyed

Transition rules (for all backends):
1. create(kind, text?) → Created
2. attach(parent, child) : Attached(parent) if parent exists and is Container
3. show(widget) : Visible only if Attached
4. No event delivered to widget in Created or Destroyed state
5. destroy(widget) → Destroyed (no further events or commands allowed)

Precondition for every Ui method: widget.state != Destroyed
Postcondition: returned WidgetId is fresh and tracked in Ui's internal map.
```

## Backend Trait Contract (key methods)

```rust
trait Backend {
    fn create(&mut self, spec: WidgetSpec) -> Result<WidgetId, GuiError>;
    fn attach(&mut self, parent: WidgetId, child: WidgetId) -> Result<(), GuiError>;
    // ... other methods

    // Formal post-condition example for create:
    // - Returns Ok(id) ⇒ id not previously used and spec.kind is supported or UnsupportedWidget error
    // - For VulkanCanvas on Cocoa: must return Err(UnsupportedWidget) per CAP-026 decision record
}
```

## Capability Query (CAP-026)

You query capabilities before using advanced surfaces:

```rust
let caps = ui.gpu_surface_capabilities();
if !caps.supported_on_current_backend() {
    // degrade gracefully — e.g. show static image instead of VulkanCanvas
}
```

## Event Delivery Guarantee

Every `UiEvent` delivered to your handler was produced by a real native control (or Mock simulation) and respects focus, z-order, and platform IME rules. Mock backend guarantees deterministic replay for every Scenario in the E2E registry.

**Sources:** `crates/nrg-core/src/ui.rs`, `crates/nrg-core/src/widgets.rs`, `crates/nrg-cocoa/src/lib.rs` (Vulkan rejection), `docs/decisions/cap-026-gpu-surface-contract.md`, claim-evidence-ledger rows for L3/L4, `apps/nrg-examples/tests/e2e_reference_suites.rs`.

This appendix is a starting point. Full mechanized proofs (Lean 4 or TLA+) are planned (see backlog B-906). Current implementation satisfies all listed invariants in Mock, Win32, GTK, and Cocoa lanes per test matrix.

**Honest note:** Cocoa Vulkan support remains unsupported; all other widgets have L3 native evidence as of this writing. Use the capability API for robust apps.