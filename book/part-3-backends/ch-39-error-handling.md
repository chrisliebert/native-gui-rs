# Chapter 39 — Error Handling and the GuiError Taxonomy

![Chapter 39 Illustration](../media/ch39-1792464395628-479ee707.jpg)

> **The Broken Seal**  
> *Deep within a vaulted stone crypt beneath a circular constellation rose window, a hooded seeker touches a cracked floor medallion pulsing with luminous violet energy. In the alcove shadows behind her, the dark silhouette of a magistrate in a powdered judicial wig watches with glowing eyes. On the stones lie an overturned chalice, an iron key, and scattered pages recording past judgments.*
>
> **The Engineering Reality**  
> When something goes wrong, Native GUI neither crashes your program (a Rust *panic*) nor pretends it worked. It hands you an error value you can inspect. This chapter walks through all nine `GuiError` variants, from `WidgetNotFound` to `ResourceExhausted`, sorts them into three groups by what you should do about them, and shows how platform failures, such as a Win32 call that runs out of handles, come back to you as an ordinary Rust `Result`.

A panic, Rust's emergency stop that ends the program, is how a button click loses
someone's unsaved work. A silent `Ok(())`
when Cocoa cannot honor a setter is how you lose *their trust*. This library's answer
is boring on purpose: `GuiResult<T>`, nine typed `GuiError` variants, and a hard rule
that capability gaps refuse out loud. The rest of this chapter is how you handle those
refusals without turning your UI into a nest of match arms — and when to stop trying.

<!-- ANECDOTE: Chris, add a real story about a silent no-op or panic that lost user data or trust -->

---

## 1. The Error Architecture: Predictability over Panics

You call `Ui` and `Backend` methods that return `GuiResult` instead of panicking on
ordinary mistakes. Internal contract violations may still assert — that is for us,
the library authors — but your invalid inputs and the OS's bad days come back as
values you can match:

```rust
// In crates/native-gui-core/src/error.rs
pub type GuiResult<T> = Result<T, GuiError>;
```

All widget creation, attachment, property updates, event dispatch, and layout operations flow through this type:

```rust
let btn = ui.create(WidgetKind::Button, Some("Click Me"))?;
ui.set_text(btn, "Click Me")?;
```

`GuiResult` makes failures visible at the call site. The `?` you already write is
the point: you decide whether to recover, degrade, or tell the user — before the OS
has a worse day on your behalf.

---

## 2. The Complete `GuiError` Taxonomy

The `GuiError` enum in `crates/native-gui-core/src/error.rs` has nine variants. Skim the table now and come back to it when one shows up in your logs:

| Variant | Payload | When Returned | Recommended Handling |
|---|---|---|---|
| **`WidgetNotFound`** | `u64` (the invalid `WidgetId`) | Calling any method on an ID not registered in `Ui`, or referencing a widget that was previously destroyed via `Ui::remove`. | **Developer Bug / Stale ID:** Ensure widget IDs are tracked accurately and cleared upon removal. |
| **`InvalidParentChild`** | `{ parent: u64, child: u64 }` | Attempting an invalid tree hierarchy (such as attaching a top-level `Window` as a child, or invalid parent kind check). Note that shared `Ui::attach` returns `GuiError::Backend` on cycle detection, while lane-specific hierarchy refusals surface via `InvalidParentChild` (e.g. GTK parent-kind check, TUI ancestor check). | **Structural Bug:** Verify widget layout composition logic. |
| **`UnsupportedWidget`** | `&'static str` (the operation or kind) | Invoking a property setter on a widget kind that fundamentally does not support it (e.g., calling `set_checked` on a `Label`). | **Type Guard Bug:** Respect `WidgetProperty::applicable_kinds()` before mutating widgets. |
| **`UnsupportedCapability`** | `String` (capability name) | The widget kind logically supports the feature, but the current backend has not implemented the platform bridge yet. | **Graceful Degradation:** Fall back to alternative styling or disable optional feature. Do not crash. |
| **`Backend`** | `String` (platform error message) | An underlying OS API call failed at runtime (e.g., Win32 `CreateWindowExW` returned NULL, X11 connection closed). | **Operational Failure:** Log error details and notify user via `AlertDialog` or status bar. |
| **`ResourceExhausted`** | `{ operation: &'static str, code: Option<u32> }` | The operating system refused an allocation due to system handle, window, or memory exhaustion. | **Emergency Recovery:** Close unneeded windows, trim cached assets, and prompt user to save work. |
| **`InvalidNumericInput`** | *(none)* | Non-finite numeric values (NaN or infinity) encountered during layout constraint evaluation. | **Input Validation Bug:** Sanitize numeric dimensions and style inputs before layout passes. |
| **`InvalidLayoutGeometry`** | *(none)* | Negative dimensions or illegal geometric bounds encountered during layout resolution. | **Geometry Bug:** Verify container min/max bounds and flex basis properties. |
| **`UnsupportedLayoutMode`** | `&'static str` (layout mode) | Requested layout algorithm or arrangement mode not supported by the engine. | **Configuration Bug:** Choose an available container layout direction or arrangement. |

