# Appendix I — Quick-Reference Cheat Sheet

Printable one–two pager. Full tables: [Appendix A](ap-a-widget-quick-reference.md) (widgets),
[Appendix B](ap-b-event-catalog.md) (events). Glossary: [Appendix D](ap-d-glossary.md).

> **Chris:** skim before sale packaging — this is the detachable insert.

## Bootstrap (Chapter 3, 7)

```rust
fn main() -> native_gui::Result<()> {
    native_gui::app::run(MyApp)
}
```

- Prefer `app::run` / `App` / `Routes` for new code.
- Lower-level loop: `Ui::run_until_closed` (teaching / custom pumps).

## State & sync (Chapter 8)

| Rule | API |
|---|---|
| UI thread owns widgets | `Ui<B>` is not `Send` |
| Cross-thread values | `UiProxy` command queue (Ch. 15) |
| Change-gated model | `Signal<T>` |
| Skip redundant writes | `Bindings` (`writes()` / `skipped()`) |
| Auto-reflow on resize | `Ui::set_layout_root` + `compute_layout` |
| Idle must be quiet | zero-write idle invariant |

## Theme & art (Chapter 12)

- `Theme::light()` / `Theme::dark()`; `set_theme` / `set_theme_mode`
- Follow system only if `ThemeCapabilities` + `ThemeChanged` say so
- Stock icons: `IconRole` + ArtProvider (portable / native tiers)
- Unsupported theme → `UnsupportedCapability` (structure must still work)

## Backend contract (Chapter 17)

Default-body flavors: **delegate/no-op**, **capability query**, **refusing setter**.  
Every concrete method: kind guards, typed errors, release resources, no second source of truth.

## Events (Appendix B — frequent)

| Event | Typical producers |
|---|---|
| `Clicked` / `Activated` | Button, Image, list rows |
| `Toggled` | Checkbox, RadioButton |
| `TextChanged` / `TextSubmitted` | TextInput, TextArea, RichText |
| `SelectionChanged` / `MultiSelectionChanged` | Tabs, lists, ComboBox |
| `ValueChanged` | Slider, SpinBox |
| `WindowClosed` / `CloseRequested` | Window (+ close guard) |
| `DialogResponse` | Confirm / file / color / font dialogs |
| `Task` / proxy commands | Background workers (Ch. 15) |

## Widget vocabulary (Appendix A — core)

Window, Container, SplitPane, Label, Button, Checkbox, RadioButton, Slider, SpinBox,
ProgressBar, Separator, GroupBox, Tabs, TextInput, TextArea, RichText, ComboBox,
DataList, ListView, TreeView, DataGrid, Canvas, Toolbar, dialogs (Alert, FileChooser,
Color, Font), GPU canvases (`VulkanCanvas` / `MetalCanvas` — capability-gated).

## Evidence ladder (Chapter 24)

| Level | Proves |
|---|---|
| L0 | Compiles with platform features |
| L1 | Mock unit semantics |
| L2 | Functional Mock flows |
| L3 | Native smoke (real controls) |
| L4 | Visual / screenshot evidence |

Cells: `MATRIX-001`…`MATRIX-007` in `docs/quality/testing-matrix.md`.

## Workstation gates

```bash
cargo test
cargo check --examples
python scripts/check_example_coverage.py
python scripts/check_book.py
```

*Sources:* Appendices A–D, Chapters 3, 7–8, 12, 15, 17, 24; `book/meta/STYLE.md`.
