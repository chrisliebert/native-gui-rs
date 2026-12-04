# Embedding native-gui: Lean Integration and Footprint Guide

`native-gui` is designed to be embedded directly into Rust applications, utilities, and
daemons that need native graphical user interfaces without the overhead of an
embedded webview (Electron/Tauri) or a software canvas engine. Because `native-gui`
delegates control rendering directly to the host operating system (`user32.dll` on
Windows, GTK4 on Linux, AppKit on macOS) via in-process FFI, an application binary
carries only the Rust glue code and layout engine—not a browser runtime or font
rasterizer.

This guide details how to configure downstream Cargo manifests, optimize compiler
release profiles, leverage the headless `MockBackend` for testing, and maintain
predictable binary size budgets.

---

## 1. Minimal `Cargo.toml` Configuration per Operating System

By default, `native-gui` enables `default = ["full"]`, which compiles the full shared widget catalog, convenience modules (`routes`, `bindings`, `i18n`, `window-state`, `async`, `displays`, `declarative`), and the headless `MockBackend` with no OS window dependencies. To build a minimal release application with explicit dependencies, specify `default-features = false` and enable the matching backend feature (plus `"full"` or only the `widgets-*` families your application uses).

### Target-Specific Dependencies

Configure your application's `Cargo.toml` using Cargo target-specific tables:

```toml
[package]
name = "my_desktop_app"
version = "0.1.0"
edition = "2021"

[dependencies]
# Headless core without native dependencies:
native-gui = { version = "1.0", default-features = false }

# Linux: real GTK4 controls via gtk4-rs
[target.'cfg(target_os = "linux")'.dependencies]
native-gui = { version = "1.0", default-features = false, features = ["gtk-backend"] }

# Windows: real Win32 controls via windows-rs
[target.'cfg(target_os = "windows")'.dependencies]
native-gui = { version = "1.0", default-features = false, features = ["windows-backend"] }

# macOS: native Cocoa controls via objc2 / AppKit
[target.'cfg(target_os = "macos")'.dependencies]
native-gui = { version = "1.0", default-features = false, features = ["cocoa-backend"] }
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, replace `version = "1.0"` with `git = "https://github.com/chrisliebert/native-gui-rs"`, or run `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

### Local Checkout or Monorepo Embedding

If embedding `native-gui` as a submodule, sibling workspace member, or local path
dependency (point `path` at the `crates/native-gui` facade crate inside the
checkout — the repository root is a virtual workspace and cannot be a dependency):

```toml
[target.'cfg(target_os = "linux")'.dependencies]
native-gui = { path = "../native-gui-rs/crates/native-gui", default-features = false, features = ["gtk-backend"] }

[target.'cfg(target_os = "windows")'.dependencies]
native-gui = { path = "../native-gui-rs/crates/native-gui", default-features = false, features = ["windows-backend"] }

[target.'cfg(target_os = "macos")'.dependencies]
native-gui = { path = "../native-gui-rs/crates/native-gui", default-features = false, features = ["cocoa-backend"] }
```

---

## 2. Headless Testing with `MockBackend` in `[dev-dependencies]`

One of `native-gui`'s primary architectural strengths is the deterministic `MockBackend`.
It lives in the `native-gui-mock` crate (re-exported by `native-gui` under the `mock` feature) and requires zero display server, virtual framebuffer (`Xvfb`), or GPU drivers.

In downstream applications, you can run complete UI workflow and widget tests
headlessly in standard `cargo test` runs executing in milliseconds.

### Dev-Dependency Declaration

Add `native-gui` with `default-features = false, features = ["mock"]` to your `[dev-dependencies]`:

```toml
[dev-dependencies]
native-gui = { version = "1.0", default-features = false, features = ["mock"] }
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, replace `version = "1.0"` with `git = "https://github.com/chrisliebert/native-gui-rs"`, or run `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

### Writing Headless UI Tests

In your downstream integration tests (e.g., `tests/ui_flow_test.rs`):

