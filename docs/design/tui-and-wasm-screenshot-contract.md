# Specification: TUI and Web screenshot capture contract

> **Spec type:** Capture-lane contract; load-bearing for the generated visual
> gallery, manifest, and L4 screenshot evidence.
> **Date:** 2026-10-18 UTC. **Author:** Lane L1 contract-gallery (dispatch wave 65).
> **Decision owner:** Native GUI maintainer.
> **Status:** Design baseline for B-1182. The `web` lane has partial captures;
> the `tui` lane has no committed captures until B-1188/B-1190 land. This
> document is normative for both capture scripts and the gallery generator.
> **Companions:** [WASM/DOM backend](wasm-dom-backend.md),
> [testing matrix](../quality/testing-matrix.md),
> [screenshot gallery](../screenshot-gallery.md),
> [screenshot manifest](../screenshots/manifest.json), and
> [active backlog](../backlog.md).

## 1. Purpose and scope

The shared visual gallery must compare every application, demo, and widget
across five lanes: Windows, macOS, Linux, Web, and TUI. The Web and TUI lanes
are not desktop window servers, so a shared capture contract is required to
keep their evidence honest and mechanically comparable with the three native
desktop lanes.

This contract fixes:

- the lane ids, badges, output roots, and default status;
- manifest-driven example selection and bare-mode mounting of the real
  example (no static mockups);
- the fixed viewport and the settle hook each capture script waits on;
- global serialization of capture runs;
- the definition of a TUI screenshot as a headless cell-grid raster;
- the only widget capabilities that may degrade to a labeled placeholder;
- the rule that generated gallery and manifest files are never hand-edited.

It does not claim that the `tui` lane or its captures exist. The TUI backend,
headless runner, and capture script are tracked separately (B-1183, B-1188,
B-1190). Until they land, every TUI cell remains `in-development`.

## 2. Lane identity and output paths

The generator recognises exactly these two non-desktop lanes:

| Lane id | Display name | Badge | Backend | Default status |
|---|---|---|---|---|
| `web` | Web | `Web` | WASM / HTML5 DOM (`native-gui-web`) | `in-development` |
| `tui` | TUI | `TUI` | Cell-grid terminal substrate (`native-gui-tui`) | `in-development` |

Captures live under one root per lane, with one subdirectory per manifest
category:

| Category | `web` path | `tui` path |
|---|---|---|
| `application` | `docs/screenshots/web/apps/` | `docs/screenshots/tui/apps/` |
| `demo` | `docs/screenshots/web/demos/` | `docs/screenshots/tui/demos/` |
| `widget` | `docs/screenshots/web/widgets/` | `docs/screenshots/tui/widgets/` |

The filename is exactly `<example-id>.png`, where `<example-id>` is the
manifest entry's `id` (for example `gui_widget_button.png`). A lane must not
copy or alias a PNG from another lane, the Mock backend, a design mockup, or
the action-showcase corpus. A missing file is represented by the lane's
default status, never by a borrowed image.

## 3. Manifest-driven example selection

`docs/screenshots/manifest.json` is the sole inventory of example ids and
categories for capture. Both capture scripts enumerate `entries[]` in that
file and select rows by `category`; they do not keep a second hard-coded list
that can drift from the generator's example discovery.

- A full run captures every id in the selected category.
- A filtered run accepts `--example <id>` (repeatable) and rejects ids that do
  not exist in the manifest or do not match the requested category.
- The id is passed verbatim to the real example: Web mounts
  `?example=<id>`, and the TUI runner receives `--example <id>`.
- Captures are written only to the lane root derived from the manifest
  category. The generator discovers them by the same path rule.

The manifest and gallery are outputs, not inputs to be edited by hand. If a
lane is added or an example moves category, change the generator and
regenerate.

## 4. Bare-mode capture and fixed viewport

Every lane captures the real example in bare mode. Bare mode means the
example's own window/presentation surface is the only content in the image;
gallery navigation, sidebars, search boxes, documentation shell, terminal
padding, scrollbars, and host window decorations are excluded.

| Lane | Bare-mode entry | Fixed viewport |
|---|---|---|
| `web` | `index.html?mode=bare&example=<id>` | 1280 x 800 CSS px, device pixel ratio 1; the PNG is clipped to the example window's box |
| `tui` | headless runner `--bare --example <id>` | 80 x 24 cells, rasterized at 8 x 16 px per cell to 640 x 384 px |

