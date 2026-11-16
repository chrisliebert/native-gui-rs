# Lean Integration Release Plan

**Status:** Plan, revision 3 (2026-10-03), with implementation updates through 2026-10-07. It supersedes the earlier git-submodule proposal: everything stays in **one GitHub repository**. The workspace split and module slicing are implemented (B-829/B-823/B-1022); widget-family slicing remains B-1023. The remaining plan is tracked in the live backlog (section 8).

**Module-slicing update:** core and facade defaults select `full`. A
`default-features = false` consumer explicitly selects optional modules and a
backend; bare core/facade exclude Mock and serde. The cfg-free starter explicitly
requests `mock` and `routes` (B-1045). Generated native consumers instead omit
Mock (B-1033). Do not treat the illustrative family feature graph in section 3
as implemented; B-1023 still owns that cross-backend phase.

**Final isolated module footprint (2026-10-07, B-1022):** identical
three-widget Mock workload in `crates/native-gui/tests/lean-consumer`, Apple Silicon,
`release-small` (`s`, fat LTO, one codegen unit, abort, stripped):

| Selected modules | Binary bytes |
|---|---|
| Full facade + Mock | 352,512 |
| Same modules without declarative | 352,512 |
| Mock + serde/i18n/window-state/bindings, without routes/async | 335,920 |
| Mock only (required display enumeration remains) | 335,920 |
| Cocoa only, separately linked and not run during captures | 734,528 |

Every Mock variant ran and reported three widgets; isolated dependency tests
prove bare/Cocoa-only consumers exclude Mock and optional full modules. These
are binary footprint measurements, not native speed or process-memory evidence.
Default/Cocoa tests and 40 host-applicable feature combinations pass; real
GTK/Win32 no-default acceptance remains B-1057.

**Goal:** An application that embeds native-gui ships only the code it can actually reach, built with the best available size/speed settings. Contributors keep a single repository with every example, tool, and document.

## 1. What decides binary size (measured 2026-10-03)

**Probe app:**
- One `Window`, `Container`, and `Button` on `gtk-backend`.
- Built against commit `082c03c`, the last commit before the in-flight B-795 `RichText` arm; `HEAD` does not build with `gtk-backend` until B-796 lands.
- Linux x86-64, GTK4 linked dynamically and not counted.
- Every run below opened its window under Xvfb and stayed in the event loop until the 4-second timeout.

| # | Configuration | Stripped size | vs. #1 |
|---|---|---|---|
| 1 | Default `release`, stripped | **1,072 KB** | — |
| 2 | Size profile (`opt-level="z"`, `lto`, `codegen-units=1`, `panic="abort"`), today's deps | 900 KB | −16% |
| 3 | #2 + **taffy flexbox-only** (no native-gui code change) | **690 KB** | −36% |
| 4 | #3 with `opt-level="s"` | 729 KB | −32% |
| 5 | #3 with `opt-level=3`, fat LTO (speed profile) | 811 KB | −24% |
| 6 | #3 + nightly `-Zbuild-std`, `panic=immediate-abort`, `-Zfmt-debug=none`, `-Zlocation-detail=none` | **352 KB** | −67% |

Code breakdown for #2 (from `cargo bloat`), 644 KiB `.text`:

| Crate | Size | Share |
|---|---|---|
| std | 277 KiB | 43% |
| taffy | 190 KiB | 30% |
| native-gui | 120 KiB | 19% |
| serde, serde_json | 0 | — |

The linker already drops serde and serde_json because the app never calls them.

### 1.1 The rule these numbers teach

The linker removes code that is **statically unreachable**. It cannot remove code reached through a **runtime value**.

- **taffy:** it picks grid, block, or flex layout from `Style::display` at runtime. So about 140 KiB of grid and block layout ships in a flex-only app until taffy's own Cargo features turn it off. native-gui only uses `Display::Flex`.
- **native-gui:** `GtkBackend::create_widget` (28 KiB, the largest native-gui function) is one large `match` over `WidgetKind`. Every widget's constructor, signal trampolines, and helpers (for example `toolbar_icon_image`, 9 KiB) are linked even though the app only creates a Button. Similar dispatch exists in `Ui` (280 `WidgetKind::` references), Win32 (12 kind-matches), and Cocoa (17).
- **Crate boundaries do not change this.** Moving code into another crate neither adds nor removes reachable code. Splitting crates is worth doing for API boundaries, compile time, and packaging (section 4), but it is **not** a binary-size tool. Size is controlled by:
  - build profiles (section 2);
  - **Cargo features** that delete runtime-dispatched code at compile time (section 3);
  - optionally, the nightly std rebuild (section 2.3).

## 2. Build profiles: the biggest win, no API change

### 2.1 Profiles we document and ship

