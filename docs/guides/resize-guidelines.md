# Resize Guidelines

Every window in an Native GUI app should resize the way users expect from a native
desktop app. When the user makes the window bigger, the main content gets
the extra space. When they make it smaller, the content shrinks down to a
sensible minimum, and no essential control gets cut off. This guide sets out
the rules that every `gui_*` example follows (B-819). It also covers the
shared-API features that make those rules cheap to follow, and the audit
that checks them.

## Principles

| # | Rule |
|---|------|
| R1 | **Every window is a layout root, and its event loop runs through `Ui`.** Call `ui.set_layout_root(window)` after the widget tree is attached. Run the loop with `Ui::run_until_closed`, `run_until_closed_with`, `run_routed`, or `dispatch_events*`, or with the shared `platform_backend::run_event_loop(ui)`. Never hand the backend's own loop a `Ui` you have dropped: if `Ui` isn't driving the loop, it never sees `WindowResized`, so layout never runs again. |
| R2 | **The primary content region takes the extra space.** This means the text area, list, grid, tree, canvas, viewer, log, or tab content, plus every container between it and the window. Give each of them `set_flex_grow(id, 1.0)`. Never pin their cross axis with `set_size`. |
| R3 | **Chrome keeps its natural thickness.** Toolbars, button rows, forms, and status lines stay at their natural height and stretch along the window's width. A demo with a single small control (one button, one checkbox) may stay at its natural size in the top-left corner. Stretching a button across a 1700 px window helps nobody. |
| R4 | **Designed dimensions are minimums, not pins.** Use `set_min_size(id, w, h)` to say "at least this big" for a pane that can stretch. Keep `set_size` for things that really are fixed: an inspector column of a set width, an icon, a swatch. |
| R5 | **Content that depends on the space re-flows.** If the number of columns, tiles, or wrap points depends on the width, recompute them when the size changes. `gui_photo_gallery`'s `relayout` is the reference: it uses `Ui::widget(id).size` after the layout pass. |
| R6 | **Shrinking never clips essential controls.** The window's minimum content size covers the chrome. When content can't fit, it scrolls (wrap it in a `ScrollView`) rather than overflowing out of view. |

## API checklist

```rust
ui.set_min_size(editor, 480, 220)?;  // floor for the stretchable pane (R4)
ui.set_flex_grow(editor, 1.0)?;      // take the spare space (R2)
ui.set_layout_root(window)?;         // re-layout on every WindowResized (R1)
ui.show(window)?;
platform_backend::run_event_loop(ui) // Ui-driven loop on every backend (R1)
```

- `set_flex_grow` sets the share of the main-axis space a widget takes. Its
  parent stretches it across the cross axis unless the widget has an explicit
  `set_size`.
- `set_min_size` sets a minimum for the layout pass. `(0, 0)` clears it.
  Unlike `set_size`, it never pins either axis. Win32 honors it as a size
  floor in its automatic layout as well (B-883); GTK and Cocoa do not, so on
  a window that is not a layout root there a min-size-only pane falls back to
  its natural size — pin it with `set_size` when the lane must match.
- `show`, `hide`, `set_visible`, `set_size`, `set_flex_grow` and `attach`
  each mark the layout of a layout root as out of date. Before it next polls
  or waits for an event, `Ui` re-runs layout at the root's last size, so a
  newly shown panel gets laid out without waiting for a resize. This was the
  first half of B-817.
- The window's direct child is auto-sized and grows automatically. Nested
  containers need their own `set_flex_grow`.

## Auditing

`scripts/audit_example_resize.py` launches each built GTK example under X. It
captures the window at its default size, enlarged to at least 1700×1000, and
shrunk to 70%, and scores how much of the gained space holds content:

```bash
cargo build --examples --features gtk-backend
xvfb-run -a -s "-screen 0 1920x1080x24" \
  python3 scripts/audit_example_resize.py --only gui_widget_text_area
```

The script writes `target/resize-audit/report.md` and one
`<example>-sheet.png` contact sheet per example. An example is flagged
`unused-growth` when less than 3% of the gained space differs from the
window background. Apps that paint their own background (calculator, theme,
wizard) can get a false `ok`, so always check the contact sheet too. Win32
and Cocoa use the same shared layout pass. Runtime checks on those platforms
are tracked in the backlog.