The Web image is clipped to the bounding box of the example's window
(`#app-root .ng-window`) inside the fixed viewport (B-1550). The page around
the window is presentation shell, so a full 1280 x 800 frame was mostly empty
page; the clip keeps the image the size of the app, like the desktop lanes'
window captures. The viewport the example lays out in does not change.

The viewport is fixed for every capture of a lane. A capture script must not
resize the browser window or terminal grid adaptively while a capture is in
progress, and the example must not receive a different size for an app, demo,
or widget row. A lane that wants a second viewport introduces a new explicit
contract revision; it does not silently vary the size.

Bare mode still executes the example's normal construction and update code.
It removes presentation shell only; it does not replace the example with a
fixture, a screenshot of a different run, or a hand-authored mockup.

## 5. Settle contract

A capture may be taken only after the lane reports that the first frame has
settled. A fixed sleep is not a settle hook. Both scripts read the same
timeout setting, `NATIVE_GUI_CAPTURE_SETTLE_TIMEOUT_MS`, default `15000`.

### 5.1 Web settle hook

The Web shell exposes one page-global boolean:

```js
window.__NATIVE_GUI_CAPTURE_READY__ === true
```

The shell resets it to `false` before mounting and sets it to `true` only
after all of the following have happened:

1. the real example has mounted into the bare root;
2. the owned layout pass has applied final geometry;
3. `document.fonts.ready` has resolved;
4. two consecutive `requestAnimationFrame` callbacks have run with no pending
   `UiEvent` and no queued property mutation.

The capture harness polls the boolean and issues the screenshot command only
after observing `true`. It must not infer readiness from a network-idle event,
a fixed delay, or the presence of a DOM node. A page that never reaches
`true` is a failed capture; no image is written.

### 5.2 TUI settle hook and exit marker

The headless TUI runner is a process, so its settle signal is stdout plus a
successful exit. It writes exactly one ready line after the cell grid has been
rendered twice with an empty event queue:

```text
NATIVE_GUI_CAPTURE_READY <example-id> 80x24
```

It then rasterizes the settled frame buffer, writes the PNG, and prints
exactly one completion line before exiting with status 0:

```text
NATIVE_GUI_CAPTURE_WRITTEN <example-id> docs/screenshots/tui/<category>/<example-id>.png 640x384
```

The capture script treats exit status 0 **and** a matching
`NATIVE_GUI_CAPTURE_WRITTEN` line as success. A missing ready line, a missing
written line, a non-zero exit, or any stderr line fails the capture. The
script must never scrape ANSI escape output, parse a live terminal, or treat
the ready line alone as a finished image.

### 5.3 Timeout and failure

On timeout, the script terminates the runner or browser, removes any partial
PNG for that id, and records the id as failed. It does not retry with a longer
blind sleep and does not leave a stale image that a later generator run could
mistake for evidence.

## 6. Serialization of capture runs

Capture runs are globally serialized: never two capture runs at once, one
script at a time. This applies across Web, TUI, and the existing desktop
lanes, including single-example invocations.

Every capture script acquires an exclusive advisory lock on
`target/screenshot-capture.lock` before building, starting a browser or
runner, or writing under `docs/screenshots/`. A non-blocking lock failure
prints the owning-pid message and exits with status `75` (`EX_TEMPFAIL`);
scripts do not queue, wait, or start a second lane. The lock is held for the
whole run, including the final generator invocation, and is released on every
exit path via a trap.

CI must not schedule two capture jobs concurrently. The lock is the local
safety net; the workflow-level serialization is the authoritative CI rule.

## 7. What a TUI screenshot is

A TUI screenshot is a PNG rasterized by the headless runner from an in-memory
cell-grid frame buffer. It is produced by the runner's
`snapshot_rgba() -> Vec<u8>` path and encoded by the runner, using the
embedded monospace bitmap font (8 x 16 glyphs, RGBA8). It is **not**:

- an ANSI or escape-sequence dump (`.ansi`, `.txt`, or terminal log);
- a screenshot of a live TTY, terminal emulator, tmux pane, or pseudoterminal;
- an X11/Wayland window grab of a terminal application;
- a hand-authored diagram or a re-rendered mockup of the application.

