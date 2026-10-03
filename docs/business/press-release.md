# Press Release: nrg Brings Native Desktop Interfaces to Rust

**For publication: October 3, 2026**

The nrg open-source project gives Rust developers a shared API for building
desktop interfaces with native platform controls. Its backends target Win32 on
Windows, GTK4 on Linux, and Cocoa on macOS. A headless Mock backend supports
deterministic application-flow tests without a display server.

## One shared model, native desktop behavior

Application code describes widgets, properties, and events through a shared Rust
API. Each native backend delegates control rendering and interaction to its
platform. The Mock backend lets teams test layouts, state changes, and workflows
in ordinary CI without launching a window.

The project is MIT-licensed. The canonical package name is `nrg`, formerly
published as `native-gui-rs`. The current source is available from GitHub; it is
not yet published on crates.io:

```bash
cargo add nrg --git https://github.com/chrisliebert/native-gui-rs --no-default-features
```

macOS Cocoa has live Apple Silicon runtime evidence and a shipped core. The
current gallery contains 56 of 61 screenshot examples: two Vulkan examples are
unsupported on Cocoa and three newer captures remain pending. Cocoa
`VulkanCanvas` currently returns `UnsupportedWidget`; the proposed CAP-026
degradation APIs are not implemented. The [testing matrix](../quality/testing-matrix.md)
records current platform evidence and capability boundaries.

## Services and project support

[nrg Assurance](nrg-assurance.md) describes a proposed, scope-based engineering
service alongside the MIT core. Availability, coverage, and response commitments
require a written agreement; this announcement does not imply an active support
SLA.

Voluntary contributions support general project maintenance and do not purchase
license rights or service commitments. See the [donation and sponsorship
guide](donations-and-sponsorship.md) for current setup status; public checkout
has not yet been verified or activated.

## Read more

Visit the [nrg README](../../README.md) for installation, examples, the
[screenshot gallery](../screenshot-gallery.md), and current project status.
For project inquiries, contact [Chris Liebert](mailto:nrglife825@gmail.com).