# `native-gui-rs`: Rust Desktop Apps That Belong on the Desktop

> **Historical draft (2026-09-17).** This article predates the `nrg` branding and
> current platform evidence. Its product-status and capability statements are not
> current. See the [current press release](press-release.md) and the [README](../../README.md).

> **Native controls. Rust ergonomics. A project worth backing.**

There is a particular kind of desktop app that feels instantly right.

Its menus behave like menus. Its text fields select text the way the operating system taught you to expect. Its dialogs, lists, keyboard shortcuts, resize behavior, and window chrome do not feel like a website wearing a desktop costume.

That feeling is what `native-gui-rs` is built around.

## One UI model, real controls underneath

`native-gui-rs` gives Rust applications one shared widget and event API while keeping the platform implementation native:

- **Windows** uses Win32 controls through `windows-rs`.
- **Linux** uses GTK4 through `gtk4-rs`.
- **macOS** has a Cocoa backend in active development.
- **Mock** provides the same shared surface without opening a window.

The application describes a widget graph. It creates windows, containers, buttons, text inputs, lists, data grids, dialogs, menus, canvases, and more. The backend owns the platform details. That boundary is the whole point: application code stays portable while the controls remain native.

The product is dedicated 100% to the desktop: Windows and Linux are the active native targets, macOS Cocoa is in development, and Mock makes the shared model testable without a display. Mobile targets (Android and iOS) are permanently excluded from the project so that all focus and engineering capacity remain committed to desktop workstation control perfection.

This is not a browser shell pretending to be a desktop application, and it is not a software renderer trying to imitate every operating system at once. It is a compact Rust abstraction over the controls the operating system already knows how to render and operate.

![A cropped native window screenshot framed with a native-controls message](../screenshots/blog/native-window.png)

*The project starts with the thing users actually see: a real desktop window, not a simulated one.*

![Architecture diagram showing one shared UI model flowing to GTK4, Win32, Mock, and Cocoa](../screenshots/blog/architecture-diagram.png)

*One model. Multiple destinations. A portability boundary contributors can understand and strengthen.*

## The surprisingly powerful part: the Mock backend

Desktop UI tests are often forced into an awkward choice. They either run with a display server and become slow and brittle, or they stop testing the UI and test only isolated helper functions.

The Mock backend gives `native-gui-rs` a better third option. The same `Ui` API can build a complete widget tree in memory, attach children, update properties, inject events, exercise clipboard and dialog flows, and run event dispatch without GTK, Win32, or a display.

```bash
cargo test
cargo run --example mock_file_manager
cargo run --example mock_wysiwyg_editor
```

That means a file manager can test navigation and copy/move behavior headlessly. A notepad can test its document lifecycle. A calculator can test expression evaluation. The WYSIWYG editor can test JSON round-trips, commands, history, Canvas scenes, and pointer events. Native smoke tests still matter, but they no longer have to carry the entire weight of correctness.

![A cropped DataGrid screenshot framed as a native task-table message](../screenshots/blog/data-grid.png)

*Data does not stop being important because the UI is native. Tables, selection, activation, and updates belong in the same testable model.*

## A library that grows with the application

The project is not stopping at buttons and labels. The shared API includes data lists, data grids, tree views, split panes, tabs, file choosers, alert dialogs, progress bars, text areas, clipboard operations, context menus, row drag-and-drop, and native application data directories.

There is also a retained `Canvas` for application-drawn scenes and an embedded `VulkanCanvas` for high-performance rendering. That makes it possible to combine a native settings panel, a real file browser, and a GPU-backed visualization in one coherent application instead of forcing the entire product into one rendering strategy.

## The screenshot tour

This is the part of the project that is easiest to feel. Here is a small tour through the controls already represented in the repository's visual gallery.

![A cropped split-pane and tabs collage with a native desktop composition message](../screenshots/blog/desktop-composition.png)

*Split panes and tabs for applications that have more than one useful surface.*

![A cropped collage of input and progress controls with a growing widget vocabulary message](../screenshots/blog/widget-vocabulary.png)