The runner must not allocate a pseudo-terminal, link ncurses, or depend on a
host font. A valid TUI PNG has exactly the fixed viewport dimensions
(640 x 384 for the 80 x 24 grid), an opaque background, and no host cursor,
selection, or scrollback artifacts. Cell content comes from the same
application code and widget model the interactive TUI backend uses.

## 8. Degradation rules

A lane that cannot implement a capability must say so in the image. Drawing a
native-looking control, a fake dialog, a fake tray, or an ASCII imitation of
a GPU surface is prohibited. For this contract, only the following capability
classes may render an honest labeled placeholder:

| Capability / widget kind | TUI lane | Web lane (when no real browser surface exists) |
|---|---|---|
| `VulkanCanvas` | labeled placeholder; no Vulkan surface | real WebGPU/WebGL2 surface if the runner can create one; otherwise labeled placeholder |
| `MetalCanvas` | labeled placeholder; no Metal surface | labeled placeholder (Metal is not a browser API) |
| Tray icon / notification-area icon | labeled placeholder; no OS tray exists | labeled placeholder; no browser tray exists |
| `FileChooserDialog` (OS file picker) | labeled placeholder; headless lane has no OS picker | browser-native `<input type="file">` is a real control; use it when available, otherwise labeled placeholder |
| `ColorDialog` (OS color picker) | 16-color ANSI block selector grid (§8.5, RFC CAP-029) | browser-native `<input type="color">` is a real control; use it when available, otherwise labeled placeholder |
| `FontDialog` (OS font picker) | terminal typographic attribute toggles (§8.5, RFC CAP-029) | semantic typography affordance (`<div class="ng-font-picker">`, §8.5, RFC CAP-029) |

All other widget kinds must have a real mapping on the lane. If a new kind
cannot be represented, its manifest cell is `unsupported` with no PNG; it is
not added to this placeholder list by a capture script.

### 8.1 Placeholder label format

A placeholder is a bordered, non-interactive region inside the widget's
allocated bounds whose visible text names both the capability and the lane:

```text
+----------------------------------------------+
| VulkanCanvas - unsupported on TUI lane       |
| [degraded capability placeholder]            |
+----------------------------------------------+
```

The exact wording may differ per capability, but the label must contain the
capability name and the literal lane name (`TUI` or `Web`). It must not use
native control decorations, fake menu items, or a simulated dialog result. The
placeholder is visual evidence of a typed refusal, not evidence of the
capability.

### 8.2 Tray service exception

The tray icon is an application-level service, not a `WidgetKind`. It is
expressed through the `Backend` methods `create_tray_icon`,
`destroy_tray_icon`, `set_tray_icon_tooltip`, `set_tray_icon_menu`,
`set_tray_icon_visible`, and `set_tray_icon_icon`. On a lane with no native
notification area, a visible tray request must produce a labeled placeholder
that names `Tray icon` and the literal lane (`TUI` or `Web`), and must not
return success while rendering nothing:

- `tui`: one labeled footer row per visible request, with the request details
  on a second row. The footer is reserved space; it never overlays the
  application window. Hiding or destroying the request removes the rows.
- `web`: one fixed, non-interactive DOM note per visible request
  (`div.ng-tray-placeholder` inside `div.ng-tray-placeholder-stack`) in the
  capture viewport. It is not a canvas, dialog, button, or any other
  native-looking control, and stacked requests do not overlap.

A lane may instead return `GuiError::UnsupportedCapability("tray_icon")`; in
that case the capture layer must render the refusal as a labeled frame and no
cell may be counted as captured.

### 8.3 Lane exception register

The complete non-native capability set for the two lanes is:

| Capability | `tui` visible evidence | `web` visible evidence |
|---|---|---|
| `VulkanCanvas` | labeled widget placeholder; `vulkan_surface == false` | labeled widget placeholder; no `<canvas>`/WebGPU surface |
| `MetalCanvas` | labeled widget placeholder; `metal_surface == false` | labeled widget placeholder; Metal is not a browser API |
| Tray icon | labeled footer rows; no tray service | fixed labeled DOM note; no notification-area API |
| `FileChooserDialog` | labeled widget placeholder | real `<input type="file">`; placeholder only if the element cannot be created |
| `ColorDialog` | labeled widget placeholder | real `<input type="color">`; placeholder only if the element cannot be created |
| `FontDialog` | labeled widget placeholder | labeled widget placeholder; no `<dialog>` or font form controls |