Cargo profiles are set by the **final application**, not by libraries. native-gui therefore documents these profiles rather than imposing them. They are also defined in the workspace `Cargo.toml`, so native-gui's own examples and size lane use them (`cargo build --profile release-small`):

```toml
# Documented default for shipping apps (D7): small, still fast.
[profile.release-small]
inherits = "release"
opt-level = "s"        # "z" measured ~5% smaller (690 vs 729 KB) but slower
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true

# Fastest binary on stable Rust.
[profile.release-fast]
inherits = "release"
opt-level = 3
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

### 2.2 Size and speed trade-off

Size and speed pull against each other. For a GUI, the hot paths are layout and event dispatch, and both are already benchmarked (`layout_computation`, `event_dispatch`).

**Recommended default:**
- **Apps:** `release-small` with `opt-level = "s"`.
- **Measurement:** the size lane records both `release-small` and `release-fast` numbers, and runs the benches under both. A regression above 10% on either axis needs a decision.

**`panic = "abort"`** is safe for Native GUI apps:
- Native callbacks already must not unwind across FFI.
- On GTK, glib already aborts on a panic inside a callback.
- The guide will state that this disables `catch_unwind` recovery.

### 2.3 Optional nightly "ultra" profile (documented, not required)

```sh
RUSTFLAGS="-Zunstable-options -Cpanic=immediate-abort -Zlocation-detail=none -Zfmt-debug=none" \
cargo +nightly build --profile release-small -Z build-std=std,panic_abort --target <host-triple>
```

This halves the binary again (690 KB → 352 KB) by rebuilding std without panic and formatting machinery. Trade-offs:
- It needs nightly.
- Panics print nothing.
- `{:?}` output is blanked, so `Debug` messages inside `GuiError` become useless.

It is documented as an opt-in for size-critical shipping, not as a supported default.

## 3. Cargo features: compile out what dispatch keeps alive

### 3.1 Dependency trim (immediate, about −210 KB)

```toml
taffy = { version = "0.14", default-features = false, features = ["std", "taffy_tree", "flexbox", "content_size"] }
serde = { version = "1", features = ["derive"], optional = true }
serde_json = { version = "1", optional = true }
```

- The taffy change built and ran with no native-gui source change (configuration #3).
- Making serde optional saves no bytes, because the linker already drops it. It still removes two crates from every minimal build's compile and audit graph.

### 3.2 Two feature sets

| | **Minimal** | **Developer / full** |
|---|---|---|
| Cargo | `native-gui = { version = "1", default-features = false, features = ["gtk"] }` | `native-gui = "1"` (the default is the full library) or `features = ["developer"]` |
| Contains | Core `Ui`, layout, accessibility/focus, basic widget families, one backend | Every widget family and module; Mock; plus `e2e` and advanced controls with `developer` |

```toml
[features]
default = ["full"]
full = ["serde", "window-state", "i18n", "async", "routes", "declarative", "art-provider", "mock",
        "widgets-text", "widgets-choice", "widgets-range", "widgets-data", "widgets-media",
        "widgets-canvas", "widgets-containers", "widgets-pickers"]
developer = ["full", "e2e", "advanced-controls"]
```

### 3.3 Widget-family features (the Native GUI-side lever)

This follows the pattern `windows-rs` and `objc2-app-kit` already use in Native GUI's own dependency list: **one feature per API family, so you pay only for what you name.**

- `WidgetKind` variants and their `Ui::set_*` accessors get `#[cfg(feature = "widgets-…")]`.
- Every backend's per-kind `match` arm and helpers are gated the same way. A disabled family's code is then never compiled, so it does not depend on the linker removing it.
- `#[non_exhaustive]` (decision D2) makes this semver-safe: downstream matches already need a `_` arm.

| Family | Kinds (all 32 current `WidgetKind` variants; finalized in B-823) | Always on? |
|---|---|---|
| core | Window, Container, Label, Button, Separator, GroupBox, AlertDialog | yes |
| `widgets-text` | TextInput, TextArea, LinkLabel, RichText | |
| `widgets-choice` | Checkbox, RadioButton, ComboBox | |
| `widgets-range` | Slider, SpinBox, ProgressBar | |
| `widgets-data` | ListView, TreeView, DataList, DataGrid | |
| `widgets-media` | Image | |
| `widgets-canvas` | Canvas, VulkanCanvas (the latter still also needs `vulkan-demo`) | |
| `widgets-containers` | Tabs, SplitPane, Toolbar, plus menus (`menus.rs`) | |
| `widgets-pickers` | DatePicker, Calendar, FileChooserDialog, ColorDialog, FontDialog | |

**Rules:**
- Accessibility, focus, keyboard navigation, and the `Backend` contract are **never** gated.
- A feature removes API; it never changes the behavior of what remains.
- `Ui::create` returns `GuiError::UnsupportedWidget` for kinds compiled out of a dynamic (`ui!`/designer JSON) document. It never panics.

