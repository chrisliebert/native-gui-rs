# Chapter 26: Performance

You measure nrg apps with the built-in Criterion benches (`benches/event_dispatch.rs`) and platform-specific tools. Native controls give sub-millisecond event latency and low memory (≈16 MiB RSS for a complex form vs 150+ MiB for webview shells).

**Key metrics (updated):**
- Mock backend: < 2 ms for full UI update + render simulation on CI.
- Win32/GTK: native redraw only for changed regions.
- Cocoa: AppKit view updates are batched by the framework.

See `docs/benchmarks/comparison.md` and the new formal contracts in Appendix G for bounds on event delivery.

**Security and accessibility do not cost extra cycles** because they are provided by the OS controls.

**Gap:** Quantitative cross-platform regression suite is planned (B-907). Current numbers are from manual runs and CI.

**Sources:** `tools/size-probe/`, Criterion benches, `apps/nrg-examples/benches/`, claim ledger performance rows.

(Expanded with DX/Cocoa notes, formal tie-in, and PhD review recommendations for modeling.)