---

## 3. The Three Categories of Failures

Three tiers matter when you decide what to do next:

```mermaid
flowchart TD
    Err[GuiError] --> Cat1[Category 1: Structural & Layout Invariant Errors]
    Err --> Cat2[Category 2: Typed Capability Refusals]
    Err --> Cat3[Category 3: Platform Failures]

    Cat1 --> V1["WidgetNotFound<br>InvalidParentChild<br>UnsupportedWidget<br>InvalidNumericInput<br>InvalidLayoutGeometry<br>UnsupportedLayoutMode"]
    Cat2 --> V2["UnsupportedCapability"]
    Cat3 --> V3["Backend<br>ResourceExhausted"]

    V1 --> A1[Fix Program Logic in Development]
    V2 --> A2[Degrade Gracefully at Runtime]
    V3 --> A3[Surface to User & Safeguard Data]
```
*Figure 39.1: The three categories of errors in Native GUI.*

### Category 1: Structural & Layout Invariant Errors (`WidgetNotFound`, `InvalidParentChild`, `UnsupportedWidget`, `InvalidNumericInput`, `InvalidLayoutGeometry`, `UnsupportedLayoutMode`)

These errors indicate programming defects in application setup. For instance, calling `ui.set_text(WidgetId(999), "Hello")` when widget 999 does not exist returns `GuiError::WidgetNotFound(999)`. Similarly, calling `ui.set_checked(label_id, true)` returns `GuiError::UnsupportedWidget("set_checked")` because labels are not checkable. Layout errors (`InvalidNumericInput`, `InvalidLayoutGeometry`, `UnsupportedLayoutMode`) catch malformed dimensions and unsupported modes during tree layout passes.

These errors should be caught during development and automated tests (such as headless tests on `MockBackend`). They rarely require complex runtime recovery because correct application logic prevents them entirely.

### Category 2: Typed Capability Refusals (`UnsupportedCapability`)

Here is the rule I will not bend: **unsupported work refuses by name rather than
failing silently**. Other toolkits often swallow a missing OS feature — your icon
setter returns success and draws nothing. If a *Native GUI* backend cannot honor a
capability, you get `GuiError::UnsupportedCapability(String)`:

```rust
// Attempting to set an icon on a platform where the native provider is unavailable
match ui.set_icon(btn, Some(IconRole::Save)) {
    Ok(()) => { /* Icon rendered */ },
    Err(GuiError::UnsupportedCapability(cap)) => {
        // Fall back to text label without crashing!
        println!("Platform lacks capability: {}, falling back to text", cap);
        ui.set_text(btn, "Save")?;
    },
    Err(e) => return Err(e),
}
```

That refusal is permission to degrade: keep a text-only toolbar when icons are
absent, instead of shipping a blank mystery button.

### Category 3: Platform Failures (`Backend`, `ResourceExhausted`)

Here the bug is not in your code. The operating system or toolkit underneath you
said no:
- The user's system is out of memory or GDI handles.
- A dynamic library failed to load.
- The X11 display server connection dropped.

These errors must be captured, logged, and surfaced to the user without corrupting application state.

One `Backend`-shaped error is a validation answer rather than a system
failure: the shared core rejects user-supplied strings containing an embedded
NUL byte with `GuiError::Backend` at widget creation, menu mutation,
`show_confirm_dialog`, tray tooltips, `set_tooltip`, `set_image_source`,
`set_tab_items`, `set_placeholder_text`, `set_text`, and the accessible-string
setters. Because the string setters restore the previous
`WidgetSpec` value on any backend failure (Chapter 17), the model never stores
a truncated string. Chapter 40 gives the input-validation guidance behind this
rule.
<!-- backlog: B-1159, B-1160 NUL rejection on string setters -->

---

## 4. Resource Exhaustion and Handle Limits

Windows desktop developers are familiar with the **GDI Handle Limit**. By default, Windows limits a single desktop process to 10,000 GDI handles (`HBITMAP`, `HBRUSH`, `HFONT`) and 10,000 `USER` handles (`HWND`, `HMENU`).

If an application continuously creates widgets or bitmaps without deleting old ones (for example, rebuilding an entire 500-item list on every keystroke rather than reusing widgets), the operating system's internal handle table fills up. When this happens, `CreateWindowExW` or `CreateSolidBrush` returns NULL, and `GetLastError()` returns `ERROR_NO_SYSTEM_RESOURCES` (error code 1450).