### 3.4 Module features (from revision 2, unchanged)

| Ease | Modules |
|---|---|
| Free | `i18n`, `bindings`, `window_state` |
| Small | `routes`, `async_ui`, `displays` |
| Medium | `declarative` |
| Special | `mock`, gated `#[cfg(any(test, feature = "mock"))]`. Downstream tests use `native-gui = { …, features = ["mock"] }` in `[dev-dependencies]` |

## 4. One-repository workspace layout (Rust best practice)

This is the standard multi-crate workspace used by `bevy`, `wgpu`, `iced`, and `egui`: one repository, one `Cargo.lock`, one `target/`, and several crates with explicit boundaries.

```
native-gui/                                one GitHub repo
├── Cargo.toml                      [workspace] + [workspace.package] + [workspace.dependencies]
├── crates/
│   ├── native-gui/            published   facade: `pub use native_gui_core::*` + feature-selected backend re-exports
│   ├── native-gui-core/       published   Ui, Backend trait, widgets, events, layout, theme, access, focus
│   ├── native-gui-gtk/        published   GtkBackend        (deps: gtk4, gdk4-*)
│   ├── native-gui-win32/      published   Win32Backend      (deps: windows, windows-core)
│   ├── native-gui-cocoa/      published   MacosBackend      (deps: objc2*)
│   ├── native-gui-mock/       published   MockBackend + e2e (test-only for downstream)
│   └── native-gui-macros/     published   `ui!` if it becomes a proc-macro
├── apps/
│   ├── native-gui-builder/    published   visual builder binary crate (decision D5)
│   └── native-gui-examples/   publish = false: every gui_*/mock_* example + image/ureq/pulldown-cmark/csv/… deps
├── tools/
│   ├── mcp/            publish = false
│   ├── size-probe/     publish = false   (section 6)
│   └── xtask/          publish = false   (optional: wraps the python checks behind `cargo xtask`)
├── docs/  book/  scripts/  .github/      unchanged, never packaged
```

### 4.1 What the split buys

- **Packaging is correct by construction.** `cargo package` ships only the crate's own directory. The facade tarball holds `src/` plus a README; it cannot accidentally include 200 examples, the book, or assets. The `include` allowlist problem disappears.
- **Dependency isolation.** Example-only dependencies live in `apps/native-gui-examples`, so they never enter the library's `[dev-dependencies]`. The B-452 constraint ("no C-compiling dev-deps in the shared graph") then holds structurally.
- **Faster, parallel builds.** `native-gui-core` compiles once and backends compile in parallel. Touching the GTK backend no longer recompiles Win32-gated code paths or the examples' heavy dependencies.
- **Enforced boundaries.** Backends can only use `native-gui-core`'s public API.
  - Measured coupling: backends already import public items (`crate::widgets`, `ui::TextMeasure`, `artprov`, `menus`, `advanced`, `properties`, `pickers`), and `ui.rs` has only 4 `pub(crate)` items.
  - Anything backends need but apps should not see goes into a documented `native_gui_core::backend_support` module marked `#[doc(hidden)]`.
- **Third-party backends become possible** against `native-gui-core` alone.

### 4.2 What it does not buy

No binary-size change by itself (section 1.1). Its cost is a one-time large, serialized move:
- `git mv` keeps history;
- `crate::` paths are rewritten;
- doctests and `apps/native-gui-examples/examples/common` paths are updated;
- the `native-gui-mcp` lanes, scripts, skills, and book source map are retargeted.

### 4.3 Downstream experience stays one line

```toml
[target.'cfg(target_os = "linux")'.dependencies]
native-gui = { version = "1", default-features = false, features = ["gtk", "widgets-text"] }
[target.'cfg(target_os = "windows")'.dependencies]
native-gui = { version = "1", default-features = false, features = ["win32", "widgets-text"] }
```

The facade maps `gtk`, `win32`, and `cocoa` to optional dependencies on the backend crates, and re-exports one `native_gui::NativeBackend` alias for the enabled backend. The current `gtk-backend`, `windows-backend`, and `cocoa-backend` names stay as aliases for one release.

## 5. Sequencing (all before the first crates.io publish unless noted)

1. **B-825: taffy flexbox-only and optional serde.** About −210 KB and a tiny diff, so it lands first.
2. **B-830: `#[non_exhaustive]`** on `UiEvent`, `WidgetKind`, and `GuiError`.
3. **B-829: workspace split** (section 4). One serialized change while no dispatch wave is running.
4. **B-823: `full`/`developer` feature sets, module features, then widget-family features** (section 3). These go family by family, each with Mock + GTK + Win32 parity and a size-lane measurement.
5. **B-824: packaging gates.** `cargo package --list` allowlist per published crate, `cargo publish --dry-run` across the workspace, and deletion of the shim crates (decision D3).
6. **B-826 and B-827:** size lane with committed budgets, then the embedding guide.
7. **B-831: `theme_listener.rs` cleanup** (done), then **B-832: high-contrast detection**. Independent; any time.

