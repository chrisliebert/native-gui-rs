# CAP-016 contract: diagnostics and crash reporting

- **Backlog row:** B-169 (CAP-016), lane L3 (cap-contracts-a) of the 2026-09-25 wave-5 dispatch.
- **Status:** **design contract landed 2026-09-27 - implementation NOT started.** This document is
  the acceptance contract an implementation row must satisfy. It is filed under `docs/decisions/`
  per the wave-5 L3 lane scope (the row's hygiene note asked for a doc-first capability contract;
  the roadmaps belong to other lanes this wave). No API named here exists in `src/` yet unless
  section 2 says it does.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`debugrpt`; summary row at line 102
  and detail row at line 131), `crates/native-gui-core/src/error.rs`, `crates/native-gui/src/app.rs`, `crates/native-gui-core/src/ui.rs` (`app_data_dir`,
  `backend_name`), `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-mock/src/lib.rs`,
  `docs/decisions/cap-007-tray-taskbar-notifications-contract.md` (house style),
  `docs/backlog.md` (B-169, B-160, B-159, B-149, B-158).

## 1. Problem statement

The wxWidgets `debugrpt` sample demonstrates a crash-reporting service: it captures a structured
report when the application panics or crashes, bundles it, and (optionally) uploads it. The
current portable model has **no** diagnostics or crash-reporting surface at all. This contract
settles the five families the row names, and the two things the row's entry condition makes
non-negotiable before any backend work:

- **structured diagnostics capture** - a bounded, typed way for app code to record
  diagnostics (level, category, message, optional structured payload) that can later be folded
  into a report;
- **crash / panic reporting hooks** - a Rust panic hook (and, where a backend honestly has one, a
  native crash handler) that captures a crash into a structured report without re-panicking or
  silently swallowing the original fault;
- **report bundles** - a deterministic, self-describing on-disk bundle (JSON, optionally
  zipped) that a human or a tool can open;
- **privacy redaction** - field-level redaction rules so a report never carries raw memory,
  secrets, or user content by default;
- **an opt-in upload boundary** - the library **never** opens a network connection itself;
  uploading is an explicit, adopter-provided boundary that is off by default.

The row's acceptance criteria are explicit: **security/privacy review is the entry gate; no
telemetry without explicit adopter opt-in and a Mock report fixture.** The design must therefore
settle (a) what the Mock models deterministically (a stable report fixture), (b) the redaction
rules that make a report safe by default, and (c) the exact boundary at which - and only when -
anything leaves the machine.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Error contract (reused by reports) | `GuiError::{WidgetNotFound, InvalidParentChild, UnsupportedWidget, UnsupportedCapability, Backend, ResourceExhausted}`, `GuiResult<T>` | `crates/native-gui-core/src/error.rs` |
| App bootstrap + event loop (hook install point) | `app::run`, `AppFlow`, `backend_name()` (`"win32"`/`"gtk"`/`"cocoa"`/`"mock"`) | `crates/native-gui/src/app.rs` |
| Local persistence location (bundle home) | `Ui::app_data_dir()` (XDG data home / `%APPDATA%` / temp on Mock) | `crates/native-gui-core/src/ui.rs` |
| Event vocabulary (precedent for typed events) | `UiEvent` (flat enum, `MenuItemSelected`, `Task(TaskEvent)`, ...) | `crates/native-gui-core/src/events.rs` |
| Async readiness substrate (report delivery) | `UiProxy`, `TaskEvent`, `Ui::{task_proxy, drain_task_commands}` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Capability reporting precedent | `DisplayCapabilities`/`ArtCapabilities` with `none()`/`all()`/`is_supported()`, `GuiError::UnsupportedCapability(String)` identifiers | `crates/native-gui-core/src/displays.rs`, `crates/native-gui-core/src/artprov.rs`, `crates/native-gui-core/src/error.rs` |
| Mock test-injection precedent | `MockBackend` records injected state (e.g. the property-grid `advanced_engine` record) for deterministic tests | `crates/native-gui-mock/src/lib.rs` |

