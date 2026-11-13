# Chapter 38 — Debugging and Diagnostics

![Chapter 38 Illustration](../media/ch38-1792464386502-488ad6e8.jpg)

> **The Inquest**  
> *Around an ancient council table in a vaulted stone chamber, three investigators conduct an intense inquest. A wounded officer with an eye patch points an accusatory finger at an empty chair, while a sorceress stamps official document #338. On the table, a bleeding mask, an overturned chalice spilling wine into a hangman's miniature noose, and a green candle declare: "No one leaves until the debt is named."*
>
> **The Engineering Reality**  
> An inquest asks one question: what really happened? Native GUI bugs need the same patience, because there is no browser console to open. This chapter gives you the tools: Mock to replay a bug with no window, Spy++, Accessibility Insights, and WinDbg on Windows, the GTK Inspector and GDB on Linux, LLDB and Instruments on macOS, and a short list of the three usual reasons a UI freezes.

Your app works on Windows. On Linux, one button does nothing when you click it. On a
web page you would right-click, choose Inspect, and look. A native app has no such
button, and sprinkling `println!` only goes so far once the operating system's event
loop is in charge.

So debugging here starts with one question: *is the bug in the shared code, or in
one platform?* If it happens on Mock too, it is in shared Rust code, and an ordinary
test will catch it. If it only happens on one platform, you need that platform's own
tools: an inspector that shows the real widget tree, a debugger, and logs of the
messages flowing through. This chapter gives you a recipe for each lane, plus a
short guide to frozen event loops (when the window stops responding because the UI
thread is stuck).

**In this chapter:**
- How to tell a bug in shared code from a bug in one platform's backend.
- How to replay a bug on Mock, with no window, and turn it into a test.
- Windows tools: Spy++ for window trees and messages, Accessibility Insights for
  control properties, and catching Win32 error codes.
- Linux tools: the GTK Inspector (`GTK_DEBUG=interactive`), GLib debug messages
  (`G_MESSAGES_DEBUG`), and GDB.
- macOS tools: LLDB, Instruments (Allocations, Time Profiler), and spotting a stuck
  AppKit run loop.
- The three usual reasons a UI freezes: a handler that triggers itself, slow disk or
  network work on the UI thread, and a full worker queue.

---

## 1. The Diagnostic Philosophy: Model vs. Substrate

When an application defect occurs in *Native GUI*, it falls into one of two distinct categories:

```mermaid
flowchart TD
    Bug[Observed Defect] --> TestModel{Reproduces on MockBackend?}
    TestModel -- Yes --> ModelBug[Shared Model Defect<br>State transition, event routing, widget tree mutation]
    TestModel -- No --> NativeBug[Platform Substrate Defect<br>Win32 message loop, GTK CSS/allocation, Cocoa runloop]

    ModelBug --> ActionModel[Write Headless Unit Test & Fix in Pure Rust]
    NativeBug --> ActionNative[Attach Native Platform Tools: Spy++, GTK Inspector, Instruments]
```
*Figure 38.1: Diagnostic triage: isolating application logic from platform message loops.*

1. **Shared model defects:** An event handler updates application state incorrectly, a widget ID is dropped, or a layout constraint produces an unexpected rectangle. Because the shared model is backend-agnostic, these bugs reproduce identically on `MockBackend`.
2. **Platform substrate defects:** A control fails to repaint due to a missing `WM_PAINT` or `InvalidateRect`, GTK reports a CSS constraint warning, or a subpixel rounding error clips an edit control on a 150% scaled display. These bugs are specific to an operating system's native window procedure.

Trying the bug on `MockBackend` first tells you which half of the problem you are in before you open a native debugger at all.

---

## 2. Using MockBackend as a Diagnostic Oracle

The `MockBackend` (detailed in Chapter 18) is not merely a test stub; it is a **diagnostic oracle**. Because it runs headlessly without opening an OS display connection, you can programmatically inject sequences of events, run event loops step-by-step, and inspect the exact sequence of backend calls:

<!-- sample: standalone crate=native-gui -->
```rust
use native_gui::backend::mock::MockBackend;
use native_gui::{Ui, UiEvent, WidgetKind};

// In your project this is a #[test] function; here it runs as a program.
fn main() -> native_gui::GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());

    // 1. Recreate the exact UI layout
    let window = ui.create(WidgetKind::Window, Some("Repro"))?;
    let list = ui.create(WidgetKind::ListView, None)?;
    ui.attach(window, list)?;
    ui.set_data_list_items(list, &["Item 1".into(), "Item 2".into(), "Item 3".into()])?;

    // 2. Synthesize the input event the user reported
    ui.backend_mut().push_event(UiEvent::SelectionChanged {
        widget_id: list,
        selected: Some("Item 3".to_string()),
        index: Some(2),
    });

    // 3. Step the event dispatcher
    let event = ui.wait_event()?;

    // 4. Assert what your handler would have seen
    assert!(matches!(
        event,
        UiEvent::SelectionChanged { index: Some(2), .. }
    ));
    assert!(ui.widget(list).is_some());
    Ok(())
}
```

