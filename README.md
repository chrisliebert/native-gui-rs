# nrg

<img align="right" src="docs/screenshots/brand/mark.svg" width="96" alt="nrg mark">

[![CI](https://github.com/chrisliebert/nrg/actions/workflows/ci.yml/badge.svg)](https://github.com/chrisliebert/nrg/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![GitHub Sponsors](https://img.shields.io/badge/Sponsors-♥-brightgreen)](https://github.com/sponsors/chrisliebert)
[![Source: GitHub](https://img.shields.io/badge/source-GitHub-blue.svg)](https://github.com/chrisliebert/nrg)

**Write once. Ship native. Test anywhere.**

`nrg` is a cross-platform native GUI library for Rust. Write your UI once against a shared widget and event model; it compiles to genuine platform controls with zero webview and zero custom-drawn imitation.

- **Real native controls**: Win32 (Windows), GTK4 (Linux), Cocoa/AppKit (macOS — production-ready with live evidence).
- **Headless Mock backend**: 100% deterministic UI tests in CI with zero display server — test layouts, events, dialogs, and full app flows in milliseconds.
- **MIT licensed, no compromises**: Authentic OS behavior (accessibility, IME, menus, DPI, theming) with sub-millisecond responsiveness and tiny footprint.

### Why nrg over alternatives?

| Approach | Look & Feel | Memory | Testability | Native Behavior | License |
|----------|-------------|--------|-------------|-----------------|---------|
| **nrg** | Native (real controls) | ~16 MB | Full Mock E2E in CI | Full (IME, a11y, menus) | MIT |
| Tauri | Webview | 150+ MB | Limited (needs Xvfb/GPU) | Partial (web API) | MIT/Apache |
| iced/egui | Custom drawn | Low | Good but visual only | None (emulated) | MIT |
| Slint/Qt | Declarative/native | Medium | Varies | Good | GPL/Commercial options |

**See it in action**: [Screenshot Gallery](docs/screenshot-gallery.md) • [Example Browser](docs/README.md#try-nrg-before-building-run-the-example-browser) • [Tutorial](docs/guides/tutorial.md)

```bash
cargo add nrg --git https://github.com/chrisliebert/nrg --no-default-features
# Enable backend when ready: --features win32 (Windows), gtk (Linux), cocoa (macOS)
```

**Production apps?** Explore [nrg Assurance](docs/business/nrg-assurance.md) — scoped engineering, release guidance, and sponsored development by Chris Liebert. Contact: nrglife825@gmail.com.

**Adopters**: See [ADOPTERS.md](ADOPTERS.md). Your project could be next!

**Support the project**: [GitHub Sponsors](https://github.com/sponsors/chrisliebert) or see [donations-and-sponsorship.md](docs/business/donations-and-sponsorship.md).

For full docs, architecture, testing matrix, and claim ledger see [docs/README.md](docs/README.md).
