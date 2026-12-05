# Why Native GUI?

**In short:** real OS controls, a headless Mock backend for repeatable tests, and an MIT license.

### The Usual Trade-Off
Rust desktop toolkits tend to make you pick one of three paths:
- **Webview shells** (Tauri): easy to ship, but the app carries a browser runtime, feels like a web page, has to reach the OS through a bridge, and is harder to test.
- **Custom-drawn toolkits** (iced, egui, Vello-based UIs): you control every pixel, but the toolkit has to rebuild accessibility, input methods (IME), theming, DPI scaling, menus and dialogs itself, and you test with whatever tools that toolkit provides.
- **Larger frameworks** (Slint, Qt bindings): good fidelity, but a bigger footprint, a new markup language, or licensing terms to work through.

**native-gui takes a fourth path.** One Rust API maps straight onto each platform's own controls (Win32, GTK4, Cocoa), with Web and TUI backends for the browser and the terminal. The Mock backend lets you test all of it in CI without a display. It's a bit like writing a letter once and having it delivered in each country's own language, by that country's own post office.

### What You Get
- **Native behavior out of the box:** accessibility (MSAA/UI Automation, AT-SPI, NSAccessibility), system fonts, scrollbars and keyboard navigation all come from the OS.
- **Headless tests that give the same answer every run:** full end-to-end flows, layout checks, dialog interactions, canvas commands and state machines run in `cargo test`.
- **A small footprint:** a bare window uses 11.8 MiB of working set on Windows x64. A bare Tauri 2 window uses 330 MiB once its WebView2 processes are counted ([benchmarks](../BENCHMARKS.md)).
- **No new language:** it's plain Rust. Most apps need no HTML, JavaScript or UI markup.
- **MIT licensed**, with optional paid Assurance support if you want help.

### Where It's Used
- 81 widget and app examples, with screenshots on 5 platforms (Windows, Linux, macOS, Web and TUI).
- The repository's own apps are built on it: the GUI builder, Drawing Board, CSV editor, spreadsheet, Log Viewer and Markdown Editor.
- The claim-to-evidence ledger and the testing matrix record which claims have runtime evidence, and on which platforms.

See the [Screenshot Gallery](screenshot-gallery.md), [ADOPTERS.md](../ADOPTERS.md), and [testing matrix](quality/testing-matrix.md).

**Ready to build?** Start with the [tutorial](guides/tutorial.md) or run `cargo run --features <backend-feature> --example gui_example_browser` (`windows-backend`, `cocoa-backend`, or `gtk-backend`).
