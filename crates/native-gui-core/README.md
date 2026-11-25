# native-gui-core

Backend-agnostic core abstraction, typed [`WidgetKind`] / [`WidgetSpec`] state model, flex/grid layout engine, theme tokens, accessibility metadata, menus, toolbars, routes, and bindings for [Native GUI](https://github.com/chrisliebert/native-gui-rs).

Most application authors should depend on the top-level [`native-gui`](https://crates.io/crates/native-gui) facade crate. Depend on `native-gui-core` directly when implementing a custom `Backend` or sharing UI logic with zero OS dependencies.

## License

Licensed under the [MIT License](LICENSE).
