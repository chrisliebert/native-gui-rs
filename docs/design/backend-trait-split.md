# Design: splitting the `Backend` trait

Status: proposal, not implemented (from a dogfooding report; snapshot counts
below are from the authoring branch — on current `HEAD`, `Backend` has 160
methods, 1 associated type, and 1 `TextMeasure` supertrait method).
Scope: `native-gui-core::ui::Backend` and the six in-tree backends
(GTK, Win32, Cocoa, Mock, TUI, Web).

## Problem

`Backend` is one trait with 154 methods, one associated type and the
`TextMeasure` supertrait (see the inventory table on the trait). While
dogfooding we found three practical costs:

1. **Writing a backend is all-or-nothing.** About 37 methods have no
   default and must be written before a new lane compiles, and the other
   117 defaults are spread over seventeen unrelated subsystems. Nothing in
   the type system says which subset makes a usable backend.
2. **Capability discovery happens at runtime.** Unsupported features show
   up as `GuiError::UnsupportedCapability` the first time the app calls
   them. Examples are file dialogs, close guards, runtime combo-box items
   and window handles. An app can't express "needs a tray-capable backend"
   in a bound.
3. **Review and docs are hard to navigate.** rustdoc renders a single page
   of 150+ methods. Every new feature, including the three added on this
   branch, lengthens the same trait.

## Why this PR does not split it

Moving any existing method out of `Backend` breaks every out-of-tree
implementation, because their `impl Backend for X` blocks stop compiling.
It also breaks every generic caller that names the method through
`B: Backend`. The crate is 1.0, so a real split needs a 2.0 release or a
long deprecation window. There is also a lot of mechanical churn: about 150
methods times 6 backends. That kind of churn should not be mixed into a PR
whose other changes need careful review. The branch therefore adds new
functionality only as **defaulted** methods
(`show_file_dialog`, `set_combo_box_items`, `native_window_handle`). Those
are non-breaking, but they make the problem slightly bigger, which is
another reason to plan the split explicitly.

## Proposed target shape (2.0)

```rust
/// Required core: what every lane must provide to show a window of widgets.
pub trait Backend: TextMeasure {
    type NativeHandle;
    // lifecycle & hierarchy, text/value/selection properties, layout,
    // events & wake, backend_name, natural_size
    // ... (~45 methods)

    // Capability accessors; `None` = not supported on this lane.
    fn menus(&mut self) -> Option<&mut dyn MenuBackend> { None }
    fn dialogs(&mut self) -> Option<&mut dyn DialogBackend> { None }
    fn tray(&mut self) -> Option<&mut dyn TrayBackend> { None }
    fn clipboard(&mut self) -> Option<&mut dyn ClipboardBackend> { None }
    fn theming(&mut self) -> Option<&mut dyn ThemeBackend> { None }
    fn canvas(&mut self) -> Option<&mut dyn CanvasBackend> { None }
    fn collections(&mut self) -> Option<&mut dyn CollectionBackend> { None }
    fn handles(&self) -> Option<&dyn HandleBackend> { None }
    fn e2e(&mut self) -> Option<&mut dyn E2eBackend> { None }
}
```

The groups follow the seventeen-row inventory table on the trait, merged
into about nine capability traits. Each one is object-safe, so `Ui` can
use `dyn` without adding generic parameters. A lane opts in by returning
`Some(self)` and implementing that trait.

Why accessors instead of supertraits:

- Supertraits (`trait Backend: Menus + Dialogs + ...`) still force every
  lane to implement every group.
- Accessors keep `Ui<B: Backend>` the only bound users write. When an
  accessor returns `None`, `Ui` returns the same
  `GuiError::UnsupportedCapability` it returns today, so app behaviour
  stays the same.
- Apps that want a compile-time guarantee can write
  `B: Backend + DialogBackend`. This works because in-tree lanes also
  implement the capability traits directly.

## Migration plan

| Phase | Release | Change | Breaking? |
|---|---|---|---|
| 1 | 1.x | Add the capability traits and the defaulted accessors. `Ui` first tries the accessor, then falls back to the existing flat method. In-tree lanes implement the new traits by forwarding to their existing code. | No: only new defaulted items. |
| 2 | 1.x | Mark the flat methods `#[deprecated(note = "implement DialogBackend")]`, group by group, and update the backend-development guide and book chapter 17. | No, but it warns implementors (not app authors, who use `Ui`). |
| 3 | 2.0 | Remove the flat methods. `Backend` keeps the required core and the accessors. | Yes: only for backend implementors. |

App code that goes through `Ui` doesn't change in any phase.

## Verification for each phase

- Keep the trait inventory snippet on `Backend` (method count and table)
  accurate in every commit, as today.
- Add a contract test per capability. It should prove that the accessor
  path and the legacy path produce identical `WidgetSpec` mirrors on Mock,
  and identical `UnsupportedCapability` errors on a lane that returns
  `None`.
- Add `cargo check --target` for Win32 and Cocoa in each phase, and run the
  existing GTK/Win32/Cocoa CI cells.

## Open questions

- `NativeHandle` is an associated type, so any trait that mentions it can't
  be object-safe. Handle methods probably stay in the core trait, or return
  the non-generic `NativeWindowHandle` added on this branch.
- `e2e` adapters live in `native-gui-mock` behind a feature. The `E2eBackend`
  trait may need to stay feature-gated in core.
- Should the accessors take `&mut self` everywhere? Read-only capability
  queries currently take `&self`, so a few groups may need both forms.