Budget targets, to be re-baselined after each step and committed in B-826:

| Profile | Today | After B-825 | Target after B-823 |
|---|---|---|---|
| `release-small`, core only + GTK | 900 KB | 690 KB | ≤ 550 KB |
| Nightly ultra (documented, not gated) | — | 352 KB | ≤ 280 KB |

## 6. Guardrails (B-826)

- **`tools/size-probe`** builds the hello-button app with `--no-default-features --features <backend>` under `release-small` and `release-fast`:
  - on Linux and Windows, plus macOS once its lane is live;
  - CI fails if size is more than 5% over the committed budget;
  - a `cargo bloat --crates` report is attached as a CI artifact.
- **Feature matrix:** `cargo hack check --each-feature --no-dev-deps -p native-gui`, plus `--no-default-features` with each backend.
- **Packaging:** a per-crate `cargo package --list` allowlist diff, and a `cargo tree -e normal` snapshot of the minimal build.
- **Performance:** the existing `layout_computation` and `event_dispatch` benches run under both profiles. A regression above 10% needs a recorded decision.

## 7. Decisions

| # | Question | Decision |
|---|---|---|
| D1 | Default features | **Full library** (`default = ["full"]`); minimal = `default-features = false` |
| D2 | `#[non_exhaustive]` on `UiEvent`/`WidgetKind`/`GuiError` | **Yes**, before first publish |
| D3 | Publish the `native-gui-rs` shim | **No.** Delete `crates/native_gui_shim` and `crates/native-gui-rs` after migrating `apps/native-gui-examples/tests/csv_interaction.rs` and B-705 off the `native_gui_rs` alias |
| D4 | `crates/native-gui-core/src/theme_listener.rs` | **Decided 2026-10-03: deleted.** The four presets now ship as `HighContrastPreset` + `Theme::high_contrast` in `theme.rs` (B-831, done). High-contrast detection follows as B-832 |
| D5 | Builder as its own crate | **Yes**: `apps/native-gui-builder`, in this repository |
| D6 | Repository strategy | **One repository, multi-crate Cargo workspace.** The git-submodule proposal from revision 2 is withdrawn |
| D7 | Default build profile in docs | **Decided 2026-10-03:** `release-small` with `opt-level="s"`; `release-fast` documented alongside; nightly ultra as opt-in. Both profiles are defined in the workspace `Cargo.toml` |

### 7.1 Background on `crates/native-gui-core/src/theme_listener.rs` (D4)

**Outcome (2026-10-03):** the module is deleted and the presets are salvaged into `theme.rs` (B-831). Detection is B-832. The notes below record the reasoning.

- **It is a 1.7k-line module from B-609/B-621 that has never been compiled:** no `mod theme_listener;` exists, so its 19 tests have never run in CI.
- **It duplicates shipped code:**
  - it defines its own `ThemeMode` and `Color`;
  - it re-implements system theme observation, which already ships as CAP-004c: `Backend::system_theme_mode`, `ThemeCapabilities`, and `UiEvent::ThemeChanged`;
  - its contrast math already exists in `focus.rs`.
- **It is Mock-only.**
- **Worth salvaging:**
  - the four high-contrast palettes, moved into `theme.rs`;
  - additive high-contrast detection through the existing contract (`ThemeCapabilities::high_contrast_detection`, `UiEvent::ThemeChanged` carrying a high-contrast flag, `Ui::system_high_contrast`), with Mock + GTK + Win32 parity.

## 8. Backlog rows (`LEAN-REL`)

| Row | Pri | Scope |
|---|---|---|
| B-825 | P1 | taffy flexbox-only + optional serde (−210 KB measured) |
| B-830 | P1 | `#[non_exhaustive]` on `UiEvent`/`WidgetKind`/`GuiError` |
| B-829 | P1 | Single-repo multi-crate workspace split (section 4); replaces the submodule migration |
| B-823 | P2 | `full`/`developer` sets, module features, widget-family features with parity and size-lane evidence |
| B-824 | P1 | Per-crate packaging allowlists, workspace `publish --dry-run`, shim deletion |
| B-826 | P2 | Size/speed lanes, feature matrix, dependency snapshot, budgets |
| B-827 | P2 | Embedding guide (profiles, ultra recipe, feature table, per-OS Cargo snippets), README, book, claim-ledger row |
| B-831 | P2 | `theme_listener.rs` deleted; presets salvaged into `theme.rs` (done) |
| B-832 | P2 | System high-contrast detection through the CAP-004c contract, Mock + GTK + Win32 |