**Gaps this contract closes (none of these exist):** a diagnostics recorder; a panic/crash hook
that produces a structured report; a report-bundle writer; a redaction policy; an upload
boundary. A grep of `src/` for `panic|diagnostic|crash|telemetry|backtrace|set_hook` finds only
doc-comment mentions of "diagnostics" (stable identifiers used by tests), the `TaskClass::Lossy`
"coalescent telemetry" wording in `crates/native-gui-core/src/async_ui.rs` (a queue-pressure concept, not a reporting
service), and `panic!` calls inside backend test modules - **no diagnostics, crash-reporting,
telemetry, or upload API exists in `src/` or `apps/native-gui-examples/examples/`**.

## 3. Contract vocabulary (proposed - validated at implementation)

Shared vocabulary in a new portable module (proposal: `src/diagnostics.rs`, mirroring
`crates/native-gui-core/src/displays.rs`; the exact module name is an implementation-phase decision):

```rust
pub struct DiagnosticsCapabilities {   // honest per-backend report; defaults all-false
    pub panic_hook: bool,              // Rust panic hook can be installed
    pub native_crash_handler: bool,    // OS-level crash handler (segfault / access violation)
    pub backtrace: bool,               // a backtrace can be captured into a report
    pub system_info: bool,             // OS / arch / backend name can be reported
    pub widget_snapshot: bool,         // a bounded widget-tree snapshot can be attached
}

pub enum DiagnosticsLevel { Trace, Debug, Info, Warn, Error, Fatal }

pub struct DiagnosticRecord {
    pub level: DiagnosticsLevel,
    pub category: String,              // stable lowercase, e.g. "layout", "backend", "task"
    pub message: String,
    pub payload: Option<DiagnosticPayload>,
}

pub enum DiagnosticPayload {
    /// A bounded set of string key/value fields (the only structured payload in v0).
    Fields(Vec<(String, String)>),
    /// A reference to a `GuiError` already produced by the API.
    GuiError(GuiError),
}

pub enum CrashKind {
    /// A caught Rust panic (message + backtrace).
    Panic,
    /// A native fault (segfault / access violation) where the backend can name it.
    Native,
}

pub struct CrashReport {
    pub id: ReportId,
    pub kind: CrashKind,
    pub message: String,
    pub backtrace: Option<String>,     // None when `backtrace` capability is false
    pub system: SystemInfo,
    pub widget_snapshot: Option<WidgetSnapshot>,
    pub diagnostics: Vec<DiagnosticRecord>,   // the captured, redacted log
}

pub struct ReportId(pub u64);

pub struct SystemInfo {
    pub backend: &'static str,         // `backend_name()`: "win32" | "gtk" | "cocoa" | "mock"
    pub os: String,
    pub arch: String,
    pub app: String,                   // the title passed to `app::run`
}

pub struct WidgetSnapshot {
    /// A bounded, depth-first list of (kind, id, label) - never widget contents.
    pub entries: Vec<(String, u64, Option<String>)>,
    pub truncated: bool,               // true when the snapshot hit its bound
}

pub enum RedactionPolicy {
    /// Default: redact every field not on the allowlist; never include raw memory.
    Default,
    /// An explicit field allowlist; everything else is redacted.
    Allowlist(Vec<String>),
}

pub enum UploadPolicy {
    /// Default: the bundle stays on disk; the library never transmits it.
    LocalOnly,
    /// Explicit opt-in: the library hands the bundle to an adopter-provided sink.
    OptIn { sink: UploadSink },
}

/// Adopter-provided; the library calls it, it does not open a socket itself.
pub trait UploadSink: Send + Sync {
    fn upload(&self, bundle_path: &std::path::Path, report: &CrashReport) -> GuiResult<()>;
}
```

**Backend/Ui additions (design level):** `Backend::diagnostics_capabilities() ->
DiagnosticsCapabilities` (defaults `none()`, like `DisplayCapabilities`), plus a `Ui`-owned
service:

- `Ui::diagnostics() -> &Diagnostics` - the `Ui` instance owns exactly one `Diagnostics` service
  (the same single-owner discipline as the CAP-007 tray icon);
