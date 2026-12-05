# TUI (Cell-Grid) Backend

The TUI backend draws the same widget tree as a grid of character cells. It
does not need a terminal to do that: `TuiBackend` composes frames in memory,
and you can export one as RGBA pixels or a PNG. It can also paint that grid
into a real terminal with ANSI color when you want to look at it.

The crate is `crates/native-gui-tui/`. Enable it with the `tui-backend`
feature (that flag also turns on the e2e adapter, the same way `gtk-backend`
does). It has no third-party dependencies.

## How it works

Every frame is a `CellGrid`. `TuiBackend::render` draws the widget tree into
that grid and bumps a frame sequence number. A frame is only treated as
settled after the queued events have been drained and the same grid has been
drawn twice; `e2e::settle` is the shared helper that does this for tests and
for the gallery runner.

`TuiBackend::snapshot_rgba` turns the settled grid into pixels. If the
environment variable `NATIVE_GUI_TUI_CAPTURE_PATH` is set to a file path in a
spawned example process, the backend writes at most one PNG of the settled
frame and then stops. That is how
`scripts/capture_tui_screenshots.sh` works.

Display scaling does not apply: the terminal's font size decides how big a
cell looks. See [High-DPI Displays](high-dpi.md).

### Widgets

The whole `WidgetKind` catalog is drawn: windows, labels, buttons, lists,
grids, menus, dialogs, and so on, each as a cell-grid sketch in
`crates/native-gui-tui/src/widgets/`. `Canvas` is drawn as a coarse sketch of
the scene. `VulkanCanvas` and `MetalCanvas` are labeled placeholders; this
backend does not create a GPU surface. There is no WebView on this backend.

Default compressed sizes stay small enough for an 80×24 grid
(`MAX_COMPRESSED_ROWS` is 3, `MAX_COMPRESSED_COLS` is 20) so a fixed footer
can still fit.

### Interactive terminal

`crates/native-gui-tui/src/bin/tui_runner.rs` is an interactive runner for
showcase scenes. It enters the alternate screen, draws 24-bit ANSI color,
restores the terminal on exit (including on panic or SIGINT), and maps keys
(Tab / Shift-Tab, arrows, Enter, text, Esc / `q` / Ctrl-C) onto focus and
activation. The default size is 24 rows by 80 columns; the default scene is
`gui_calculator`.

```bash
cargo run -p native-gui-tui --bin tui_runner -- --list
cargo run -p native-gui-tui --bin tui_runner -- gui_todo_board
```

You can also run an example through the usual feature flag:

```bash
cargo run --features tui-backend --example gui_todo_board
```

Without a TTY, that still exercises the in-memory grid. With
`NATIVE_GUI_TUI_CAPTURE_PATH` set, it can write a PNG instead of (or as well
as) talking to a terminal.

## Test and capture

```bash
cargo test -p native-gui-tui
bash scripts/capture_tui_screenshots.sh
```

The screenshot contract shared with the web lane is described in
[TUI and Wasm screenshot contract](../design/tui-and-wasm-screenshot-contract.md).
Web and TUI gallery captures live in the `screenshots.yml` workflow, which is
skipped when its conditions are not met.
