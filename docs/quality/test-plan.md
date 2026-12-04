# Test Plan

Navigation: [documentation map](../README.md) | [testing matrix](testing-matrix.md) | [widget reference](../reference/widget-reference.md) | drawing API | [advanced controls](advanced-controls-test-plan.md)

## Scope

Validate:

- Shared abstraction API behavior
- Backend contract behavior via mock backend
- Native backend compile wiring and examples
- Event dispatch and callback registration behavior
- Native menu wiring and selection callback behavior
- Container orientation behavior (vertical/horizontal)
- Dialog behavior (`FileChooserDialog`, `AlertDialog`, alert severity)
- Retained Canvas scene, input-coordinate, invalidation, viewport, DPI, and renderer lifecycle behavior
- Deterministic Canvas command/reference-pixel behavior and native render evidence

Out of scope for baseline widget checks, except where the dedicated Canvas
conformance section below makes them release gates:

- Pixel-perfect assertions outside the bounded Canvas reference corpus
- Accessibility audits outside advanced-control and Canvas semantic contracts
- Performance benchmarking outside advanced-control and Canvas budgets

## Test levels

The L0–L4 taxonomy is defined once in the [testing matrix](testing-matrix.md#test-levels);
this plan owns the scope, suites, and conventions that apply each level.

Per-widget headless coverage lives in L1–L2 tests. App-style examples additionally ship headless `mock_*` walkthrough binaries (`mock_todo_board`, `mock_file_manager`, `mock_text_editor`, `mock_calculator`, `mock_wysiwyg_editor`) that run with default features in CI via `scripts/run_mock_widget_examples.sh`. The interactive DataGrid pair also has a focused Mock walkthrough (`mock_widget_data_grid`); the earlier blanket claim that mock binaries were removed applies only to older per-widget coverage. Every `gui_widget_*` example now has a headless `mock_widget_*` twin (EXPARITY-001, B-311) — `mock_widget_background_colors`, `mock_widget_container_directions`, `mock_widget_container_scroll`, `mock_widget_file_chooser_dialog`, and `mock_widget_theme` completed the family — so `scripts/check_example_coverage.py` reports an unpaired widget example as an error again.

### Example styling contract (DX-010)

Widget harnesses (`gui_widget_*` / `mock_widget_*`) stay deliberately minimal: they exist to show one control's native look, so they keep the default theme and default spacing. App-style example pairs (a shared `apps/native-gui-examples/examples/common/` core with `gui_*` and `mock_*` entries) adopt the built-in theme at startup through `Ui::set_theme_mode` and derive their flow insets from the active theme's spacing scale (`Ui::theme().spacing`) through container padding/gaps in the shared core, so one composition reads natively on every backend and stays reproducible for captures. Per-widget `ThemeOverride::Padding` is not part of the contract — Win32 and Cocoa reject it with the typed capability error — and heading/body typography uses `ThemeOverride::FontSize` with the theme scale.

Pre-implementation spec reference: design records and [widget reference](../reference/widget-reference.md) define required example/test coverage and API/event expectations for each widget type.

The dedicated [advanced-controls test plan](advanced-controls-test-plan.md) extends this L0-L4 taxonomy with capability-level conformance, security, accessibility, performance, and soak gates for PropertyGrid, StyledText, WebView, ColorDialog, FontDialog, and Toolbar.

The drawing API migration spike extends the same taxonomy with retained-scene lifecycle, deterministic reference pixels, native damage/DPI evidence, resource ownership, robustness, performance, and accessibility gates for `WidgetKind::Canvas`. Backlog epic B-118 tracks delivery.

The test plan covers Windows, Linux, macOS, and the headless Mock backend.

### 1) Unit tests (`src/**/*.rs`)

Focus:
- `WidgetSpec` builder behavior
- Enumerated abstractable widget list
- `Ui` manager create/attach/show/setters
- `Ui` event dispatch and callback registration
- `Ui` menu creation and item registration
- Error returns for invalid IDs

Success criteria:
- All unit tests pass on default build (`cargo test`).

### 2) Functional tests (`crates/native-gui/tests/functional_flow.rs`)

Focus:
- Build a realistic widget tree with multiple widget types.
- Validate parent-child relationships and visibility flow.
- Verify deterministic failure on invalid IDs.
- Validate event queue dispatch ordering via mock backend.
- `functional_all_widget_kinds_create_attach_show` enumerates every `WidgetKind` variant (create/attach/show + assertions).

Success criteria:
- Functional tests pass with no platform GUI dependencies.

### Feature-gated integration test suites & anti-vacuity contract (B-899, B-900, B-910, B-932, B-934)

Several integration test suites in the workspace are gated by platform dependencies or optional feature capabilities:
- `apps/native-gui-examples/tests/e2e_reference_suites.rs`: Exercises multi-application E2E reference flows (Text Editor, Todo Board, Dialog flows). Requires `--features e2e`.
- `apps/native-gui-examples/tests/calculator_e2e.rs`: Calculator interactive math flows and key entry verification. Requires `--features e2e`.
- `apps/native-gui-examples/tests/calendar_planner_e2e.rs`: Calendar planner atomic persistence and event filtering flows. Requires `--features e2e`.
- `apps/native-gui-examples/tests/wizard_e2e.rs`: Multi-step registration wizard branching and validation flows. Requires `--features e2e`.
- `apps/native-gui-examples/tests/picker_e2e.rs`: Color/Font dialog picker flows. Requires `--features e2e`.
- `crates/native-gui/tests/e2e_gallery_scenarios.rs`: Headless screenshot gallery automation scenarios. Requires `--features e2e`.
- `crates/native-gui/tests/win32_contracts.rs`: Exercises Win32 native backend contract invariants, refusal taxonomy, and transactional cascade. Requires Windows host and `--features windows-backend` (plus `--features e2e` for native click interaction tests).
- `apps/native-gui-examples/tests/win32_runtime_evidence.rs`: Exercises runtime window lifecycle, launch, and resize evidence on Win32. Requires Windows host and `--features windows-backend`.

**Anti-Vacuity Rule:**
An integration test executable must never report `running 0 tests; test result: ok. 0 passed; 0 failed`. Silent zero-test execution masks omitted features in automated tooling and local development.

**Mandatory Manifest Policy (B-932, B-934):**
Every feature-gated integration test suite in `tests/*.rs` across all workspace crates must declare an explicit `[[test]]` block with `required-features = [...]` in the package's `Cargo.toml`. Declaring the requirement in the manifest rather than inside the gated source file ensures that invoking `cargo test --test <name>` without the required features fails loudly with exit code 101/1:

```toml
[[test]]
name = "wizard_e2e"
required-features = ["e2e"]
```

With this in place, an explicit invocation without the feature fails loudly with `error: target `<name>` in package `<package>` requires the features: `<feature>`` instead of returning a false green, and the target can no longer be mistaken for executed coverage.

A fallback test *inside* the gated file does **not** work and must not be used: `#![cfg(feature = "...")]` at the top of the file removes the whole translation unit — fallback test included — in exactly the configuration the fallback is meant to detect. That was the defect in the original B-899 change (B-900).

**Residual blind spot.** A whole-package run (`cargo test`, `cargo nextest run`) still does not build a `required-features`-skipped target, and cargo prints no per-target notice for it. The guarantee is therefore "an explicit run cannot produce a false green", not "a skipped suite is reported during a full run". CI must invoke each optional lane explicitly (`--features e2e`, `--features windows-backend`, `cargo test -p native-gui-core --all-features` for the full native-gui-core unit and integration suite per B-912, and `cargo test -p native-gui --features e2e` for e2e_gallery_scenarios per B-910) for it to be enforced. The 5 OS-gated `gtk_*` targets (and similar cocoa/win32) report silent 0-test OK when explicitly invoked off-host; policy: document in this section, require matching-host or cross-check invocation in CI, treat as non-fatal for cross-platform matrix (see testing-matrix.md). native-gui-core is now fully covered on all runners.

### 3) Native backend smoke tests (manual)

#### Linux (GTK4)

Command:
```bash
cargo run --features gtk-backend --example gui_multi_widget
cargo run --features gtk-backend --example gui_widget_data_list
cargo run --features gtk-backend --example gui_widget_data_grid
cargo run --features gtk-backend --example gui_wysiwyg_editor
```

Checks:
- App window opens.
- Label and button appear in container.
- Text area supports multiline input.
- Vulkan canvas host surface is created and sized as expected.
- Container direction examples render with visible vertical/horizontal differences.
- Data list displays populated rows.
- Data grid displays tabular rows as expected.
- File chooser dialog opens native file picker and emits selection/cancel event.
- Alert dialog displays native info/warning/error variants with system icons.
- Menu bar is visible and menu item selection events are produced.
- No panic during `show` and backend `run`.

#### Windows (Win32)

Command:
```bash
cargo run --features windows-backend --example gui_widget_background_colors
cargo run --features windows-backend --example gui_widget_data_list
cargo run --features windows-backend --example gui_widget_data_grid
cargo run --features windows-backend --example gui_wysiwyg_editor
```

Checks:
- Native window opens.
- Label child is visible.
- Text area renders as multiline edit control.
- Vulkan canvas host surface is created and visible.
- Data list renders and accepts populated data.
- Data grid renders multiline/tabular data text.
- Data grid filter/sort controls update rows; selection reports an indexed row and double-click activation advances the task status.
- WYSIWYG palette selection arms a widget, Canvas clicks place or select nodes, and the scene shows frames and handles.
- File chooser dialog opens native file picker and reports selected path/cancel.
- Alert dialog uses system `MessageBox` icon variants for info/warning/error.
- Menu is attached to window and menu item selection events are produced.
- Message loop exits cleanly when window closes.

### Headless app walkthroughs

Run the application-level workflows without a display:

```bash
cargo run --example mock_widget_data_grid
cargo run --example mock_wysiwyg_editor
```

These checks exercise state transitions and shared events; they complement, but
do not replace, the native smoke checks above.

## Canvas drawing conformance

This section is the canonical test contract for backlog B-118 through B-131.
The [Canvas API RFC](../design/canvas-api-rfc.md) and architecture spike define intended API
semantics and this section defines the evidence needed to claim support.

The governing rule is:

> Retaining a `CanvasScene` in `WidgetSpec`, Mock state, or a native map is not
> evidence that a backend paints it.

A renderer matrix cell passes only when it observes commands at the appropriate
boundary: structural commands in Mock, pixels from the reference renderer, and
pixels or an equivalent native paint artifact from a native Canvas.

### Portable Canvas contract under test

- Drawing is supported on the dedicated `WidgetKind::Canvas`, not by
  intercepting paint for arbitrary native controls.
- Application code uses the immediate-style `CanvasRecorder` to build an
  immutable scene outside the native paint callback. Backends retain and replay
  the latest scene whenever the OS requests paint.
- Scene replacement atomically updates retained state and schedules a redraw.
- All geometry and pointer positions use a top-left origin and 96-DPI
  device-independent pixels. The backend reports viewport size and scale factor.
- The scene is clipped to the Canvas viewport; no implicit fit or stretch occurs.
- Full invalidation is the baseline. Rectangular damage is an optimization whose
  pixels must match the corresponding crop of a full render.
- Buffering is backend-owned. There is no portable equivalent of constructing
  `wxAutoBufferedPaintDC` or forcing synchronous pixels.
- Portable commands cannot be silently skipped. Unsupported optional commands
  return `GuiError::UnsupportedCapability`; renderer failures are observable and
  never unwind through FFI.
- WYSIWYG grid dots, selection handles, snap guides, and placeholder glyphs are
  application scene content, not backend Canvas policy.

### Canvas test levels

| Level | Canvas evidence | Minimum gate |
|---|---|---|
| L0 | API and backend compile checks | Shared API leaks no Cairo, HDC, Direct2D, Core Graphics, or platform cfg types; default examples and each native feature compile |
| L1 | Recorder/model unit, property, and fuzz tests | Canonical lowering, state balance, validation, deterministic snapshots, bounds, command order, and resource ownership pass |
| L2 | Per-canvas Mock contract plus deterministic reference raster | Lifecycle state and invalidation pass headlessly; the required pixel corpus passes at 1x, 1.25x, and 2x |
| L3 | Real native Canvas lifecycle and pixel probes | Initial paint, replacement, expose, resize, DPI, damage, multi-canvas, teardown, and error containment pass on the host backend |
| L4 | Cross-platform screenshots, interaction, and accessibility | GTK, Win32, and Cocoa captures plus keyboard/focus/screen-reader checks satisfy the documented tolerances and semantics |

### L0 API and compile checks

Required checks:

- Compile a recorder-based drawing function once against Mock and every native
  backend without changing its signature.
- Compile default-feature examples and platform-feature examples using the
  canonical commands in `docs/quality/testing-matrix.md`.
- Reject a public API prototype that exposes a borrowed native context in the
  portable tier or permits painting arbitrary standard controls.
- Compile-test kind guards, capability-query examples, typed renderer errors,
  and the compatibility/deprecation path for the legacy public scene fields.
- Keep reference-rasterizer and optional GPU/native-extension dependencies out
  of default builds unless the accepted RFC explicitly changes that policy.

### L1 recorder and model tests

The shared drawing module must cover:

- Every convenience operation lowering to a deterministic canonical command
  sequence. Lines, circles, rectangles, and polygons may lower to paths.
- `with_save` restoring transform and clip after both success and error;
  low-level unbalanced save/restore returning a typed error.
- Non-zero and even-odd fill, affine composition order, intersecting clips,
  stroke width/cap/join/miter/dash behavior, and insertion-order source-over
  composition.
- Rejection of NaN/infinite coordinates, invalid sizes, malformed paths,
  invalid dash arrays, invalid gradient stops, excessive state/clip depth, and
  configured command/path/text/image limits.
- Path and transformed bounds property tests against sampled geometry.
- Deterministic scene equality and snapshot formatting independent of pointer
  addresses, hash iteration order, or native resource IDs.
- Shared scene/resource lifetime: a retained scene keeps referenced images and
  text layouts alive, and resources release after the final scene/handle drops.
- Fuzz targets for command decoding/validation, paths, gradients, nested state,
  image dimensions/stride, and text length. No generated input may panic.

### L2 Mock and reference-renderer tests

Mock must expose state per `WidgetId`, not only a global last-scene value:

- Latest immutable scene and monotonically increasing scene revision.
- Queued full/rectangular invalidations and documented coalescing behavior.
- Configurable viewport and scale-factor fixtures.
- Deterministic image/text resource fixtures and injected submission/replay
  failures.
- Two canvases retaining independent scenes; replacing one does not mutate the
  other.
- Scene replacement, replay-only invalidation, hide/show, remove/recreate,
  queued-event teardown, and viewport/DPI event-order tests.

The headless reference renderer must run a versioned scene corpus at scale
factors `1.0`, `1.25`, and `2.0` covering:

- Opaque and alpha clear/fill/stroke.
- Integer-, half-, and subpixel-aligned geometry.
- Stroke caps, joins, miters, and dash offset/patterns.
- Non-zero versus even-odd self-intersecting paths.
- Nested transforms and rectangular/path clips.
- Linear/radial gradient interpolation and source-over ordering.
- Image crop, scale, nearest/linear sampling, opacity, and repeated reuse.
- Rectangular damage compared with the same crop from a full render.
- Text measurement/drawing consistency, combining marks, bidirectional text,
  and fallback once text layout lands, using a bundled test font.

Use exact RGBA assertions for intentionally integer-aligned opaque fixtures.
Antialiased fixtures must declare a per-channel tolerance and maximum changed-
pixel budget. Fixture scenes, expected images, renderer/version metadata, and
baseline-update instructions are reviewed together.

### L3 native renderer lifecycle tests

The same lifecycle suite runs against GTK, Win32, and Cocoa:

1. The initial retained scene appears after `show`.
2. Replacing the scene schedules repaint without requiring resize or expose.
3. Forced native invalidation and cover/uncover or minimize/restore reproduce
   the same content without calling application drawing code.
4. Continuous resize leaves no stale, blank, or unpainted bands.
5. Moving between available DPI scales emits updated metrics and preserves
   logical geometry and input-coordinate mapping.
6. Partial invalidation changes no pixel outside the damaged area.
7. Multiple canvases retain and repaint independent scenes.
8. Removing a Canvas releases native renderer resources and safely ignores
   stale queued paint/input messages.
9. Device loss, renderer errors, and panics are contained, diagnosed, and do
   not cross native callback boundaries.

Backend targets and required evidence:

| Backend | Intended renderer | Required evidence |
|---|---|---|
| Mock/reference | Per-widget scene state plus selected software rasterizer | Structural revisions/invalidations and deterministic RGBA output |
| GTK4 | Cairo geometry and Pango text | `queue_draw`/draw-callback observation plus captured Canvas pixels |
| Win32 | GDI retained-scene renderer (`B-201`/`PA-101a`; returns `UnsupportedWidget("canvas_image")` for `Image` primitives) | Invalidated `WM_PAINT` replay, captured client pixels, DPI/device-loss coverage |
| Cocoa | Core Graphics geometry and Core Text | Dirty-rect `NSView` replay, captured view pixels, flipped-coordinate/DPI coverage |

Native comparisons use semantic tolerances for antialiasing and platform text.
Every native fixture still checks invariant bounds, clipping, command visibility,
and sampled colors. A scene-map assertion alone cannot satisfy L3.

### L4 visual, interaction, and accessibility checks

CI automates L4 capture on GTK (`ci.yml`) alongside scheduled/manual Web and TUI runs (`screenshots.yml`), while committed baseline captures across all five lanes live under `docs/screenshots/`. Win32 and Cocoa desktop captures are collected on their respective hosts via `scripts/capture_windows_screenshots.ps1` and `scripts/capture_macos_screenshots.sh`; a platform cannot be marked portable from GTK screenshots alone.

- Capture the common corpus on GTK, Win32, and Cocoa at 100%, a fractional scale
  where supported, and 200%.
- Review text shaping/fallback, alpha and gradients, clipping, thin strokes,
  image sampling, focus indication, and resize/DPI transitions.
- Verify pointer hit tests before and after transforms, pan/zoom, capture, resize,
  and DPI changes use the same logical coordinate space as drawing.
- Verify Tab focus, arrow/shortcut behavior provided by the application, visible
  focus, and keyboard alternatives for every interactive semantic child.
- A decorative Canvas has an accessible name/description. An interactive Canvas
  supplies an explicit `CanvasSemantics` tree with stable IDs, roles, labels,
  bounds, focus, actions, hit-testing, updates, and removal; semantics are never
  inferred from paint commands.
- Run an animation smoke for flicker, tearing, input starvation, and repaint
  after uncover. Buffering remains a backend implementation detail.

### Performance and robustness gates

Calibrate numeric budgets on named reference/CI machines before treating them as
release thresholds. The harness must measure:

- Submission and repaint of 10,000 simple primitives.
- Replacement of a 1,000-command scene at 60 Hz for 10 seconds.
- A 1% damage update of a 10,000-command scene.
- One decoded image drawn 1,000 times without re-decoding.
- Continuous resize for 10 seconds.
- Scene clone/allocation count, peak resident memory, invalidation-queue depth,
  event latency, and renderer-resource count before/after teardown.

Architecture gates apply before calibrated timing thresholds: no per-repaint
scene clone, no image re-decode during replay, bounded invalidation queues, no
application callback during OS paint, and no leaked renderer resources.

Robustness cases include oversized scenes/images/text, malformed encoded images,
remove during queued paint/input, hidden/unrealized submission, renderer/device
loss, callback panic containment, and repeat create/show/remove cycles. Failures
must be typed and bounded rather than hangs, aborts, silent output loss, or
unbounded allocation.

### Portable Canvas release gate

The expanded drawing API is portable only when:

1. Its command, coordinate, background, clipping, error, and capability semantics
   are documented without relying on one backend.
2. The same recorder scene is inspectable in Mock and rasterizable headlessly.
3. GTK, Win32, and Cocoa pass the common native lifecycle and scene corpus.
4. Every portable command renders; optional commands fail explicitly when absent.
5. Native captures prove initial paint, replacement, expose, resize, and DPI.
6. Text measurement and drawing use the same layout engine per backend.
7. Image/text/native resources and renderer errors pass lifecycle tests.
8. The wxWidgets migration scenarios and WYSIWYG consumer use only shared APIs.
9. `docs/quality/testing-matrix.md`, screenshot manifests, examples, migration docs, and
   the release checklist contain the resulting evidence.

Current backend status since that initial baseline: GTK4 draws `Rect`/`Line`/`Text` via Cairo and `CanvasSurface` (injecting editor grid dots when no `CanvasSurface` is attached) and rejects `Image` primitives with `GuiError::UnsupportedWidget("canvas_image")`; Win32 replays `Rect`/`Line`/`Text` via GDI `WM_PAINT`, composites `CanvasSurface` via DIB blits, runs CI pixel evidence (`canvas_paint_evidence_captures_show_replace_invalidate_resize`), and likewise rejects `CanvasPrimitive::Image` with `UnsupportedWidget("canvas_image")`; Cocoa replays scenes and `CanvasSurface` via `NativeGuiCanvasView`; and Mock validates scene state and revisions headlessly without OS pixels.

## Safety evidence (RBE-001)

The unsafe surface lives in the native backend lanes, not the shared model, so the
formal tool lanes target it directly: Miri interprets the core + Mock unit tests
(the UB oracle — `cargo miri test --lib`, run in CI as the `safety-miri` job),
AddressSanitizer covers the Win32 and GTK lanes, LeakSanitizer the GTK lane, and
ThreadSanitizer the `UiProxy`/`async_ui` path. `scripts/safety_evidence.sh` defines
every lane (`miri`, `asan-win32`, `asan-gtk`, `lsan-gtk`, `tsan-async`, and `all`,
which runs what the current host can and names what it skips); results, hosts,
commands, and the recorded findings — including that rustc exposes no UBSan mode,
for which Miri is the substitute — live in
[docs/quality/safety-evidence.md](safety-evidence.md).

## Regression checklist

When adding a new shared widget abstraction:

1. Add type to `WidgetKind` and abstraction list.
2. Implement creation/update behavior in each native backend (including event mapping and severity/metadata support when applicable).
3. Add/extend unit tests for builder and manager behaviors.
4. Add functional test scenario that includes the new widget.
5. Add manual smoke test expectations for both platforms.

When adding new event or callback APIs:

1. Add event enum variants to the shared model.
2. Add backend event emission mapping for each native backend.
3. Add `Ui` tests for callback registration and dispatch behavior.
4. Add/extend shared example(s) demonstrating runtime behavior.

When adding a Canvas command, renderer, resource, or capability:

1. Define its coordinate, compositing, validation, failure, and capability
  semantics before backend implementation.
2. Add recorder/model tests and a deterministic reference fixture.
3. Add the same case to GTK, Win32, and Cocoa native conformance probes.
4. Verify Mock per-canvas state, revision, invalidation, and resource lifetime.
5. Add robustness limits and fuzz coverage for new untrusted dimensions/data.
6. Update the migration guide, widget reference, testing matrix, screenshots,
  and capability manifest; never document storage-only behavior as rendering.

## Risk areas and mitigations

- **Risk:** Native APIs differ in parenting/layout semantics.
  - **Mitigation:** Keep abstraction minimal; validate parent-child operations with manual smoke tests.
- **Risk:** Platform dependencies unavailable in CI.
  - **Mitigation:** Core automated tests use mock backend; native checks are documented smoke tests.
- **Risk:** Backend feature-gating drift.
  - **Mitigation:** Keep examples behind matching cfg/feature gates and run platform-specific builds during release checks.
- **Risk:** A backend accepts and stores Canvas commands without presenting them.
  - **Mitigation:** Require native paint-lifecycle observation and captured pixels at L3; Mock/spec assertions alone cannot pass renderer parity.
- **Risk:** Platform antialiasing and text shaping make exact native goldens unstable.
  - **Mitigation:** Use exact deterministic reference pixels with a bundled font, plus bounded native tolerances and semantic layout assertions.