- `Diagnostics::install_panic_hook()` - install the Rust panic hook (idempotent; restores the
  previous hook on `Ui` teardown);
- `Diagnostics::record(&DiagnosticRecord)` - append a structured diagnostic to the in-memory log;
- `Diagnostics::set_redaction_policy(RedactionPolicy)` - set the redaction rules (default
  `RedactionPolicy::Default`);
- `Diagnostics::set_upload_policy(UploadPolicy)` - set the upload boundary (default
  `UploadPolicy::LocalOnly`);
- `Diagnostics::build_report(&CrashReport) -> GuiResult<PathBuf>` - redact, serialize, and write
  a bundle under `app_data_dir()`, returning its path;
- `Diagnostics::capture_panic(info: &std::panic::PanicHookInfo) -> CrashReport` - the hook's
  internal path that turns a panic into a `CrashReport`.

**Events:** diagnostics are **not** a `UiEvent` family in v0. A report is a file on disk plus,
when `UploadPolicy::OptIn` is set, a call into the adopter's `UploadSink`. There is no
`UiEvent::ReportReady` in v0 (section 9). The one exception is a `UiEvent`-free, in-process
callback the adopter may register to be told a report was written (section 4.5).

**Typed unsupported-capability identifiers** (the `UnsupportedCapability(String)` style used by
`image_fit_none` / `toolbar_vertical`):

| Identifier | Refused operation |
|---|---|
| `diagnostics_panic_hook` | `install_panic_hook` on a backend without `panic_hook` |
| `diagnostics_native_crash` | requesting a native crash handler without `native_crash_handler` |
| `diagnostics_backtrace` | a report that asks for a backtrace without `backtrace` |
| `diagnostics_widget_snapshot` | a report that asks for a widget snapshot without `widget_snapshot` |

`system_info` is never refused: `backend_name()` and the OS/arch are always available, so the
flag is `true` on every backend (including the Mock).

## 4. Capability specifications

### 4.1 Structured diagnostics capture

- **Construction:** `Diagnostics::record(&DiagnosticRecord)`. App code records diagnostics at
  any point; they accumulate in a bounded in-memory log (a fixed high-water mark, e.g. the most
  recent 1000 records; overflow drops the oldest, never panics).
- **Bounded payload.** `DiagnosticPayload` is either a bounded set of string fields or a
  reference to an existing `GuiError`. There is **no** arbitrary-byte payload and **no**
  `Vec<u8>` field in v0 - this is the structural guarantee that a report cannot carry raw
  memory (section 6, rule 1).
- **Redaction at record time.** Each record is redacted against the active `RedactionPolicy`
  before it is stored, so the in-memory log is already safe; `build_report` re-applies the policy
  as a second pass (defense in depth).
- **No I/O on record.** `record` never writes to disk and never blocks; it is safe to call from
  any thread the app already uses (the log is internally synchronized).

### 4.2 Crash / panic reporting hooks (acceptance-critical: no re-panic, no swallow)

- **Panic hook:** `Diagnostics::install_panic_hook()` installs a Rust panic hook that (1) captures
  the panic message and backtrace into a `CrashReport`, (2) writes the bundle via
  `build_report`, and (3) **restores and invokes the previous hook** so the original panic
  behavior (abort / unwind / default handler) is preserved. The hook must never itself panic, and
  it must never swallow the fault - the process still terminates exactly as it would without the
  hook.
- **Idempotent + teardown.** Installing twice is a no-op (the second call returns the existing
  hook). `Ui` teardown restores the pre-install panic hook so a dropped `Ui` leaves no hook
  behind (the same deterministic-teardown discipline as the CAP-007 tray icon and the B-520
  modal-loop teardown).
- **Native crash handler (capability-gated).** Where a backend honestly has an OS-level handler
  (Win32 `SetUnhandledExceptionFilter`, a Cocoa signal handler, a GTK `g_signal`-level handler),
  `native_crash_handler` is `true` and the backend may capture a `CrashKind::Native` report.
  Where it does not, the flag is `false` and the request is refused with
  `diagnostics_native_crash` - **no** fake native handler. The Rust panic hook is the portable
  baseline; the native handler is an extension.