```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{ContainerDirection, GuiResult, Ui, WidgetKind};

#[test]
fn test_app_widget_hierarchy_and_visibility() -> GuiResult<()> {
    // 1. Initialize Ui with headless MockBackend
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // 2. Construct widget graph
    let window = ui.create(WidgetKind::Window, Some("Settings"))?;
    let container = ui.create(WidgetKind::Container, None)?;
    let label = ui.create(WidgetKind::Label, Some("Server URL:"))?;
    let text_input = ui.create(WidgetKind::TextInput, Some("https://example.com"))?;
    let save_btn = ui.create(WidgetKind::Button, Some("Save"))?;

    ui.set_container_direction(container, ContainerDirection::Vertical)?;
    ui.attach(window, container)?;
    ui.attach(container, label)?;
    ui.attach(container, text_input)?;
    ui.attach(container, save_btn)?;

    // 3. Trigger visibility
    ui.show(window)?;

    // 4. Assert widget tree state synchronously
    assert_eq!(ui.widget_count(), 5);
    assert_eq!(
        ui.widget(label).expect("label spec").parent,
        Some(container)
    );
    assert_eq!(
        ui.widget(save_btn).expect("button spec").text.as_deref(),
        Some("Save")
    );

    // 5. Inspect backend record
    assert_eq!(ui.backend().shown, vec![window]);

    Ok(())
}
```

These tests run in standard CI environments without GUI fixtures, preventing flaky
tests and eliminating the need for complex browser harnesses.

---

## 3. Compiler Release Profile Optimizations

Binary size in Rust is governed by dead-code elimination, inlining, and symbol
generation. Downstream applications control these settings in their root `Cargo.toml`.

### Recommended Shipping Profiles

Add the following profiles to your application's root `Cargo.toml`:

```toml
# Recommended shipping profile: optimized for compact binary size
[profile.release-small]
inherits = "release"
opt-level = "z"         # Aggressively optimizes for binary size ("s" is ~5% larger but slightly faster)
lto = "fat"             # Cross-crate Link-Time Optimization removes unused library code
codegen-units = 1       # Single code-generation unit maximizes inlining and dead-code stripping
panic = "abort"         # Strips stack unwinding landing pads and .eh_frame tables
strip = true            # Strips symbols and debuginfo from the binary

# Performance-focused shipping profile: maximum runtime speed with stripping
[profile.release-fast]
inherits = "release"
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

### Rationale for Profile Flags

- **`opt-level = "z"`**: Tells LLVM to prioritize binary size above instruction throughput. On typical `native-gui` applications, `opt-level = "z"` saves ~5% binary size over `opt-level = "s"`.
- **`lto = "fat"`**: Link-Time Optimization allows the compiler to inspect the entire dependency graph across crate boundaries. Unused widgets, signal handlers, and helper routines from `native-gui` and its dependencies are discarded.
- **`codegen-units = 1`**: When `codegen-units` is greater than 1, LLVM splits compilation across threads, preventing optimizations that span unit boundaries. Setting it to 1 enables maximum dead-code elimination.
- **`panic = "abort"`**: Native desktop callbacks (in Win32 window procedures, GTK signal trampolines, and AppKit delegates) must never unwind across FFI boundaries. Unwinding across FFI causes process aborts or undefined behavior. Setting `panic = "abort"` makes this invariant explicit while dropping unwinding tables.
- **`strip = true`**: Removes symbol tables and debuginfo from the final executable, significantly reducing file size on disk without affecting runtime performance.

### Optional Nightly "Ultra" Recipe

For size-critical deployments where sub-400 KB binaries are desired, downstream applications can compile with Rust Nightly and rebuild the standard library without panic formatting:

```bash
RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none -Zfmt-debug=none" \
cargo +nightly build --profile release-small -Z build-std=std,panic_abort --target <host-triple>
```

> [!NOTE]
> The ultra recipe disables panic formatting and string descriptions in `Debug` implementations, which can make diagnostics difficult. It is recommended strictly for space-constrained shipping targets.

---

## 4. Feature Cost and Binary Size Budget

### Binary Size Comparison Table

The following table reflects measured Linux x86-64 binary sizes for a probe application containing a `Window`, `Container`, and `Button` dynamically linking GTK4:

| Build Configuration | Profile Settings | Stripped Binary Size | vs. Baseline | Description |
|---|---|---|---|---|
| **Default Release** | `opt-level = 3`, LTO off, `codegen-units = 16` | **1.41 MB** (~1,440 KB) | Baseline | Default Cargo release profile with symbols stripped |
| **Release Small (`opt-level = "s"`)** | `opt-level = "s"`, fat LTO, `codegen-units = 1`, `panic = "abort"`, `strip = true` | **0.95 MB** (~970 KB) | −33% | Balanced size and execution speed |
| **Release Small (`opt-level = "z"`)** | `opt-level = "z"`, fat LTO, `codegen-units = 1`, `panic = "abort"`, `strip = true` | **0.90 MB** (~920 KB) | −36% | Minimum binary footprint on stable Rust |
| **Nightly Ultra** | `opt-level = "z"`, fat LTO, `panic=immediate-abort`, `-Zbuild-std` | **0.35 MB** (~360 KB) | −75% | Rebuilt minimal std without panic formatting |

### Code Size Distribution (`.text` section)

Because `native-gui` links host GUI frameworks (`libgtk-4.so`, `user32.dll`/`gdi32.dll`, `AppKit.framework`) dynamically and runs layout via its zero-dependency pure-Rust layout engine inside `crates/native-gui-core/src/layout`, a stripped `release-small` binary contains only:

| Component | Role |
|---|---|
| **Rust Standard Library (`std`)** | Core allocations, collections, I/O, formatting |
| **Owned Layout Engine (`native-gui-core/src/layout`) & `native-gui` Core / FFI** | Flexbox/grid layout solver, widget model, `Ui` management, and OS signal bridges |
| **Other / Runtime** | C runtime glue and entrypoints |

Exact section percentages vary by enabled backend, `widgets-*` feature slice, and optimization profile. See Lean Integration Release Plan for historical pre-cutover `cargo bloat` probes (taken before the legacy layout dependency was removed) and isolated module-slicing measurements.

### Why Native Controls are Smaller

Unlike frameworks that bundle their own rendering engines or web runtimes:

1. **System Libraries are Shared**: GTK4 (`libgtk-4.so`), Win32 (`user32.dll`, `gdi32.dll`), and macOS (`AppKit.framework`) reside in the host operating system. `native-gui` dynamically binds to them at runtime, consuming 0 bytes of static binary space for widget rendering.
2. **Zero IPC Infrastructure**: There is no JSON serialization layer or local HTTP/WebSocket server bridging processes.
3. **Deterministic Dead-Code Stripping**: The linker removes unused parts of the `native-gui` crate when fat LTO is enabled.

---

## 5. CI Size Verification and Guardrails

To prevent size regressions, `native-gui` tracks binary size in automated testing:

- **Example Binary Budget**: Enforced via `scripts/measure_binary_size.sh`. Verifies that single-window examples compile under `< 2.0 MB`.
- **Size Probe Guardrail**: Built with `--no-default-features` and the platform backend under the `release-small` profile. A size increase greater than 5% over the 0.90 MB baseline requires investigation.

To run the local size measurement script on your platform:

```bash
bash scripts/measure_binary_size.sh
```

---

## 6. Summary Checklist for Embedding

- [ ] Specify `default-features = false` on `native-gui` dependencies.
- [ ] Gate native backend features (`gtk-backend`, `windows-backend`, `cocoa-backend`) under target OS tables.
- [ ] Use `native-gui` with `default-features = false, features = ["mock"]` in `[dev-dependencies]` for fast headless `MockBackend` tests.
- [ ] Configure `[profile.release-small]` with `opt-level = "z"`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, and `strip = true`.
- [ ] Run `scripts/measure_binary_size.sh` in CI to ensure binaries remain within the < 2 MB budget.