If the bug reproduces in this test, you can set standard Rust breakpoints in `cargo test` and step through your business logic without dealing with asynchronous window message pumps.

---

## 3. Windows Diagnostics: Win32, Spy++, and UIA

When debugging on Windows (`--features windows-backend`), you interact directly with the Win32 API and Common Controls v6.

### 1. Visualizing Window Hierarchies with Spy++

Every widget in *Native GUI* on Windows is a real `HWND`. Tools such as Microsoft's **Spy++** (included with Visual Studio) let you inspect live window trees:

1. Launch your application: `cargo run --example gui_text_editor --features windows-backend`.
2. In Spy++, choose **Spy -> Find Window** and drag the crosshairs over your application.
3. Inspect the window class (`NATIVE_GUI_Window`, `BUTTON`, `EDIT`, `SysListView32`).
4. Select **Messages** to view live Win32 messages (`WM_COMMAND`, `WM_NOTIFY`, `WM_SIZE`, `WM_PAINT`) flowing into the window procedure in real time.

### 2. Inspecting Accessibility and Control Boundaries with Accessibility Insights

Microsoft's free **Accessibility Insights for Windows** is an essential diagnostic tool for verifying control bounding boxes and UI Automation properties:
- Live Inspect highlights the active control under the cursor.
- It displays the resolved UIA ControlType, Name, BoundingRectangle, and ClickablePoint.
- If an edit box or button has a bounding rectangle with zero width or height (a common symptom of layout calculation bugs), Accessibility Insights flags it immediately.

### 3. Trapping Native Error Codes

Win32 functions report failures via `GetLastError()`. In *Native GUI*, native failures are captured in `GuiError::Backend(String)`. When running under a debugger, set a breakpoint on Win32 errors in Visual Studio or WinDbg:

```cmd
# Running under WinDbg
windbg target\debug\examples\gui_text_editor.exe
```

In WinDbg, you can break on window creation failures by evaluating `eax`/`rax` after `CreateWindowExW`:

```text
bp user32!CreateWindowExW "gu; r rax; gc"
```

---

## 4. Linux Diagnostics: GTK4 Inspector and Environment Tracing

On Linux (`--features gtk-backend`), the GTK4 toolkit provides sophisticated built-in debugging surfaces that require no external binary downloads.

### 1. The GTK4 Interactive Inspector

GTK4 includes a full interactive DOM-style inspector. You can launch any *Native GUI* application with the inspector enabled by setting the `GTK_DEBUG` environment variable:

```bash
GTK_DEBUG=interactive cargo run --example gui_text_editor --features gtk-backend
```

The inspector window opens alongside your application, providing:
- **Object Tree:** Visualizing the hierarchy of `GtkWindow`, `GtkBox`, `GtkButton`, and custom layout nodes.
- **CSS Nodes:** Inspecting live CSS styling, margins, padding, and theme colors applied by Adwaita.
- **Allocation View:** Highlighting bounding rectangles and identifying which widget is demanding excessive space (the root cause of window expansion balloons, as described in backlog item B-574).

```mermaid
flowchart LR
    App[Running App Process] -->|GTK_DEBUG=interactive| Inspector[GTK Interactive Inspector]
    Inspector --> Tree[Widget & Box Hierarchy]
    Inspector --> CSS[Live CSS Rules & Themes]
    Inspector --> Alloc[Pixel Allocations & Min-Sizes]
```
*Figure 38.2: The GTK Interactive Inspector interface.*

### 2. Verbose Toolkit Logging

If GTK fails to initialize a display, crashes on Wayland, or prints warnings about unmapped signals, activate GLib and GTK diagnostic logging:

```bash
# Log all GLib and GTK messages
G_MESSAGES_DEBUG=all cargo run --example gui_text_editor --features gtk-backend

# Trace layout and constraint solving
GTK_DEBUG=layout,size-allocate cargo run --example gui_text_editor --features gtk-backend
```

### 3. Running Under GDB

To catch memory violations or inspect native backtraces:

```bash
gdb --args target/debug/examples/gui_text_editor
(gdb) run
(gdb) bt
```

---

## 5. macOS Diagnostics: Cocoa, LLDB, and Instruments

On macOS (`--features cocoa-backend`), AppKit applications execute within the Darwin runtime and Objective-C runtime bridge.

### 1. Debugging with LLDB

Launch your application under LLDB to trace AppKit exceptions and view stack frames:

```bash
lldb target/debug/examples/gui_text_editor
(lldb) breakpoint set --name -[NSApplication run]
(lldb) run
```

If an Objective-C exception occurs (e.g., unrecognized selector on an `NSView`), catch it before the process aborts:

```text
(lldb) breakpoint set -E objc
(lldb) c
```

### 2. Profiling with Apple Instruments

Use Xcode's **Instruments** suite for deep runtime analysis:
- **Time Profiler:** Identifies which Rust functions or AppKit layout routines consume CPU time during window resizing or data scrolling.
- **Allocations:** Verifies that Objective-C wrapper objects (`NSWindow`, `NSButton`) are freed when widgets are removed via `Ui::remove`, confirming zero memory leaks across the FFI seam.

