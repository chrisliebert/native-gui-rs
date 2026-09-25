# The Webview Tax: Why We Built native-gui-rs

When building desktop applications in Rust, the ecosystem pushes you toward two extremes:
1. **The Webview Wrapper (Tauri / Electron):** You write HTML/CSS/JS, and ship an embedded browser to render it.
2. **The Custom Renderer (Egui / Iced):** You write Rust, and a custom GPU backend draws its own pixels to the screen.

Both approaches are incredible feats of engineering. Both approaches also require massive compromises.

We built `native-gui-rs` because we were tired of paying the "Webview Tax" and falling into the "Uncanny Valley" of custom rendering.

## What is the Webview Tax?

When you use Tauri or Electron, you aren't just shipping your app's logic. You are shipping a fully functional web browser engine.

### The Footprint Problem
Let's look at the memory profile of a simple "Hello World" application:

| Framework | RAM Usage (Idle) | Binary/Bundle Size |
| :--- | :--- | :--- |
| Electron | ~150 MB | ~120 MB |
| Tauri (WebKit) | ~50 MB | ~10 MB |
| **native-gui-rs (Win32)** | **≈16 MB (≈2.5 MB private)** | **≈0.7 MB** |

*native-gui-rs figures are measured (2026-09-13, single-window release build on
Windows 11 ARM64: 16.31 MiB working set / 2.44 MiB private commit, 0.66 MiB
binary); see [benchmark-results.md](../benchmarks/benchmark-results.md). Electron/Tauri
figures are vendor estimates for comparable minimal apps, and the working-set
metric is used consistently across rows.*

Even with Tauri's massive improvements over Electron (by using the system's Edge/WebKit renderer), the operating system still has to spin up a heavily sandboxed browser engine process, allocate V8 memory, and bridge IPC calls back to your Rust backend.

### The IPC Bottleneck
In a webview architecture, your UI and your backend live in different worlds. Passing a massive data grid or high-frequency updates (like live CPU metrics) requires serializing data (often to JSON), sending it over an IPC bridge, and deserializing it in JavaScript.

With `native-gui-rs`, your UI *is* your backend. When you call `ui.set_text()`, it makes a direct FFI call to the Win32 or GTK4 C API in microseconds. No JSON, no IPC bridges, no V8 garbage collection spikes.

## The Uncanny Valley of Custom Renderers

If you want pure Rust performance, you might reach for `egui` or `iced`. These bypass the webview entirely by using OpenGL, Vulkan, or WebGPU to draw their own pixels.

This solves the performance tax, but introduces the **Uncanny Valley**.

When a custom renderer draws a button, it *looks* like a button, but it doesn't behave exactly like the host OS.
- The drop shadows are slightly wrong.
- Text selection doesn't use the system's exact highlighting color.
- Context menus don't have the OS-native glass blur.
- Screen readers (VoiceOver, Narrator) cannot natively hook into the accessibility tree without massive manual shims.

### True Native Fidelity
`native-gui-rs` doesn't draw its own pixels. It tells the operating system what to draw.

When you create a `Button` in `native-gui-rs`, you get a `HWND` on Windows (using `windows-rs`) or a `GtkButton` on Linux (using `gtk4-rs`).

This means:
1. Your app perfectly matches the user's OS theme.
2. Accessibility tooling works out of the box with zero extra configuration.
3. Native features like File Dialogs, Color Pickers, and OS-level keyboard shortcuts are first-class citizens.

## The Best of Both Worlds

We built `native-gui-rs` because we believe you shouldn't have to choose between "fast and lightweight" and "looks like a real desktop app".

If you want to stop paying the webview tax and start shipping real OS-native applications in pure Rust, give it a try:

```bash
cargo add native-gui-rs
```
