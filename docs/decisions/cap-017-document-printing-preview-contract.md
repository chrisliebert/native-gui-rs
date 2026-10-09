# CAP-017 contract: document printing and preview

- **Backlog row:** B-170 (CAP-017), lane L3 (cap-contracts-a) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-27 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the wave-5 L3 lane scope (the row's hygiene note asked for a doc-first capability contract;
  the roadmaps belong to other lanes this wave). No API named here exists in `src/` yet unless
  section 2 says it does.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`printing`; summary row at line 103
  and detail row at line 170), `docs/backlog.md` (B-170, B-128, B-160, B-169, B-149, B-158),
  `apps/native-gui-examples/examples/canvas_api_prototype.rs` (`CanvasRecorder`, `CanvasScene`, `CanvasCommand`,
  `CanvasError` - the frozen B-120/DRAW-002 prototype), `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/ui.rs`
  (`app_data_dir`, `backend_name`), `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/async_ui.rs`,
  `docs/decisions/cap-007-tray-taskbar-notifications-contract.md` (house style).

## 1. Problem statement

The wxWidgets `printing` sample demonstrates print setup, preview, and paginated document
printing. The current portable model has **no** printing surface at all. This contract settles
the four families the row names, and the two things the row's entry condition makes
non-negotiable before any backend work:

- **print setup / preview** - a native print-setup dialog (device, pages, orientation, margins)
  and a preview surface that renders pages without sending them to a device;
- **paginated document jobs** - a `PrintJob` that the app drives page-by-page through a
  `draw_document(&mut CanvasRecorder, page)` callback, using the **Canvas print adapters from
  B-128 as the rendering substrate**;
- **output-device capability reporting** - a `PrintCapabilities` report plus a `PrintDevice`
  enumeration so callers can degrade honestly;
- **cancellation** - per-page cooperative cancellation with a deterministic terminal status.

The row's acceptance criteria are explicit: **keep printer dialogs and `StartDoc` lifecycle out
of `CanvasRecorder`**, and a **platform support matrix and cancellation semantics are required**.
The design must therefore settle (a) the exact boundary between the rendering substrate
(`CanvasRecorder`, owned by B-128) and the print service (owned here), (b) what the Mock models
deterministically (a recorded page sequence + job status), and (c) the cancellation contract.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Rendering substrate (reused by print) | `CanvasRecorder` (frozen prototype: `fill_rect`, `stroke_rect`, `fill_ellipse`, `stroke_ellipse`, `fill_path`, `stroke_path`, `draw_image`, `draw_text`, `transform`, `clip_rect`, `save`/`restore`), `CanvasScene`, `CanvasCommand`, `CanvasError`, `Rgba8`, `Point`, `Size`, `Rect`, `Affine`, `Path` | `apps/native-gui-examples/examples/canvas_api_prototype.rs` (B-120/DRAW-002 prototype; **not yet in `src/`** - B-128 lands it) |
| B-128 scope (the print adapters) | B-128 (DRAW-010) names "print/page adapters around scenes without putting printer dialogs or `StartDoc` lifecycle into `CanvasRecorder`" as its own deliverable; B-170 consumes those adapters | `docs/backlog.md` (B-128, line 259) |
| Error contract (reused by print) | `GuiError::{WidgetNotFound, UnsupportedWidget, UnsupportedCapability, Backend, ResourceExhausted}`, `GuiResult<T>` | `crates/native-gui-core/src/error.rs` |
| App bootstrap + backend name | `app::run`, `backend_name()` (`"win32"`/`"gtk"`/`"cocoa"`/`"mock"`) | `crates/native-gui/src/app.rs` |
| Local persistence location (preview cache) | `Ui::app_data_dir()` | `crates/native-gui-core/src/ui.rs` |
| Event vocabulary (precedent) | `UiEvent` (flat enum) | `crates/native-gui-core/src/events.rs` |
| Async readiness substrate (job delivery) | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Capability reporting precedent | `DisplayCapabilities`/`ArtCapabilities` with `none()`/`all()`/`is_supported()`, `GuiError::UnsupportedCapability(String)` identifiers | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/error.rs` |

**Gaps this contract closes (none of these exist):** a print service; a `PrintCapabilities`
report; a `PrintDevice` enumeration; a print-setup dialog; a preview surface; a paginated
`PrintJob`; print cancellation. A grep of `src/` for `print|Print` finds only `eprintln!`/
`println!` (console output) and doc-comment mentions of "print a hint" - **no printing API exists
in `src/` or `apps/native-gui-examples/examples/`**. The `CanvasRecorder` is a frozen prototype in
`apps/native-gui-examples/examples/canvas_api_prototype.rs`; it is **not** in `src/` yet (B-128 lands it).

## 3. Contract vocabulary (proposed - validated at implementation)

Shared vocabulary in a new portable module (proposal: `src/print.rs`, mirroring
`crates/native-gui-core/src/displays.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct PrintCapabilities {           // honest per-backend report; defaults all-false
    pub device_enumeration: bool,        // `print_devices()` returns a real list
    pub setup_dialog: bool,              // a native print-setup dialog is available
    pub preview: bool,                   // a preview surface is available
    pub paginated_jobs: bool,            // `print()` drives a paginated job
    pub cancellation: bool,              // `PrintJobHandle::cancel()` is honored
}