---

## 6. When the Event Loop Hangs: The Anatomy of a UI Freeze

The single most common bug reported in GUI programming is the "hung window"—the application stops responding to clicks, the operating system marks it as *"Not Responding"*, and the window fails to repaint. In *Native GUI*, event loop hangs stem from three architectural antipatterns:

### Root Cause 1: Blocking I/O on the UI Thread

`Ui<B>` is strictly single-threaded and bound to the main thread's OS message pump (`!Send`, `!Sync`). If an event callback executes synchronous disk I/O, network requests, or long computations, the main thread cannot call `wait_event()` or process OS window messages:

```rust
// ANTIPATTERN: Blocking the UI thread
ui.run_until_closed(|event| {
    if let UiEvent::Clicked { widget_id } = event {
        if widget_id == fetch_button {
            // Nothing else on screen can update until this returns!
            let data = reqwest::blocking::get("https://api.example.com/data").unwrap();
            println!("Got data: {:?}", data);
        }
    }
})?;
```

**The Fix:** Offload long-running work to a background thread using `UiProxy` (as detailed in Chapter 15).

### Root Cause 2: Synchronous Message Re-Entrancy

In native toolkits, certain setter methods synchronously trigger native message handlers. For example, on Windows, calling `SetWindowTextW` may synchronously send `WM_COMMAND` to the window procedure before returning. If your callback attempts to recursively acquire a mutable reference to application state while handling that same event, a panic or deadlock occurs:

```text
Native Event (WM_LBUTTONUP)
  └─> WNDPROC -> push UiEvent
        └─> App Event Handler
              └─> ui.set_text(...)
                    └─> SetWindowTextW
                          └─> Synchronous WM_COMMAND
                                └─> App Event Handler (Deadlock / BorrowMutError!)
```

**The Fix:** *Native GUI* uses **deferred action queues**. Never execute synchronous domain mutations directly inside low-level platform signals; queue actions and process them on discrete drain cycles.

### Root Cause 3: Worker Channel Backpressure Deadlocks

When background threads communicate with the UI via `UiProxy`, they write to a bounded channel (`sync_channel(256)`). If the worker posts commands in a tight loop without yielding:

```rust
// Danger: Flooding the UI channel
loop {
    proxy.send(TaskCommand::Progress(counter)).unwrap(); // Blocks when buffer is full (256)!
}
```

If the UI thread is waiting for the worker to complete before draining its channel, both threads deadlock. Always design background workers to yield periodically and handle `TaskSendError::Full` gracefully.

---

## 7. Diagnostic Checklist

Before filing a bug or debugging deep native FFI code, run through this verification checklist:

| Check | Tool / Command | What It Proves |
|---|---|---|
| **Does it reproduce on Mock?** | `cargo test --test functional_flow` | Confirms bug is in shared Rust logic, not native OS |
| **Are layout sizes valid?** | Check for `NaN`, `<= 0.0`, or unbounded flex | Prevents layout constraint panics |
| **Is the event loop draining?** | `ui.run_until_closed()` or trace loop | Verifies `UiEvent`s are not being starved |
| **Are window IDs unique?** | Check `WidgetId` allocation | Prevents messages routing to stale or reused handles |
| **Is High-DPI scaling active?** | Inspect with Accessibility Insights | Verifies PerMonitorV2 manifest is loaded |

---

## Summary

- First ask where the bug lives. If it reproduces on `MockBackend`, it is a logic bug in shared Rust code. If it only shows up on one native backend, look at that platform's own message traffic.
- Mock replays the same events in the same order every time, so a bug that depends on event order can become an ordinary unit test.
- On Windows, Spy++ shows the messages each `HWND` receives, and Accessibility Insights shows each control's name, role, and on-screen rectangle.
- On Linux, run with `GTK_DEBUG=interactive` to open the GTK Inspector and look at CSS rules, sizes, and the widget tree while the app runs.
- A frozen UI almost always means the event loop is not getting a turn. Keep slow disk and network work off the UI thread, watch for handlers that trigger themselves, and keep an eye on how full the worker queue is.

---

## Try it

1. **Launch the GTK Interactive Inspector.** On Linux (or WSL with X11/Wayland), execute `GTK_DEBUG=interactive cargo run --example gui_text_editor --features gtk-backend`. Explore the Object tab and highlight the main text view to inspect its margin and padding nodes.
2. **Trace headless mock events.** In a unit test, create a `Ui<MockBackend>`, attach an event callback, simulate a series of button clicks using `backend().push_event(...)`, and assert that the callback receives each event in exact FIFO order.
3. **Inspect Win32 window properties.** On Windows, run `cargo run --example gui_widget_button --features windows-backend`. Open PowerShell and inspect the process using `Get-Process gui_widget_button | Select-Object MainWindowTitle, MainWindowHandle`.

---

*Sources:* `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`, `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`, `crates/native-gui-core/src/async_ui.rs`.

**Next:** [Chapter 40: Security Considerations](ch-40-security-considerations.md) →
