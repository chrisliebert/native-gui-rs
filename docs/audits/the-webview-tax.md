# The Webview Tax: Why We Built Native GUI

When building desktop applications in Rust, the ecosystem pushes you toward two extremes:
1. **The Webview Wrapper (Tauri / Electron):** You write HTML/CSS/JS, and ship an embedded browser to render it.
2. **The Custom Renderer (Egui / Iced):** You write Rust, and a custom GPU backend draws its own pixels to the screen.

Both approaches are incredible feats of engineering. Both approaches also require massive compromises.

We built `native-gui` because we were tired of paying the "Webview Tax" and falling into the "Uncanny Valley" of custom rendering.

## What is the Webview Tax?

When you use Tauri or Electron, you aren't just shipping your app's logic. You are shipping a fully functional web browser engine.

### The Footprint Problem
Let's look at the memory profile of a simple "Hello World" application:

| Framework | RAM in use, 3 s after the window shows | Executable |
| :--- | :--- | :--- |
| Electron 44 | 292.77 MiB (main process + 3 Chromium children) | 216.08 MiB launcher, 366.16 MiB unpacked runtime |
| Tauri 2 (WebView2) | 341.88 MiB (main process + 6 WebView2 processes) | 6.66 MiB |
| **Native GUI (Win32)** | **16.16 MiB (2.36 MiB private)** | **1.03 MiB** |

*All three rows are measured in the same run of `scripts/benchmarks/run_comparison.ps1`
on Windows 11 ARM64 (2026-11-30, [comparison-arm64.md](../benchmarks/comparison-arm64.md)).
Working set is used for every row, summed over each app's process tree. Tauri's
main process alone is 27.55 MiB; the rest is the WebView2 browser processes that draw its page.*

<sub>Measured on: Snapdragon X Elite X1E78100 (12 cores / 12 threads) · 32 GB LPDDR5-8448 · Qualcomm Adreno X1-85 GPU · OS drive Micron MTFDKCD1T0TGE-1BK1AABLA (NVMe, 1,024 GB) · Windows 11 Home ARM64 26H2, build 26300.9974 · Balanced power plan, Best performance mode, on AC power · 2944×1840 at 100% scale · Rust 1.97.1 · built from commit f90391d4 · run 2026-11-30.</sub>

Even with Tauri's massive improvements over Electron (by using the system's Edge/WebKit renderer), the operating system still has to spin up a heavily sandboxed browser engine process, allocate V8 memory, and bridge IPC calls back to your Rust backend.

### The IPC Bottleneck
In a webview architecture, your UI and your backend live in different worlds. Passing a massive data grid or high-frequency updates (like live CPU metrics) requires serializing data (often to JSON), sending it over an IPC bridge, and deserializing it in JavaScript.

With `native-gui`, your UI *is* your backend. When you call `ui.set_text()`, it makes a direct FFI call to the Win32, GTK4, or Cocoa C/ObjC API in microseconds. No JSON, no IPC bridges, no V8 garbage collection spikes.

## The Uncanny Valley of Custom Renderers

If you want pure Rust performance, you might reach for `egui` or `iced`. These bypass the webview entirely by using OpenGL, Vulkan, or WebGPU to draw their own pixels.

This solves the performance tax, but introduces the **Uncanny Valley**.

When a custom renderer draws a button, it *looks* like a button, but it doesn't behave exactly like the host OS.
- The drop shadows are slightly wrong.
- Text selection doesn't use the system's exact highlighting color.
- Context menus don't have the OS-native glass blur.
- Screen readers (VoiceOver, Narrator) cannot natively hook into the accessibility tree without massive manual shims.

### True Native Fidelity
`native-gui` doesn't draw its own pixels. It tells the operating system what to draw.

When you create a `Button` in `native-gui`, you get a `HWND` on Windows (using `windows-rs`), a `GtkButton` on Linux (using `gtk4-rs`), or an `NSButton` on macOS.

This means:
1. Your app perfectly matches the user's OS theme.
2. Accessibility tooling works out of the box with zero extra configuration.
3. Native features like File Dialogs, Color Pickers, and OS-level keyboard shortcuts are first-class citizens.

## The Best of Both Worlds

We built `native-gui` because we believe you shouldn't have to choose between "fast and lightweight" and "looks like a real desktop app".

If you want to stop paying the webview tax and start shipping real OS-native applications in pure Rust, give it a try:

```bash
cargo add native-gui
```
