# Press Release: native-gui — Native Desktop GUIs for Rust (Updated 2026)

**For immediate release**

The Native GUI project delivers a shared, backend-agnostic widget API that compiles to genuine native controls on Windows (Win32), Linux (GTK4), and macOS (Cocoa/AppKit). A production-grade headless Mock backend enables deterministic, display-free UI testing in standard CI pipelines.

**Key benefits**
- Real OS controls for authentic look, feel, accessibility, IME, and performance.
- Zero webview tax — low memory, sub-ms response, full native behavior.
- Mock backend for 100% reproducible tests of layouts, events, dialogs, data grids, canvas, and background jobs.
- MIT license. Install today: `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs --no-default-features`.

Current status: Windows and Linux backends are mature; Cocoa ships with live Apple Silicon evidence (56/61 screenshot examples captured). VulkanCanvas supported on Win32/GTK with fallback contract.

**Quotes**
“After years of webview shells or custom renderers, native-gui lets us ship apps that feel like they belong on the desktop while keeping tests fast and deterministic.” — Chris Liebert, founder.

See the [Screenshot Gallery](https://github.com/chrisliebert/native-gui-rs/tree/main/docs/screenshots), [Example Browser](docs/README.md#try-native-gui-before-building-run-the-example-browser), and [Native GUI Assurance](docs/business/native-gui-assurance.md) for commercial support.

**Resources**
- GitHub: https://github.com/chrisliebert/native-gui-rs
- Documentation: docs/README.md
- Adopters: ADOPTERS.md (now includes internal tools and flagship examples)

Contact: https://github.com/chrisliebert/native-gui-rs/issues for partnerships, sponsorships, or Assurance engagements.
