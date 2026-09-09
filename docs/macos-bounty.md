# The macOS (Cocoa) Backend Bounty

`native-gui-rs` currently provides rock-solid native implementations for **Windows (Win32)**, **Linux (GTK4)**, and headless **CI (Mock)**.

The final piece of the cross-platform puzzle is **macOS (Cocoa)**.

Rather than building a subpar, rushed macOS backend, we are launching a community bounty to fund the proper implementation of the Cocoa backend using `objc` and `cocoa` crates.

## The Goal
To achieve 100% feature parity with the Win32 and GTK4 backends on macOS, including:
- Native application menus and shortcuts
- All 25+ shared widgets (Buttons, DataGrids, FileChooserDialogs)
- Vulkan/Metal canvas embedding
- Accessibility (VoiceOver) support

## How to Sponsor

We are pooling funds to sponsor a dedicated Rust/macOS systems engineer to complete this milestone. If you or your company wants to see `native-gui-rs` run natively on Apple Silicon without webviews, please consider sponsoring:

1. **GitHub Sponsors:** [Sponsor the project here](#) *(link your GitHub Sponsors profile)*
2. **Open Collective:** [Contribute to the macOS Milestone](#) *(link your Open Collective)*

**Corporate Sponsors ($500+):**
If your company sponsors the macOS backend, your logo will be permanently placed in the `README.md` as a "Platform Founding Sponsor", and you will receive priority issue triage for all your internal desktop tooling needs.

## Calling All Cocoa/Rust Engineers
If you have experience bridging Rust with Objective-C/Cocoa and want to claim this bounty (or contribute purely for the love of open source), please reach out on our [Discord](#) or comment on the main [macOS Tracking Issue](#). 

Our `Mock` backend and unified API design make adding a new backend surprisingly straightforward—you just need to map the `WidgetSpec` commands to the corresponding `NSView`/`NSWindow` APIs.

Read the [macOS Detailed Design](macos-detailed-design.md) to see where we left off.
