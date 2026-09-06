# macOS Backend Test Plan

## Overview
This test plan outlines the verification strategy for the `native-gui-rs` macOS backend, ensuring functional parity with the existing GTK and Win32 backends.

## 1. Unit Testing
- **Widget Spec Translation:** Verify that `WidgetSpec` properties (e.g., bounds, text, state) correctly translate to Objective-C method calls.
- **Coordinate Conversion:** Test the math used to flip top-left coordinates into macOS bottom-left coordinates.
- **Trait Implementation:** Ensure `MacosBackend` properly implements all methods of the `Backend` trait, returning `Error::Unsupported` for features not yet implemented rather than panicking.

## 2. Functional Testing (Manual / Semi-Automated)
- **App Launch:** Run `cargo run --example gui_multi_widget --features cocoa-backend` on a macOS machine and verify that all widgets render correctly.
- **Event Dispatching:** Ensure that clicks, text inputs, and window resize events trigger the appropriate `UiEvent`s.
- **Dialogs:** Trigger `FileChooserDialog` and `AlertDialog` and verify they present natively and return correct results.
- **Clipboard:** Verify copy/paste interoperability between the native macOS clipboard and the application's data grids.

## 3. Integration Testing
- Extend existing cross-platform integration tests to execute on the `macos-latest` GitHub Actions runner.
- Ensure `cargo test --features cocoa-backend` passes cleanly on macOS.