- **Backtrace honesty.** When `backtrace` is `false`, `CrashReport::backtrace` is `None` and the
  report is still written (the message and system info are enough). A report that *requires* a
  backtrace on a backend without one is refused with `diagnostics_backtrace` (no silent empty
  backtrace).

### 4.3 Report bundles (deterministic, self-describing)

- **Location:** bundles are written under `Ui::app_data_dir()` in a `diagnostics/` subdirectory,
  one file per report, named `<ReportId>-<timestamp>.json` (or `.zip` when the adopter requests
  a zip; the JSON is always the canonical, human-openable form).
- **Schema:** the bundle is a single JSON document with a stable top-level shape:
  `{ "schema": "native-gui/crash-report/1", "report": <CrashReport>, "system": <SystemInfo> }`.
  The `schema` string is the version; a reader that does not know it must not guess.
- **Deterministic (acceptance-critical: the Mock report fixture).** For a fixed `CrashReport`
  input, the Mock produces a **byte-stable** bundle: field order is fixed, timestamps are
  injectable (the Mock takes a fixed clock for tests), and redaction is deterministic. This is the
  "Mock report fixture" the row's entry condition names - a golden file a test can diff against.
- **Bounded size.** A bundle has a hard size cap (e.g. 1 MiB); the widget snapshot and the
  diagnostics log are truncated to fit, and `WidgetSnapshot::truncated` / a top-level
  `"truncated": true` flag record that truncation happened. A bundle that would exceed the cap is
  never silently dropped - it is written truncated and flagged.

### 4.4 Privacy redaction (acceptance-critical: safe by default)

- **Default-deny.** `RedactionPolicy::Default` redacts every payload field whose key is not on a
  small built-in allowlist (e.g. `category`, `level`, `backend`, `os`, `arch`, `app`). Everything
  else - including any field that looks like a path, URL, token, or free-text user content - is
  replaced with the literal `"[redacted]"`.
- **No raw memory, ever.** Because `DiagnosticPayload` has no byte field (section 4.1), a report
  structurally cannot carry a memory dump. This is a type-level guarantee, not a runtime check.
- **Explicit allowlist.** `RedactionPolicy::Allowlist(keys)` lets an adopter name exactly which
  payload keys may pass through; the built-in allowlist is always applied on top. An adopter can
  therefore widen, but never bypass the "no raw memory" rule.
- **Two passes.** Redaction is applied at `record` time and again at `build_report` time, so a
  policy change between the two does not leak an unredacted value into a bundle.

### 4.5 The opt-in upload boundary (acceptance-critical: no telemetry by default)

- **Default is `LocalOnly`.** With the default policy, `build_report` writes the bundle to disk
  and stops. The library opens **no** socket, makes **no** HTTP request, and calls **no**
  external process. There is no telemetry path that is on by default - this is the row's
  "no telemetry without explicit adopter opt-in" rule, made structural.
- **Opt-in is explicit and adopter-owned.** `UploadPolicy::OptIn { sink }` requires the adopter to
  construct and pass an `UploadSink`. When a report is built under `OptIn`, the library calls
  `sink.upload(bundle_path, report)` **after** the bundle is safely on disk. The library's only
  obligation is to hand over the path and the report; the sink is where any network code lives,
  and it is the adopter's code, not the library's.
- **Failure is non-fatal.** If `sink.upload` returns `Err`, the library records the failure as a
  `DiagnosticRecord` (category `"upload"`) and leaves the on-disk bundle intact. A failed upload
  never loses the report and never panics.
- **No built-in sink.** The library ships **no** default `UploadSink` implementation and depends
  on **no** network crate. Adding a reference sink (e.g. to a specific endpoint) is a follow-up
  decision that requires its own security review - it is not part of this contract.

## 5. Per-backend support matrix (targets, not evidence)

`T` = implementation target (capability flag only after verified evidence), `G` = typed gate
(planned refusal identifier), `-` = structurally unavailable in v0 (always gated).

