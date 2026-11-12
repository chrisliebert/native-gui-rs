# Part IV — Quality and Operations

*Reader's note: this short page introduces the part.*

Saying "it works on Windows, macOS, and Linux" is easy. Showing it is the hard
part. You need tests that run without a screen, screenshots you can compare,
timings you can repeat, and a list of the bugs that bite people most often. Part IV
is about that proof: how this project collects it, how it checks it, and how you
can copy the same habits into your own apps.

- **Chapter 24 — The Test Matrix.** Test levels `L0–L4`, the platform cells
  `MATRIX-001`…`MATRIX-007`, what each cell proves and what it cannot, and the exact
  commands to run the applicable subset on your host.
- **Chapter 25 — Screenshots and Visual QA.** Automated capture, the manifest, the
  verification script, and how visual regressions are caught and reviewed.
- **Chapter 26 — Performance and Benchmarks.** The Criterion suite, memory and
  binary-size measurement, the cross-framework comparison protocol, and the
  rules that keep numbers comparable.
- **Chapter 27 — Cross-Platform Pitfalls: A Field Guide.** The failure catalog:
  message bridging, focus races, IME echo, painting orders, path and locale
  differences — each with the symptom, the cause, and the fix pattern.
- **Chapter 28 — Advanced Controls: The Frontier.** The feature-gated programs —
  PropertyGrid, StyledText, WebView — the capability model that governs them, and
  what "supported" means there.
- **Chapter 38 — Debugging and Diagnostics.** Tracing layout passes, inspecting
  event queues, memory leak isolation, and logging bridges across platforms.
- **Chapter 40 — Security Considerations.** Trust boundaries, input validation,
  IPC injection, browser sandboxes in WebAssembly, and threat models.

**Chapters in this part:**

- [Chapter 24: The Test Matrix](ch-24-test-matrix.md)
- [Chapter 25: Screenshots and Visual QA](ch-25-screenshots-visual-qa.md)
- [Chapter 26: Performance and Benchmarks](ch-26-performance.md)
- [Chapter 27: Cross-Platform Pitfalls: A Field Guide](ch-27-pitfalls-field-guide.md)
- [Chapter 28: Advanced Controls: The Frontier](ch-28-advanced-controls.md)
- [Chapter 38: Debugging and Diagnostics](ch-38-debugging-and-diagnostics.md)
- [Chapter 40: Security Considerations](ch-40-security-considerations.md)