No other `WidgetKind` may use a capability placeholder on these lanes. A
`DirectX` surface has no `WidgetKind`; if one is added, it follows the
`VulkanCanvas`/`MetalCanvas` rule. Both lanes report
`gpu_surface_capabilities()` with every native surface flag false and
`diagnostic_placeholder: true`, so the `DiagnosticPlaceholder` degradation
policy mounts the labeled placeholder through the shared `Ui` API.

### 8.4 Manifest and status semantics

- A PNG containing only real lane content, or a correctly labeled placeholder,
  may be `captured`.
- A capability the lane cannot render at all is `unsupported` and has no PNG.
- An example with no committed TUI capture stays `in-development`; it is never
  promoted by copying a Web/desktop image or by a hand-written manifest row.
- No placeholder may be counted as native parity evidence in documentation.

### 8.5 Picker capability progression path (RFC CAP-029 / B-1488)

Under normative RFC [`native-gui-docs/decisions/cap-029-picker-capability-progression-rfc.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/decisions/cap-029-picker-capability-progression-rfc.md),
picker dialogs (`FontDialog` on Web; `ColorDialog`, `FontDialog`, `FileChooserDialog`
on TUI) progress from static `[degraded capability placeholder]` frames to
standard platform affordances:

1. **Web `FontDialog`**: advances from a static degraded placeholder to a
   semantic typography select group (`<div class="ng-font-picker">` containing
   font-family `<select>`, size `<input type="number">`, and weight `<select>`).
   Browser-native `<input type="file">` and `<input type="color">` remain the
   standard controls for `FileChooserDialog` and `ColorDialog`.
2. **TUI `ColorDialog`**: advances from a static degraded placeholder to an
   interactive 16-color ANSI block selector grid (`[■ 0]...[■ 15]`).
3. **TUI `FontDialog`**: advances from a static degraded placeholder to terminal
   text rendition attribute toggles (`[X] Bold`, `[ ] Dim`, `[X] Underline`).
4. **Transition Protocol**: Existing contract assertions verifying the literal
   placeholder strings remain normative until each lane's implementation, unit
   tests, and screenshot gallery baseline are migrated simultaneously in a
   dedicated implementation wave.

## 9. Generated files are never hand-edited

The following are generated outputs:

- `docs/screenshot-gallery.md`
- `docs/screenshots/manifest.json`
- `docs/screenshots/widgets/manifest.json`
- the generated showcase pages under `docs/showcase/`
- the generated marker sections of `docs/examples-index.md`

Never hand-edit them. Change `scripts/update_screenshot_gallery.py` (or the
capture inputs) and regenerate with:

```bash
python scripts/update_screenshot_gallery.py
```

`--verify` is read-only and must remain that way; it checks committed output
against an in-memory rebuild without rewriting files or bumping
`last_updated`.

## 10. Verification and acceptance

A lane change is complete only when all of the following pass:

1. `python scripts/update_screenshot_gallery.py --verify` succeeds and the
   matrix reports five lanes (Windows, macOS, Linux, Web, TUI).
2. Every committed TUI PNG decodes as a PNG at exactly 640 x 384 and has a
   matching `NATIVE_GUI_CAPTURE_WRITTEN` record from its capture run.
3. A capture run started while another capture holds the lock exits `75`
   without writing a file.
4. No TUI cell is `captured` unless its PNG exists; every missing TUI cell is
   `in-development`, not a guessed status.
5. The generated gallery and manifest are reproducible from the generator;
   `git diff --check` and `python scripts/check_mojibake.py` pass.

## 11. Non-goals and open items

- No live terminal, PTY, ncurses, terminal-emulator, or window-server capture.
- No terminal-emulator-specific font metrics; the embedded bitmap font is the
  only raster source.
- No claim that a labeled placeholder implements the capability.
- No automatic TUI capture job until the headless runner and script land
  (B-1188/B-1190); CI wiring is B-1200.
- The Web settle global and TUI stdout markers are design contracts for the
  upcoming capture harnesses. Existing desktop scripts are not required to
  emit them, but they must still honor the serialization lock when they are
  next modified.
