# Part III — The Backends

*Reader's note: this short page introduces the part.*

![The backend seam: one shared model dispatching to the native lanes and the Mock reference](../../docs/screenshots/blog/architecture-diagram.png)
*Figure P3.1: The backend seam — one shared model dispatching to the native lanes and the Mock reference (authored figure).*

Below the seam, the same contract has four very different implementations. Part III
is the contributor's half of the book, and it is the part that most distinguishes it
from typical framework documentation: it does not stop at "your code runs
everywhere"; it shows *how* each lane honors the contract, *where* each lane still
falls short, and *how the project proves the difference*.

- **Chapter 17 — The Backend Contract.** The trait, method group by method group,
  with the rules that keep it honest: guards, default implementations, and typed
  capability errors.
- **Chapter 18 — The Mock Backend.** The semantic reference: how a headless
  implementation of a GUI contract works, and why it is the project's most valuable
  test instrument.
- **Chapter 19 — Win32.** Control mapping, the `WM_COMMAND` bridging architecture,
  per-window properties, subclassing, painting, and accessibility on Windows.
- **Chapter 20 — GTK4.** GTK's object model, signal wiring, CSS-based styling, and
  the lifecycle differences that surprise Win32 developers.
- **Chapter 21 — Cocoa.** The macOS lane's status — in development — its architecture,
  and how the project plans and verifies the work (including verification from
  non-Mac hosts).
- **Chapter 22 — Parity and Capabilities.** How per-lane gaps are tracked, how
  capability queries and the tile matrix work, and how to read the evidence.
- **Chapter 23 — Porting a Widget End to End.** A complete walkthrough of the
  repository's `add-widget` workflow: design first, Mock first, native parity,
  examples, tests, documentation.

Read Part III if you contribute to a backend, debug platform-specific behavior, or
review cross-platform claims. Chapters 17 and 18 are required reading either way:
Mock is where every widget's semantics are defined, and the contract is where every
design argument ends.

**Chapters in this part:**

- [Chapter 17: The Backend Contract](ch-17-backend-contract.md)
- [Chapter 18: The Mock Backend](ch-18-mock-backend.md)
- [Chapter 19: Win32: Real Controls on Windows](ch-19-win32-backend.md)
- [Chapter 20: GTK4: Real Controls on Linux](ch-20-gtk-backend.md)
- [Chapter 21: Cocoa: The Road to macOS](ch-21-cocoa-backend.md)
- [Chapter 22: Parity, Capabilities, and the Platform Matrix](ch-22-parity-and-capabilities.md)
- [Chapter 23: Porting a Widget End to End](ch-23-porting-a-widget.md)