| Capability | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| panic hook | T | T (`std::panic::set_hook`) | T | T |
| native crash handler | T (recorded) | T (`SetUnhandledExceptionFilter`) | G (no baseline handler) | T (signal handler) |
| backtrace | T | T | T | T |
| system info | T | T | T | T |
| widget snapshot | T | T | T | T |
| report bundle (JSON) | T | T | T | T |
| redaction | T | T | T | T |
| upload boundary (LocalOnly) | T | T | T | T |
| upload boundary (OptIn sink) | T | T | T | T |

Evidence rules: a `T` becomes "supported" only with the lane evidence required by the test
matrix - Mock tests for every path (including the golden report fixture), Win32 runtime evidence
on the Windows host, GTK runtime evidence under Xvfb in WSL, Cocoa cross-compile evidence here
plus runtime evidence on the Mac lanes (the same split the other Cocoa rows use). Until then, the
backend reports the capability as false and the setter returns the typed identifier.

**The portable baseline is the Rust panic hook + JSON bundle + redaction + `LocalOnly`.** Every
backend has those (the panic hook is `std`, the bundle is a file, redaction is pure Rust). The
only backend-divergent capability is `native_crash_handler`, which is honestly gated: GTK4 has no
baseline OS-level crash handler, so it is a typed gate there, not a fake.

## 6. Honesty rules and error contract

1. **No raw memory, structurally.** `DiagnosticPayload` has no byte field; a report cannot carry
   a memory dump. This is the strongest privacy guarantee in the contract and it is enforced by
   the type, not by a runtime check.
2. **No telemetry by default.** `UploadPolicy::LocalOnly` is the default; the library opens no
   network connection and ships no sink. Anything that leaves the machine is adopter code behind
   an explicit opt-in.
3. **No silent approximation.** Every operation either applies exactly, or is refused with the
   identifier from section 3 at call time. `DiagnosticsCapabilities` is the single source of truth
   a caller can query before calling.
4. **Mock-first + deterministic fixture.** The Mock implements the full semantic reference first,
   including a golden report bundle (fixed clock, fixed field order) that tests diff against, a
   forced-refusal mode for every capability flag, and an injectable panic for hook tests.
5. **No re-panic, no swallow.** The panic hook captures, writes, and restores the previous hook;
   the process still terminates as it would without the hook. The hook itself never panics.
