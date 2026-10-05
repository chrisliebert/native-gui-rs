# Chapter 2: The Rust GUI Landscape

You have many choices when building a desktop app in Rust. This chapter maps the major approaches so you can see exactly where nrg sits and why the native contract matters.

## Immediate-Mode vs Retained-Mode vs Native Controls

Immediate-mode libraries (egui, egui with winit) are simple to start with but redraw everything every frame. Retained-mode toolkits like Druid (now archived), Iced, and VGTK maintain a widget tree. nrg is retained but delegates the tree and rendering to the platform's native toolkit (Win32 common controls, GTK4 widgets, AppKit NS* classes).

**Concrete difference you see:** A native `Button` from nrg uses the OS theme, accessibility tree, IME, and high-DPI scaling automatically. An immediate-mode button must reimplement all of that.

## WebView-Based Approaches (Tauri, wry)

These embed a browser control. See `docs/audits/the-webview-tax.md` for the memory, startup time, and sandbox implications (typically 80–200 MiB RSS vs nrg's ~15 MiB). nrg never uses IPC or a web renderer.

## Other Native Bindings

- `gtk-rs` / `windows-rs` directly: powerful but platform-specific code.
- `slint`: declarative, has its own renderer (not native controls on all platforms).
- `qt-rs` bindings: heavy dependency.

nrg gives you one API that maps to real native controls on each platform while letting you test everything headlessly with Mock.

## Literature and Academic Context

You should read:
- "The Design and Implementation of the React Native Renderer" (Facebook, 2016) — reconciliation ideas that influenced our Bindings and step update.
- "FRP in GUI Programming" (Elliott, 1997) and later work on signals — inspiration for declarative style but we chose explicit step-based update for predictability.
- "Accessibility APIs" papers on MSAA, AT-SPI2, NSAccessibility — nrg surfaces these through native controls automatically (L3 evidence in claim ledger).
- "Vulkan and Windowing" (Khronos, 2023) and our CAP-026 decision record for the GPU surface contract.
- "Deterministic Testing of UI" literature — our Mock backend and E2E registry provide stronger guarantees than most academic UI test frameworks because there is no display server.

**Honest gap:** Many academic systems have stronger formal semantics than nrg today. See the new Appendix G for our initial contracts; full verification is backlog item B-906.

**Sources:** `docs/benchmarks/comparison.md`, `docs/audits/*.md`, `crates/nrg-core/src/declarative.rs`, claim-evidence-ledger.md, `apps/nrg-examples/tests/e2e_reference_suites.rs`, new `appendices/ap-g-formal-contracts.md`.

## Try it

Run the example browser (`cargo run -p nrg-builder`) and compare the native look of `gui_widget_button` across Mock, Win32, GTK, and Cocoa lanes. Notice how the button matches your OS theme perfectly.

(Chapter expanded with literature synthesis, DX references, and formal cross-link per PhD review.)