pub struct PrintDevice {
    pub id: u64,
    pub name: String,
    pub is_default: bool,
    /// Bounded paper-size options the device advertises (name + points).
    pub paper_sizes: Vec<PrintPaperSize>,
}

pub struct PrintPaperSize {
    pub name: String,                   // e.g. "A4", "Letter"
    pub width_pts: f64,
    pub height_pts: f64,
}

pub enum PrintOrientation { Portrait, Landscape }

pub struct PrintSetup {
    pub device_id: u64,
    pub paper: PrintPaperSize,
    pub orientation: PrintOrientation,
    pub margins: PrintMargins,
    pub copies: u32,
}

pub struct PrintMargins {
    pub left_pts: f64,
    pub right_pts: f64,
    pub top_pts: f64,
    pub bottom_pts: f64,
}

pub struct PrintJobId(pub u64);

pub enum PrintJobStatus {
    /// The job ran to completion (all pages drawn, all copies sent).
    Completed,
    /// The job was cancelled at a page boundary; pages drawn before the cancel are kept.
    Cancelled,
    /// The job failed (device error, spooler error, draw callback error).
    Failed { reason: String },
}

/// The app's page-drawing callback. The library owns the `CanvasRecorder`;
/// the app draws one page into it. This is the B-128 print adapter boundary.
pub type DrawPageFn = dyn FnMut(usize, &mut CanvasRecorder) -> GuiResult<()>;