6. **Deterministic teardown.** `Ui` teardown restores the pre-install panic hook and leaves the
   on-disk bundles in place (they are the adopter's data); no hook survives a dropped `Ui`.
7. **Docs parity.** `docs/reference/` gains a diagnostics section and the support matrix once
   implemented; the book chapter on quality is updated through the book-update skill when the
   implementation lands (not by this design row).

## 7. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock (foundation, no OS code):** new portable module
  (`src/diagnostics.rs` proposal) with `DiagnosticsCapabilities`/`DiagnosticsLevel`/
  `DiagnosticRecord`/`DiagnosticPayload`/`CrashReport`/`CrashKind`/`ReportId`/`SystemInfo`/
  `WidgetSnapshot`/`RedactionPolicy`/`UploadPolicy`/`UploadSink`;
  `Backend::diagnostics_capabilities()` default `none()` (with `system_info` true); the `Ui`-owned
  `Diagnostics` service (`install_panic_hook`, `record`, `set_redaction_policy`,
  `set_upload_policy`, `build_report`, `capture_panic`); the golden Mock report fixture +
  unit/functional tests for every identifier and the redaction two-pass rule. Exit: `cargo test`
  green, Mock matrix complete, golden fixture committed.
- **Phase 2 - Win32:** `std::panic::set_hook` baseline plus `SetUnhandledExceptionFilter` for
  `CrashKind::Native`; runtime evidence on this host. Exit: Windows lane tests + a forced-panic
  smoke.
- **Phase 3 - GTK4:** `std::panic::set_hook` baseline; typed gate for `native_crash_handler`
  (GTK4 has no baseline OS-level handler); WSL/Xvfb evidence.
- **Phase 4 - Cocoa:** `std::panic::set_hook` baseline plus a signal handler for
  `CrashKind::Native`; compile-verified on the cross lane, runtime evidence queued for the Mac
  lanes.
- **Phase 5 - examples + docs:** a diagnostics example pair (native + headless) under the
  app-example conventions (the `debugrpt` unblock), `docs/reference/`, README if the surface is
  user-facing, capture needs recorded for the capture lane.
- Each phase may be delivered by the implementation row(s) as they are scheduled; the Mock phase
  is the merge gate for everything after it.

## 8. Acceptance criteria (traceable to B-169)

1. **Mock report fixture:** the Mock produces a byte-stable golden bundle for a fixed
   `CrashReport` (fixed clock, fixed field order); a test diffs the output against the committed
   fixture. Every capability flag has a forced-refusal mode; Mock tests prove one refusal per
   identifier in section 3.
2. **Panic hook (no re-panic, no swallow):** `install_panic_hook` captures a forced panic into a
   `CrashReport`, writes the bundle, restores the previous hook, and the process still terminates
   as it would without the hook; installing twice is a no-op; `Ui` teardown restores the
   pre-install hook.
3. **Privacy redaction (safe by default):** under `RedactionPolicy::Default`, a payload field not
   on the allowlist is `"[redacted]"` in the bundle; the two-pass rule holds (a policy change
   between `record` and `build_report` leaks nothing); `DiagnosticPayload` has no byte field
   (type-level no-raw-memory guarantee).
4. **Opt-in upload boundary (no telemetry by default):** under `UploadPolicy::LocalOnly` the
   library opens no network connection (the Mock asserts no sink is called); under
   `UploadPolicy::OptIn` the adopter's `UploadSink` is called exactly once with the on-disk path
   and the report; a sink failure is recorded as a `DiagnosticRecord` and leaves the bundle
   intact.

## 9. Boundaries (explicitly out of scope)

- Any built-in network sink or dependency on a network/HTTP crate - the library ships no
  `UploadSink` implementation; a reference sink is a follow-up decision with its own security
  review.
- A `UiEvent::ReportReady` or any event-loop integration for reports - v0 reports are a file on
  disk plus an optional in-process callback; no new `UiEvent` variant.
- Continuous telemetry / metrics streaming / analytics - this is a crash-reporting service, not a
  telemetry pipeline; the `TaskClass::Lossy` "coalescent telemetry" wording in `crates/native-gui-core/src/async_ui.rs`
  is a queue-pressure concept and is not extended here.
- Symbolication / source-mapped backtraces, minidump parsing, and automatic crash-mining - the
  bundle carries the raw backtrace string; interpretation is the adopter's tooling.
- Per-user consent UX (a consent dialog) - consent is the adopter's product decision, expressed by
  choosing `LocalOnly` vs `OptIn`; the library provides no consent UI.
- Rotating/deleting old bundles beyond the size cap - retention is the adopter's responsibility
  over `app_data_dir()/diagnostics/`.

## 10. Open questions and risks

1. **Security/privacy review is the entry gate** (the row's own words). This contract is the
   artifact that review runs against; the implementation row must not start until the review signs
   off on the redaction defaults and the `LocalOnly`-by-default boundary.
2. **Native crash handler coverage is the biggest unknown.** Only Win32 and Cocoa have a credible
   baseline OS-level handler; GTK4 is a typed gate. The contract is shaped so the absence degrades
   to a gate, not to a fake handler.
3. **Panic-hook interaction with the adopter's own hook.** If the adopter installs its own panic
   hook, the library's hook must chain (capture, then call the previous hook), not replace. The
   restore-on-teardown rule makes this safe, but the chaining order is an implementation detail the
   Windows/Mac lanes must verify at runtime.
4. **Bundle size cap vs. useful diagnostics.** The 1 MiB cap is a starting value; the widget
   snapshot and diagnostics log are the two things that grow. The cap is a starting value, not a
   promise - the implementation row may tune it, but the "truncate and flag, never drop" rule is
   fixed.
5. **Zip vs JSON.** v0's canonical form is JSON (human-openable, diff-able, the golden fixture).
   Zip is an optional wrapper for larger bundles; it is not required for the acceptance criteria
   and may be deferred to a follow-up row if the JSON cap is sufficient.
