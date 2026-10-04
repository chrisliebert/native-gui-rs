# Chapter 21 — Cocoa: The Road to macOS

You want your Rust application to feel at home on Apple Silicon. This chapter explains the current Cocoa backend, what is native today, and where the remaining gaps live.

**In this chapter:**
- How `MacosBackend` maps the shared model to AppKit.
- Live runtime evidence from the 56 captured screenshots.
- Honest status of `VulkanCanvas` and advanced controls.
- The safety-comment discipline enforced by the checker script.

The Cocoa backend is the youngest of the four lanes. It already powers the majority of the widget gallery (see screenshot gallery). You create it with `MacosBackend::new()` exactly as the tutorial demonstrates in its platform-specific section.

Most common widgets (Button, TextInput, Tabs, DataList, dialogs, color/font pickers) are fully native via `NSButton`, `NSTextField`, `NSTabView`, `NSColorPanel`, `NSFontPanel`, etc. The tutorial notes precisely which ones are production-ready on macOS.

## Current limitations (honest)

`VulkanCanvas` returns `UnsupportedWidget` on Cocoa (B-632, B-650–B-656). The proposed CAP-026 capability API is not yet implemented. You must guard GPU surfaces with the pattern shown in the tutorial and in `gui_widget_vulkan_canvas`.

Three screenshot captures remain pending; two Vulkan examples are intentionally unsupported. These gaps are tracked in the platform matrix (Appendix C) and the claim ledger.

## Safety and maintenance

Every `unsafe` block in the Cocoa implementation is accompanied by an adjacent `// SAFETY:` comment. The `check_safety_comments.py` script enforces this during CI. You follow the same discipline when extending the backend.

**Summary:** You get authentic AppKit behavior for the majority of the widget set today. Consult the tutorial for the exact supported surface and the defensive code you should write for features still maturing on macOS.

**Try it:** `cargo run --features cocoa --example gui_widget_button` (and all other non-Vulkan examples).

*Sources:* `crates/nrg-cocoa/src/lib.rs`, `docs/screenshot-gallery.md` (56/61 captured), `docs/guides/tutorial.md`, `docs/quality/claim-evidence-ledger.md` (T-003, T-004), backlog B-632/B-645/B-650–B-656, `scripts/check_safety_comments.py`.
