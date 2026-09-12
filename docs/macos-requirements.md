# macOS Backend Requirements

Canonical v1.0 requirements and user stories live in `prd.md` (`GH-005`); this document details the Cocoa backend specifically.

## Overview
The macOS backend will provide native desktop GUI rendering for `native-gui-rs` applications running on macOS. It uses the `cocoa` and `objc` crates to interface with AppKit. This AppKit backend is distinct from the future iOS UIKit backend: shared Rust widget semantics may transfer, but scene lifecycle, packaging, resource handles, and device adaptation are governed by the [mobile platform plan](mobile-platform-five-year-plan.md), not this document.

## Functional Requirements
1. **Window Management:** Create, show, and handle events for native macOS windows (`NSWindow`).
2. **Widget Parity:** Support all `WidgetKind` variants defined in the shared API (Labels, Buttons, TextInputs, etc.) using AppKit equivalents (`NSTextField`, `NSButton`, etc.).
3. **Event Loop:** Implement `UiEvent` polling and dispatching via the `NSApplication` run loop.
4. **Layout:** Translate shared container layouts (vertical/horizontal) into macOS coordinate layouts.
5. **Dialogs:** Implement `FileChooserDialog` using `NSOpenPanel` and `AlertDialog` using `NSAlert`.
6. **Clipboard:** Implement clipboard operations using `NSPasteboard`.

## Non-Functional Requirements
1. **Performance:** UI rendering and event handling must not block the main thread unnecessarily.
2. **Safety:** Encapsulate unsafe Objective-C message passing within safe Rust abstractions.
3. **Portability:** Building with `cargo build` on a macOS target should seamlessly link AppKit without extra user configuration.

## Scope
Initial implementation will focus on Tier 1 and Tier 2 widgets, with Tier 3 (complex data grids) stubbed or partially implemented using simple table views.

The 10-example acceptance threshold (`GH-005`) derives from coverage: each native example exercises one or more widget kinds, and 10 examples are the minimum to exercise every Tier 1 and Tier 2 kind while keeping examples focused and maintainable.