In *Native GUI*, this surfaces as `GuiError::ResourceExhausted`:

```rust
// Checking for resource pressure
if err.is_resource_exhaustion() {
    eprintln!("CRITICAL: System resources exhausted!");
    // Trigger emergency memory cleanup: drop caches, release image buffers
}
```

The `is_resource_exhaustion()` helper inspects both the typed `ResourceExhausted` variant and legacy `Backend` strings, ensuring reliable detection across backends.

---

## 5. Practical Handling Patterns

### Pattern 1: Fallback Chains for Optional Features

When using advanced features like stock icons or custom accessible descriptions, combine matching with fallback behavior:

```rust
fn configure_button(ui: &mut Ui<impl Backend>, id: WidgetId, label: &str, role: IconRole) -> GuiResult<()> {
    ui.set_text(id, label)?;
    
    // Attempt stock icon; ignore unsupported capability
    if let Err(GuiError::UnsupportedCapability(_)) = ui.set_icon(id, Some(role)) {
        // Icon unavailable on this backend; visible text label suffices
    }
    
    Ok(())
}
```

### Pattern 2: Guarding Stale IDs in Dynamic Lists

When removing and recreating dynamic UI elements (such as cards in a Kanban board or rows in a file manager), IDs may become invalid if background tasks finish after a card was removed:

```rust
// Background worker attempts to update a task card that might have been deleted
match ui.set_text(card_id, "Download complete") {
    Ok(()) => {},
    Err(GuiError::WidgetNotFound(_)) => {
        // The user closed the task card while the download was running.
        // Silently discard the update.
    },
    Err(e) => return Err(e),
}
```

### Pattern 3: Surfacing Errors to the User via Dialogs

When a critical operation fails (such as saving a file in a text editor), catch the error and display an alert dialog:

```rust
if let Err(e) = document.save_to(&path) {
    let alert = ui.create(WidgetKind::AlertDialog, Some("Notice"))?;
    ui.set_text(alert, &format!("Failed to save file: {e}"))?;
    ui.set_alert_level(alert, AlertLevel::Error)?;
    ui.show(alert)?;
}
```

---

## 6. Testing Error Paths with MockBackend

Because `MockBackend` implements the full `Backend` trait contract, you can test your error-handling logic without simulating platform failures:

<!-- sample: standalone crate=native-gui -->
```rust
#[test]
fn test_unsupported_widget_property_rejection() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    // Creating a label
    let label = ui.create(WidgetKind::Label, Some("Label")).unwrap();

    // Calling set_checked on a Label MUST return UnsupportedWidget
    let result = ui.set_checked(label, true);
    assert_eq!(result, Err(GuiError::UnsupportedWidget("set_checked")));
}

#[test]
fn test_widget_not_found_on_deleted_element() {
    let backend = MockBackend::default();
    let mut ui = Ui::new(backend);

    let btn = ui.create(WidgetKind::Button, Some("Button")).unwrap();
    ui.remove(btn).unwrap();

    // The widget no longer exists
    assert_eq!(ui.set_text(btn, "New Text"), Err(GuiError::WidgetNotFound(10)));
}
```

---

## Summary

What I would insist your app actually does:

- Treat `GuiResult` as the public contract. Do not unwrap "just this once" on a
  path that can lose the user's document.
- Sort failures by tier before you write recovery: structural bugs you fix in
  development; `UnsupportedCapability` you degrade around; `Backend` /
  `ResourceExhausted` you show the user and protect the file.
- Prefer a typed refusal over a pretty lie. Missing icons become text; missing
  bridges become disabled features — never empty success.
- Call `err.is_resource_exhaustion()` when the OS starts saying no, then shed
  caches and beg the user to save.
- Prove the sad paths on `MockBackend` in CI. If you only test the happy path,
  you have not tested error handling.

---

## Try it

1. **Verify `UnsupportedWidget` rejection.** In a test file, instantiate `MockBackend`, create a `WidgetKind::ProgressBar`, call `ui.set_checked(bar, true)`, and assert that the returned error is `Err(GuiError::UnsupportedWidget("set_checked"))`.
2. **Simulate `WidgetNotFound`.** Create a widget, delete it using `ui.remove(id)`, attempt to call `ui.set_text(id, "test")`, and confirm that `GuiError::WidgetNotFound` is returned.
3. **Inspect error formatting.** In a small test, format each variant using `format!("{err}")` and verify that the output strings provide clear diagnostic messages with relevant IDs and payloads.

---

*Sources:* `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`.

**Next:** [Chapter 41: Beyond the Desktop: WebAssembly and the Terminal](ch-41-wasm-and-tui.md) →
