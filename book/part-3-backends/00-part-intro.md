# Part III — The Backends

*Reader's note: this short page introduces the part.*

Below the seam, the same contract has five implementations — Mock, Win32, GTK4,
Cocoa, and WebAssembly — and a terminal lane in development. Part III is the
contributor's half of the book, and it is the part that most distinguishes it from
typical framework documentation: it does not stop at "your code runs everywhere"; it shows *how* each
lane honors the contract, *where* each lane still falls short, and *how the project
proves the difference*.

- **Chapter 17 — The Backend Contract.** The trait, method group by method group,
  with the rules that keep it consistent: guards, default implementations, and typed
  capability errors.
- **Chapter 18 — The Mock Backend.** The semantic reference: how a headless
  implementation of a GUI contract works, and why it is the project's most valuable
  test instrument.
- **Chapter 19 — Win32.** Control mapping, the `WM_COMMAND` bridging architecture,
  per-window properties, subclassing, painting, and accessibility on Windows.
- **Chapter 20 — GTK4.** GTK's object model, signal wiring, CSS-based styling, and
  the lifecycle differences that surprise Win32 developers.
- **Chapter 21 — Cocoa.** The macOS lane's architecture, AppKit control mapping, and
  how the project verifies the work across native and cross-host environments.
- **Chapter 22 — Parity and Capabilities.** How per-lane gaps are tracked, how
  capability queries and the tile matrix work, and how to read the evidence.
- **Chapter 23 — Porting a Widget End to End.** A complete walkthrough of the
  repository's `add-widget` workflow: design first, Mock first, native parity,
  examples, tests, documentation.
- **Chapter 39 — Error Handling and the GuiError Taxonomy.** The taxonomy of failure:
  unsupported widgets, missing capabilities, backend errors, and the typed refusal
  guarantees that keep errors non-fatal and inspection deterministic.
- **Chapter 41 — Beyond the Desktop: WebAssembly and the Terminal.** The browser
  substrate: semantic HTML5 controls, the cooperative `run_web` loop, and the 33
  widget kinds it maps (with 74/74 screenshot captures). Then the terminal lane —
  a cell-grid backend (`crates/native-gui-tui`) with 74/74 committed screenshot
  captures — and the evidence each lane must produce before the book calls it done.

Read Part III if you contribute to a backend, debug platform-specific behavior, or
review cross-platform claims. Chapters 17 and 18 are required reading either way:
Mock is where every widget's semantics are defined, and the contract is where every
design argument ends.

**Chapters in this part:**

- [Chapter 17: The Backend Contract](ch-17-backend-contract.md)
- [Chapter 18: The Mock Backend](ch-18-mock-backend.md)
- [Chapter 19: Win32: Real Controls on Windows](ch-19-win32-backend.md)
- [Chapter 20: GTK4: Real Controls on Linux](ch-20-gtk-backend.md)
- [Chapter 21: Cocoa: Real Controls on macOS](ch-21-cocoa-backend.md)
- [Chapter 22: Parity, Capabilities, and the Platform Matrix](ch-22-parity-and-capabilities.md)
- [Chapter 23: Porting a Widget End to End](ch-23-porting-a-widget.md)
- [Chapter 39: Error Handling and the GuiError Taxonomy](ch-39-error-handling.md)
- [Chapter 41: Beyond the Desktop: WebAssembly and the Terminal](ch-41-wasm-and-tui.md)
