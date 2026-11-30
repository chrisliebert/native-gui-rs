# Why Native GUI? Native Rust GUI Without Compromises

**The strategic wedge**: Genuine OS controls + production Mock backend for deterministic testing + pure MIT license.

### The Rust desktop dilemma
Most solutions force a choice:
- **Webview shells** (Tauri): Easy distribution but heavy runtime, web-like feel, limited native integration, and complex testing.
- **Immediate/retained custom renderers** (iced, egui, Vello): Beautiful but you reimplement accessibility, IME, theming, DPI, menus, and dialogs. Testing is visual only.
- **Heavy frameworks** (Slint, Qt bindings): Good fidelity but larger footprint or restrictive licensing.

**native-gui gives you a fourth path** — one shared Rust API that maps directly to the platform's own controls (Win32, GTK4, Cocoa, Web, TUI) while the Mock backend lets you test everything in CI without a display.

### Key advantages
- **Authentic native behavior** out of the box (MSAA/UI Automation, AT-SPI, NSAccessibility, system fonts, scrollbars, keyboard navigation).
- **Deterministic headless testing** — full E2E flows, layout regression, dialog interactions, canvas commands, and state machines run in `cargo test`.
- **Tiny footprint**: a bare window uses 11.8 MiB of working set on Windows x64, against 330 MiB for a bare Tauri 2 window once its WebView2 processes are counted ([benchmarks](../BENCHMARKS.md)).
- **No new language** — pure Rust, no HTML/JS or DSL required for most apps.
- **Commercial-friendly MIT** with optional paid Assurance support.

### Real-world evidence
- 76 widget and app examples with cross-platform screenshots across 5 platforms (Windows, Linux, macOS, Web, TUI).
- Internal tools (native-gui-builder, Drawing Board, CSV editor, spreadsheet, Log Viewer, Markdown Editor) already dogfood the stack.
- Claim-evidence ledger and testing matrix document parity with live runtime proof.

See the [Screenshot Gallery](screenshot-gallery.md), [ADOPTERS.md](../ADOPTERS.md), and [testing matrix](quality/testing-matrix.md).

**Ready to build?** Start with the [tutorial](guides/tutorial.md) or run `cargo run --features <backend-feature> --example gui_example_browser` (`windows-backend`, `cocoa-backend`, or `gtk-backend`).

native-gui is the native contract Rust desktop developers have been waiting for.
