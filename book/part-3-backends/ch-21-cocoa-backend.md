# Chapter 21: Cocoa Backend

You target macOS by enabling the `cocoa` feature. The backend lives in `crates/nrg-cocoa` and implements the `Backend` trait using `objc2` and AppKit.

**Current status (L3 evidence):** 56 of 61 screenshot examples now pass on Apple Silicon. `NSColorPanel` and `NSFontPanel` are fully native. `VulkanCanvas` correctly returns `UnsupportedWidget` per the CAP-026 decision. `NRGCanvasView` provides the host view for future Metal or custom drawing. Accessibility, IME, and high-DPI work through native controls.

## Key Implementation Notes

- Single `lib.rs` with safe wrappers around `objc2-app-kit`.
- `MacosBackend::new()` initializes the shared `NSApplication`.
- All widget creation routes through `WidgetSpec` → native NSView/NSControl.
- Event loop uses `NSEvent` polling integrated with the shared `Ui` model.
- Picker dialogs (`ColorDialog`, `FontDialog`) use live preview callbacks exactly as on other platforms.

**Honest note on gaps:** Full L4 accessibility evidence and Vulkan surface (degradation path) are still pending (backlog B-632, B-650–B-656). Three screenshot captures remain. See claim-evidence-ledger for exact rows.

## Formal Contract (see Appendix G)

The Cocoa lane obeys the lifecycle invariant and capability query. `VulkanCanvas` rejection is enforced at `create` time.

**Sources:** `crates/nrg-cocoa/src/lib.rs`, `apps/nrg-examples/examples/*_cocoa*` (where available), `meta/defense-critical-review-2026-09-24.md`, claim-evidence-ledger.md, `docs/decisions/cap-026-gpu-surface-contract.md`.

## Try it

On macOS: `cargo run --features cocoa --example gui_widget_button`. Compare with Mock run for identical widget graph and events.

(Updated for L3 progress, formal cross-reference, and PhD review findings on Cocoa maturity.)