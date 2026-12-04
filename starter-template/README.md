# Native GUI starter template

A minimal cross-platform application built with [native-gui](../README.md):
one `main`, no `#[cfg]`, and no backend types in application code. `app::run`
selects the compile-time backend and owns the event loop, and the counter
example wires its button through typed [`Routes`](../docs/guides/cookbook.md#route-events-to-typed-messages)
messages instead of matching raw events.

## Create a project

With [cargo-generate](https://github.com/cargo-generate/cargo-generate)
(which substitutes `{{project-name}}`):

```bash
cargo generate --path path/to/native-gui-rs/starter-template
```

Or manually: copy this directory, replace `{{project-name}}` with your
package name in `Cargo.toml` and `src/main.rs`. The template depends on
`native-gui` 1.0 from crates.io:

```toml
native-gui = { version = "1.0", default-features = false, features = ["mock", "routes"] }
```

> **Not on crates.io yet.** The 1.0 release has not been published. Until it is, replace `version = "1.0"` with `git = "https://github.com/chrisliebert/native-gui-rs"`, or run `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs`.

`Cargo.lock` records the resolved version. While developing against a local
checkout, point the dependency at the facade crate inside the workspace
(`crates/native-gui`, not the repository root, which is a virtual workspace):

```toml
native-gui = { path = "path/to/native-gui-rs/crates/native-gui", default-features = false, features = ["mock", "routes"] }
```

## Run it

```bash
cargo run                            # headless Mock backend (no display needed)
cargo run --features windows-backend # Win32 window
cargo run --features gtk-backend     # GTK4 window (Linux)
cargo run --features cocoa-backend   # AppKit window (macOS)
```

No backend is enabled by default, so `cargo build`, `cargo test`, and CI run
the same app against the headless Mock backend; one feature flag switches in
the native window without changing the app code.

## Next steps

- [Tutorial](../docs/guides/tutorial.md) — the guided build-up of this code.
- [Cookbook](../docs/guides/cookbook.md) — dialogs, persistence, background work,
  menus, theming, accessibility.
- [Widget reference](../docs/reference/widget-reference.md) — every widget, setter, and
  event.
- [Examples index](../docs/examples-index.md) — full applications (file
  manager, photo gallery, paint, WYSIWYG designer, …) and how to run them.