*Dialogs, inputs, progress, and hierarchy are not afterthoughts. They are the product.*

## The project uses itself

The strongest demo is the WYSIWYG designer because it is built on the library it exercises.

The editor has a grouped widget palette, a retained Canvas with a grid, click-to-place widget creation, hit-test selection, selection frames and handles, a widget tree, an inspector, undo/redo history, live preview, and versioned `.ngrs-design.json` documents. Its headless twin runs the same core scenarios through Mock.

That is a useful standard for a GUI library: the abstraction should be capable enough to build tools for its own future.

The editor and application surfaces are built from the same expanding vocabulary, visible in the gallery above.

## A small API with real leverage

A native UI still starts with ordinary Rust code:

```rust
use native_gui_rs::{Ui, WidgetKind};

let window = ui.create(WidgetKind::Window, Some("Tasks"))?;
let button = ui.create(WidgetKind::Button, Some("Add task"))?;
ui.attach(window, button)?;
ui.show(window)?;
```

The same application model can then be checked with Mock, compiled for GTK4, and compiled for Win32 on its native CI runner. Events flow through one `UiEvent` model. Layout roots, menus, dialogs, clipboard, context menus, and lifecycle operations remain part of the shared contract rather than leaking into every example.

The result is not a giant framework with a second programming language hidden inside it. It is a deliberately small bridge between Rust application logic and native desktop behavior.

## Why back this project?

Because the hard part of desktop software is not making one more button appear. The hard part is making the whole product coherent: native enough to feel right, portable enough to maintain, testable enough to trust, and open enough that the people who depend on it can see where it is going.

`native-gui-rs` is building that foundation in public. Every screenshot above represents more than a control: it represents shared API design, backend mapping, event semantics, examples, and tests moving together.

That is leverage. A contribution to the project does not fund a single cosmetic demo. It helps turn a reusable native foundation into a stronger platform for every application built on top of it.

## What support unlocks

Support goes toward concrete work on the public roadmap:

- **Backend parity:** keep GTK4 and Win32 behavior aligned, and move the Cocoa backend from development toward dependable coverage.
- **Release confidence:** keep Mock tests, native compile checks, headless smoke runs, and screenshot coverage working as the widget surface grows.
- **More complete desktop building blocks:** deepen data widgets, dialogs, drag-and-drop, clipboard behavior, accessibility-sensitive interactions, and layout behavior.
- **Tools that make the library easier to adopt:** improve the WYSIWYG designer, examples, tutorials, and starter workflows.
- **Long-range platform work:** fund the shared contracts, Canvas evidence, advanced controls, and mobile host prototypes that let multiple contributors work in parallel without weakening the desktop core.
- **Sponsored milestones:** let production teams fund the parity or platform work that matters most to their users while the improvements remain part of the open project.

For individuals, a recurring contribution keeps the work moving between releases. For teams, a larger sponsorship can buy down a real roadmap risk: a backend gap, a missing widget family, or the engineering time needed to make a feature production-ready.

**[Back the project through GitHub Sponsors](https://github.com/sponsors/chrisliebert)** or **[start a roadmap conversation on GitHub](https://github.com/chrisliebert/native-gui-rs)**.

The ask is simple: if native Rust desktop software matters to you, help make it durable. Fund the boring infrastructure, the difficult parity work, and the ambitious tools. That is how this becomes the toolkit people reach for first.

## What is next

There is plenty left to build. The Cocoa backend needs to mature. More widgets need deeper parity across platforms. The editor needs more property controls and richer drag/resize workflows. The Canvas needs stronger native paint evidence, and the long-range roadmap separates advanced desktop controls from a future host-driven mobile program. Those are tractable problems: the core is concrete, the examples are executable, and the test story is already part of the architecture.

`native-gui-rs` is MIT-licensed and built in the open. If you care about Rust desktop software that feels at home on the operating system, this is a project worth watching, using, and improving.

**[Explore `native-gui-rs` on GitHub](https://github.com/chrisliebert/native-gui-rs)**
