# Why We Built `native-gui-rs`: True Native UIs in Rust (Without the Webview)

If you're building a desktop app in Rust today, you usually have to make a tough choice:
1. Ship a massive embedded browser (webview) just to render some buttons.
2. Use a custom GPU renderer (like Iced or egui) that draws its own widgets, meaning your app looks "custom" (and often out of place) on every OS, missing native accessibility and system behaviors.
3. Write platform-specific code three times (Win32, GTK, Cocoa) and maintain three separate codebases.

We didn't like any of those options. That's why we built `native-gui-rs`.

## What is `native-gui-rs`?

`native-gui-rs` is a cross-platform Rust GUI library that lets you write your UI once, and compiles down to the *genuine* platform controls of the OS it runs on. 

- On **Windows**, it uses Win32 controls via `windows-rs`.
- On **Linux**, it uses GTK4 via `gtk4-rs`.
- On **macOS**, Cocoa support is actively in development.

Your widget graph, events, and layout stay exactly the same. Only the leaf controls are swapped under the hood. The result? An app that feels like it was written for the platform it's running on, with zero webview overhead.

## The Webview Tax

Electron and Tauri are incredible tools, but they come with an unavoidable tax: RAM usage, binary size, and startup time. By using real native controls, `native-gui-rs` drops memory usage to a fraction of a webview app. 

More importantly, it *feels* right. Your app gets native context menus, system-native text selection, real OS-level dialogs, and platform-specific accessibility integrations completely out of the box.

## Testing Desktop UIs is Finally Easy

One of the hardest parts of GUI development is CI/CD. How do you test a UI without a display server?

`native-gui-rs` ships with a first-class **Mock backend**. It’s a headless, zero-GUI backend that implements the exact same widget API as the native backends. 

```bash
# Runs deterministically on any CI runner. No Xvfb required.
cargo test --features mock-backend
```

You can instantiate a full widget graph, simulate clicks, assert text values, and run your entire event loop headless. 

## Embedding Vulkan (The Best of Both Worlds)

What if you need high-performance custom rendering for a specific part of your app, like a game viewport, a CAD canvas, or a data visualization?

We included the `VulkanCanvas` widget. It provides a native drawable host area for Vulkan rendering, seamlessly integrated into your native widget layout. You don't have to choose between "native OS controls" and "high-performance GPU rendering"—you can have both in the same window.

## Get Started in 30 Seconds

We've created a zero-configuration starter template so you can get a native app running immediately.

```bash
cargo generate --git https://github.com/chrisliebert/native-gui-rs-template
cd my-app
cargo run --features windows-backend # or gtk-backend
```

## Join the Project

`native-gui-rs` is fully open-source (MIT) and built in the open. If you want to help us finish the macOS backend, expand our widget library, or just build an awesome native app, check out the repository:

**[GitHub - chrisliebert/native-gui-rs](https://github.com/chrisliebert/native-gui-rs)**

