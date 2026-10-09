# RFC: The Native Handle GAT (Generic Associated Type) Dilemma

## Problem Statement
`native-gui` uses a single `Backend` trait to abstract over Win32, GTK, and Cocoa. While this cleanly isolates the `WidgetSpec` logic, it aggressively erases the types of the underlying OS controls. 

When users attempt to integrate third-party rendering engines (like `wgpu`, `ash` for Vulkan, or `softbuffer`), they must pass the underlying OS window handle (e.g., `HWND`, `*mut GtkWidget`) to the renderer. Currently, this requires opaque casting or trait downcasting, deliberately breaking Rust's compile-time type safety.

## Academic Critique (Type Safety Leak)
In a rigorous systems architecture, FFI boundaries must remain type-safe. By erasing the handle type at the `Backend` trait boundary, `native-gui` forces users to rely on unsafe runtime assumptions. 

## Proposed Solution: `Backend::NativeHandle`

The `Backend` trait must be extended with an associated type that strictly defines the OS handle:

```rust
pub trait Backend {
    /// The statically typed OS window handle. 
    /// - Win32: `isize` (HWND)
    /// - GTK: `*mut gtk_sys::GtkWidget`
    /// - Mock: `()`
    type NativeHandle;

    /// Retrieves the strictly typed native handle for FFI boundaries.
    fn native_handle(&self, widget_id: WidgetId) -> GuiResult<Self::NativeHandle>;
}
```

### Consequences
1. **Zero-Cost Abstraction**: Retrieving the handle no longer requires `Any` downcasting.
2. **Compile-Time Safety**: A `wgpu` backend expecting a Win32 `HWND` will fail to compile if accidentally passed a GTK `GtkWidget`.
3. **Mock Transparency**: The `MockBackend` can define `type NativeHandle = ()`, mathematically proving that headless testing cannot accidentally perform FFI rendering operations.

## Implementation Steps
1. Add `type NativeHandle` to `Backend` in `crates/native-gui-core/src/ui.rs`.
2. Implement for `MockBackend`, `Win32Backend`, and `GtkBackend`.
3. Deprecate dynamic/untyped handle getters (like `vulkan_canvas_handle`).