/// A handle the app holds to cancel a running job.
pub struct PrintJobHandle {
    // internal: cancellation flag + job id
}
```

**Backend/Ui additions (design level):** `Backend::print_capabilities() -> PrintCapabilities`
(defaults `none()`, like `DisplayCapabilities`), plus a `Ui`-owned service:

- `Ui::print_capabilities() -> PrintCapabilities` - the capability report;
- `Ui::print_devices() -> GuiResult<Vec<PrintDevice>>` - enumerate output devices;
- `Ui::print_setup() -> GuiResult<PrintSetup>` - show the native print-setup dialog and return
  the chosen device + options (a backend without `setup_dialog` returns the default device with
  default options and no dialog - the typed gate is for `print()` itself, not for setup);
- `Ui::print(&PrintSetup, page_count: usize, draw: &mut DrawPageFn) -> GuiResult<PrintJobId>` -
  start a paginated print job; **synchronous** (blocks until the job reaches a terminal status);
  returns the job id; the terminal status is reported via `Ui::print_job_status(job_id)`;
- `Ui::print_job_status(job_id: PrintJobId) -> GuiResult<PrintJobStatus>` - query the terminal
  status of a completed job;
- `Ui::print_preview(&PrintSetup, page_count: usize, draw: &mut DrawPageFn) -> GuiResult<Vec<PreviewPage>>` -
  render all pages to offscreen targets (no device) for the app to display in a window;
- `PrintJobHandle::cancel()` - request cancellation (honored at the next page boundary).

**The `CanvasRecorder` boundary (acceptance-critical):** the `draw` callback receives a
`&mut CanvasRecorder` owned by the print service. The app draws one page into it. The print
service then hands the recorded scene to the backend's print adapter (B-128). **Printer dialogs
and `StartDoc`/`EndDoc`/`StartPage`/`EndPage` lifecycle live in the backend's print adapter,
never in `CanvasRecorder`.** `CanvasRecorder` is a pure recording surface; it knows nothing
about printers, pages, or jobs. This is the row's own wording, made structural.

**Events:** printing is **not** a `UiEvent` family in v0. A job is a synchronous call that
returns a `PrintJobId`; the terminal status is queried via `print_job_status`. There is no
`UiEvent::PrintJobFinished` in v0 (section 9). The preview surface is a `Vec<PreviewPage>` the
app displays in its own window.

**Typed unsupported-capability identifiers** (the `UnsupportedCapability(String)` style used by
`image_fit_none` / `toolbar_vertical`):

| Identifier | Refused operation |
|---|---|
| `print_device_enumeration` | `print_devices()` on a backend without `device_enumeration` |
| `print_setup_dialog` | `print_setup()` on a backend without `setup_dialog` (returns default, no dialog) |
| `print_preview` | `print_preview()` on a backend without `preview` |
| `print_paginated_jobs` | `print()` on a backend without `paginated_jobs` |
| `print_cancellation` | `PrintJobHandle::cancel()` on a backend without `cancellation` |

## 4. Capability specifications

### 4.1 Print setup (acceptance-critical: dialog out of CanvasRecorder)

- **Construction:** `Ui::print_setup() -> GuiResult<PrintSetup>`. On a backend with
  `setup_dialog`, this shows the native print-setup dialog (Win32 `GetPrintDC` + the system
  print dialog, GTK4 `Gtk::PrintOperation::run` in `Action::PrintDialog` mode, Cocoa
  `NSPrintPanel`) and returns the chosen `PrintSetup`. On a backend without `setup_dialog`, it
  returns the default device with default options (A4 portrait, 72 pt margins, 1 copy) and no
  dialog - the caller can still call `print()` with that setup.
- **No dialog in `CanvasRecorder`.** The dialog is a backend concern; `CanvasRecorder` is never
  touched by the setup path. The setup path produces a `PrintSetup` value; the print path
  consumes it.
- **Device enumeration:** `Ui::print_devices()` returns the backend's device list. On a backend
  without `device_enumeration`, it returns `Err(UnsupportedCapability("print_device_enumeration"))`.
  The Mock returns a fixed fixture (one device, "MockPrinter", A4 + Letter).

### 4.2 Paginated document jobs (acceptance-critical: the B-128 boundary)

- **Construction:** `Ui::print(&setup, page_count, draw)`. The call is **synchronous**: it blocks
  until the job reaches a terminal status (`Completed`, `Cancelled`, or `Failed`). The app's
  `draw` callback is called once per page (page index `0..page_count`), once per copy. The
  callback receives a `&mut CanvasRecorder` owned by the print service; the app draws one page
  into it. The print service then hands the recorded scene to the backend's print adapter
  (B-128), which handles `StartDoc`/`StartPage`/`EndPage`/`EndDoc` (or the platform equivalent).
- **The B-128 boundary.** The `CanvasRecorder` is the rendering substrate; the print adapter is
  the backend's concern. `CanvasRecorder` has no knowledge of printers, pages, or jobs. The
  `draw` callback is the app's only touchpoint with the recording surface; the app never calls
  `StartDoc` or `StartPage` itself. This is the row's "keep printer dialogs and `StartDoc`
  lifecycle out of `CanvasRecorder`" rule, made structural.
- **Page count is app-provided.** The app knows how many pages its document has; the library does
  not paginate. If the app's document is shorter than `page_count`, the app's `draw` callback
  should draw blank pages (or the app should pass the correct count). The library does not
  inspect the scene to infer page count.
- **Copies.** `setup.copies` is the number of full passes over `0..page_count`. The `draw`
  callback is called `page_count * copies` times total (page index resets per copy).
- **Error in the draw callback.** If `draw` returns `Err`, the job is `Failed { reason }` and no
  further pages are drawn. The error is the `GuiError` from the callback, stringified.

### 4.3 Preview (acceptance-critical: no device)

- **Construction:** `Ui::print_preview(&setup, page_count, draw) -> GuiResult<Vec<PreviewPage>>`.
  Renders all pages to offscreen RGBA targets (no device, no spooler). The app displays the
  `Vec<PreviewPage>` in its own window (e.g. a `WidgetKind::Image` per page, or a scrollable
  list). The `draw` callback is the same as for `print()`; the only difference is the destination
  (offscreen target vs. print adapter).
- **No device involved.** The preview path never touches a `PrintDevice`; it uses the
  `setup.paper` dimensions to size the offscreen targets. A backend without `preview` refuses
  with `print_preview`.
- **Bounded.** The preview renders all pages up front (no lazy pagination in v0). For very large
  documents, the app should paginate its preview window itself (one page at a time, calling
  `print_preview` with `page_count = 1` per page). The library does not stream.

### 4.4 Cancellation (acceptance-critical: per-page, deterministic)

- **Request:** `PrintJobHandle::cancel()` sets a cancellation flag. The flag is checked **at the
  next page boundary** (before the next `draw` call). The current page, once started, is
  completed; the job then stops and reports `Cancelled`.
- **Deterministic (Mock).** The Mock honors the flag deterministically: if `cancel()` is called
  before page `N`, the Mock draws pages `0..N`, stops, and reports `Cancelled`. The Mock records
  the exact page count drawn so a test can assert the boundary.
- **No mid-page cancel.** Cancellation is cooperative and page-granular. There is no
  mid-page abort (the `draw` callback runs to completion once started). This is the same
  discipline as the B-149 task cancellation (cooperative, at a well-defined boundary).
- **Terminal status.** After a cancel, `print_job_status` returns `Cancelled`. Pages drawn
  before the cancel are kept (the spooler has them); pages after the cancel are not drawn.
  There is no "partial page" state.
- **Backend without cancellation.** A backend without `cancellation` refuses `cancel()` with
  `print_cancellation`; the job runs to completion regardless.

## 5. Per-backend support matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal identifier), `-` = structurally unavailable in v0 (always gated).

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| device enumeration | T (fixture) | T (`EnumPrinters`) | T (`Gtk::PrintOperation`) | T (`NSPrinter`) |
| setup dialog | T (recorded) | T (system print dialog) | T (`Gtk::PrintOperation::run`) | T (`NSPrintPanel`) |
| preview | T (offscreen) | T (offscreen) | T (offscreen) | T (offscreen) |
| paginated jobs | T (recorded) | T (`StartDoc`/`StartPage`) | T (`Gtk::PrintOperation`) | T (`NSPrintOperation`) |
| cancellation | T (deterministic) | T (cooperative) | T (cooperative) | T (cooperative) |

Evidence rules: a `T` becomes "supported" only with the lane evidence required by the test
matrix - Mock tests for every path (including a recorded page sequence + job status), Win32
runtime evidence on the Windows host (a real print to a PDF virtual printer), GTK runtime
evidence under Xvfb in WSL, Cocoa cross-compile evidence here plus runtime evidence on the Mac
lanes (the same split the other Cocoa rows use). Until then, the backend reports the capability
as false and the setter returns the typed identifier.

**The portable baseline is the paginated job + offscreen preview + cooperative cancellation.**
Every backend has those (the `draw` callback is pure Rust, the preview is an offscreen target,
cancellation is a flag). The only backend-divergent capabilities are `device_enumeration` and
`setup_dialog`, which map to the platform's printer API. The Mock records everything
deterministically so app code and tests are portable.

## 6. Honesty rules and error contract

1. **No printer dialogs or `StartDoc` in `CanvasRecorder`.** `CanvasRecorder` is a pure
   recording surface; it has no knowledge of printers, pages, or jobs. The print adapter
   (B-128) owns the `StartDoc`/`StartPage`/`EndPage`/`EndDoc` lifecycle. This is the row's own
   wording, made structural.
2. **No silent approximation.** Every operation either applies exactly, or is refused with the
   identifier from section 3 at call time. `PrintCapabilities` is the single source of truth a
   caller can query before calling.
3. **Mock-first + deterministic fixture.** The Mock implements the full semantic reference first,
   including a recorded page sequence (page index + page count drawn), a job status log, a
   forced-refusal mode for every capability flag, and a fixed device fixture. Native backends may
   then diverge only by honest gating.
4. **Synchronous jobs.** `print()` blocks until the job reaches a terminal status. There is no
   async print job in v0 (the B-149 task system is not extended for print). If adopters need
   async print, it is a follow-up row.
5. **Deterministic teardown.** A completed or cancelled job leaves no state in the `Ui` instance
   beyond the job status log (bounded, like the diagnostics log in CAP-016). A failed job leaves
   no half-sent document (the spooler's `EndDoc` is called even on failure).
6. **Docs parity.** `docs/reference/` gains a printing section and the support matrix once
   implemented; the book chapter on platform services is updated through the book-update skill
   when the implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** new portable module
  (`src/print.rs` proposal) with `PrintCapabilities`/`PrintDevice`/`PrintPaperSize`/
  `PrintOrientation`/`PrintSetup`/`PrintMargins`/`PrintJobId`/`PrintJobStatus`/`DrawPageFn`/
  `PrintJobHandle`/`PreviewPage`; `Backend::print_capabilities()` default `none()`; the `Ui`-owned
  print service (`print_capabilities`, `print_devices`, `print_setup`, `print`,
  `print_job_status`, `print_preview`); the Mock fixture (device list, recorded page sequence,
  job status log, forced-refusal modes) + unit/functional tests for every identifier and the
  cancellation boundary. Exit: `cargo test` green, Mock matrix complete. **Depends on B-128**
  (the `CanvasRecorder` must be in `src/` before the print adapters can be built).
- **Phase 2 - Win32:** `EnumPrinters` device enumeration, the system print dialog,
  `StartDoc`/`StartPage`/`EndPage`/`EndDoc` spooler calls, cooperative cancellation; runtime
  evidence on this host (print to a PDF virtual printer). Exit: Windows lane tests + a real
  print smoke.
- **Phase 3 - GTK4:** `Gtk::PrintOperation` for device enumeration, setup dialog, paginated jobs,
  and preview; cooperative cancellation; WSL/Xvfb evidence.
- **Phase 4 - Cocoa:** `NSPrinter`/`NSPrintPanel` for device enumeration and setup,
  `NSPrintOperation` for paginated jobs and preview; cooperative cancellation; compile-verified
  on the cross lane, runtime evidence queued for the Mac lanes.
- **Phase 5 - examples + docs:** a printing example pair (native + headless) under the
  app-example conventions (the `printing` unblock), `docs/reference/`, README if the surface is
  user-facing, capture needs recorded for the capture lane.
- Each phase may be delivered by the implementation row(s) as they are scheduled; the Mock phase
  is the merge gate for everything after it. **B-128 must land before Phase 2** (the print
  adapters consume the `CanvasRecorder` from `src/`).

## 8. Acceptance criteria (traceable to B-170)

1. **CanvasRecorder boundary:** `CanvasRecorder` has no printer, page, or job API; the
   `StartDoc`/`StartPage`/`EndPage`/`EndDoc` lifecycle is in the backend's print adapter, not in
   `CanvasRecorder`. A grep of `CanvasRecorder` for `StartDoc|StartPage|EndPage|EndDoc|printer`
   finds nothing.
2. **Platform support matrix:** every backend reports `PrintCapabilities` honestly; the Mock
   records a deterministic page sequence + job status; Win32/GTK4/Cocoa implement the matrix in
   section 5 with lane evidence; a backend without a capability refuses with the typed
   identifier.
3. **Cancellation semantics:** `PrintJobHandle::cancel()` is honored at the next page boundary;
   the Mock draws exactly the pages before the cancel and reports `Cancelled`; a backend without
   `cancellation` refuses `cancel()` with `print_cancellation`; there is no mid-page abort.
4. **Preview without a device:** `print_preview` renders all pages to offscreen targets; no
   `PrintDevice` is touched; a backend without `preview` refuses with `print_preview`; the app
   can display the `Vec<PreviewPage>` in its own window.

## 9. Boundaries (explicitly out of scope)

- HTML printing / a print engine - the `html` sample's printing is a separate concern (the audit
  row at line 149 says "help, virtual resources, and printing need separate typed services");
  this contract is for paginated document jobs over the `CanvasRecorder`, not for rendering HTML
  to a printer.
- PDF export / SVG export - those are B-128's vector export targets, not this contract's print
  adapters. The print adapters send a scene to a device; they do not produce a file.
- Print scheduling / a print queue UI - the job is synchronous; there is no background print
  queue. If adopters need async print, it is a follow-up row.
- Duplex / paper-source / tray selection beyond what the native setup dialog exposes - the
  `PrintSetup` carries the dialog's output; the library does not model paper trays.
- Multi-document / batch printing - one `PrintJob` is one document; batch printing is the app's
  loop over `print()` calls.
- A `UiEvent::PrintJobFinished` or any event-loop integration for print - v0 print is a
  synchronous call + a status query; no new `UiEvent` variant.

## 10. Open questions and risks

1. **B-128 dependency is the biggest risk.** The print adapters consume the `CanvasRecorder` from
   `src/`, which B-128 lands. If B-128 slips, this contract's Phase 2+ cannot start. The Mock
   phase (Phase 1) can proceed against the frozen prototype in `apps/native-gui-examples/examples/canvas_api_prototype.rs`
   if B-128 is not yet in `src/`, but the Mock's `CanvasRecorder` must be the same type the
   adapters consume - a type mismatch would break the boundary.
2. **Synchronous `print()` blocks the event loop.** A long print job (many pages, slow spooler)
   blocks the `Ui` event loop. The contract accepts this for v0 (the B-149 task system is not
   extended for print); if adopters report blocking as a problem, the follow-up is an async print
   job that posts `TaskEvent`s through the existing B-149 substrate.
3. **GTK4 `Gtk::PrintOperation` is the least certain backend.** GTK4's print API is
   callback-driven (the app implements `draw_page` on a `PrintOperation` subclass); mapping that
   to the `DrawPageFn` closure is straightforward but the dialog + device enumeration path needs
   verification under Xvfb. If verification fails, the GTK4 flags stay false (typed gate).
4. **Preview page size vs. device size.** The preview uses `setup.paper` dimensions; if the app
   changes the paper size between preview and print, the preview is stale. The contract does not
  track this - it is the app's responsibility to re-preview if the setup changes.
5. **Copies semantics.** `setup.copies` means `page_count * copies` total `draw` calls. Some
   platforms handle copies at the spooler level (one `StartDoc` with a copies count); the
   contract's model is "the app's `draw` is called per page per copy" so the Mock is
   deterministic. A backend that handles copies at the spooler level must still call `draw`
   `page_count * copies` times to keep the Mock and native backends consistent.
