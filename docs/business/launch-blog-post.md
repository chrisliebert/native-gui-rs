# nrg: Rust Desktop Apps That Belong on the Desktop (Updated)

**Native controls. Real performance. Deterministic testing. A project worth backing.**

There is a particular kind of desktop app that feels instantly right. Its buttons, menus, text fields, and dialogs behave exactly as the operating system intends. nrg makes this the default for Rust.

**One shared model, three native backends + Mock**

Write your UI against `nrg::Ui<B: Backend>`. The library maps it to:
- Win32 controls on Windows
- GTK4 on Linux
- Cocoa/AppKit on macOS (production with live evidence)
- Headless Mock for CI (full widget graph, events, dialogs, canvas, accessibility — no display required)

No webview. No custom drawing. No IPC tax. Just native behavior with a tiny footprint and blazing-fast tests.

**Why it matters in 2026**

Webview solutions carry heavy runtimes and lose native nuance. Pure Rust immediate-mode or retained toolkits require re-implementing decades of platform work. nrg gives you the best of both worlds: Rust ergonomics + authentic OS integration + Mock-first development.

**Get started today**
- Run the [Example Browser](docs/README.md#try-nrg-before-building-run-the-example-browser)
- Follow the [tutorial](docs/guides/tutorial.md)
- Explore the [Screenshot Gallery](docs/screenshot-gallery.md)
- Check production adopters in [ADOPTERS.md](../ADOPTERS.md)

**Commercial support**: [nrg Assurance](nrg-assurance.md) offers scoped engineering help, release guidance, and sponsored feature work while the core stays MIT forever.

**Support the project**: See [donations-and-sponsorship.md](donations-and-sponsorship.md) or sponsor via GitHub.

nrg is ready for your next desktop application. Join the growing list of adopters and help prove that Rust deserves first-class native desktop support.

*— Chris Liebert, October 2026*
