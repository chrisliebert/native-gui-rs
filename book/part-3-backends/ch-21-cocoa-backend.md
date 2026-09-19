# Chapter 21 — Cocoa: The Road to macOS

The macOS lane is the newest and the least finished, and this chapter treats that as
the engineering fact it is. What exists: the `MacosBackend` skeleton behind the
`cocoa-backend` feature, a requirements document, a detailed design, a test plan, and
a verification workflow that lets contributors on Windows and Linux cross-compile
the lane without a Mac. What does not exist yet: the full parity story — and the
book does not pretend otherwise. Read this chapter as a status report and a
contributor's guide, not a feature tour.

**In this chapter:**

- Where the lane stands, in one table.
- The AppKit mapping the design targets.
- The `cocoa` → `objc2` migration decision.
- How the lane is verified from any host (`macos-verify`).
- The matrix cell: `MATRIX-007`, `B-150`, `B-152`.
- How to contribute without a Mac.

## Status, honestly

| Aspect | State |
|---|---|
| Backend module | `src/backend/macos_cocoa.rs`, gated by `cfg(target_os = "macos")` + `cocoa-backend` |
| Feature | `cocoa-backend = ["dep:cocoa", "dep:objc"]` (migration to `objc2` is planned, see below) |
| Widget coverage | Skeleton first: window creation and the foundational path; per-widget parity tracked lane-by-lane in the roadmap and backlog |
| Evidence level | Compile-verified on macOS CI (`cocoa-macos` cell) and cross-checkable from any host; smoke/screenshot evidence `MATRIX-007` |
| Parity gate membership | **Not yet** part of the Mock + GTK4 + Win32 "done" gate (`CONTRIBUTING.md`); macOS is a separate, actively developed lane |
| Documentation | `docs/macos.md` (requirements, design, test plan, runbook, bounty) |

The repository's convention for this lane is deliberate: **no claims the matrix does
not show.** When this chapter says "AppKit maps a button to `NSButton`," it means the
design targets that mapping and the implementation follows it — not that you should
ship a macOS build next week.

## The AppKit mapping the design targets

The shared vocabulary maps onto AppKit types as you would expect from a
native-controls library — the design documents carry the full table; the shape:

| `WidgetKind` | AppKit target | Notes from the design |
|---|---|---|
| `Window` | `NSWindow` | close notification → `WindowClosed`; resize → `WindowResized` |
| `Button` / `Checkbox` / `RadioButton` | `NSButton` (+ button types) | target/action wired into the event queue |
| `Label` | `NSTextField` (non-editable) | |
| `TextInput` / `TextArea` | `NSTextField` (editable) / `NSTextView` | `NSTextFieldDelegate`/text-view delegate → `TextChanged` |
| `ListView` / `TreeView` | `NSTableView` (+ outline variants) | data source/delegate → selection events |
| `ComboBox` | `NSPopUpButton` | |
| `Slider` / `ProgressBar` | `NSSlider` / `NSProgressIndicator` | |
| `FileChooserDialog` / `AlertDialog` | `NSOpenPanel`/`NSSavePanel`, `NSAlert` | modal sessions bridged to events |

The architectural strategy mirrors the shipped lanes: one `MacosBackend` struct,
per-kind construction in `create_widget`, delegates/target-actions translating into
queued `UiEvent`s, and the shared model untouched. The lane's notable AppKit-specific
obligations, called out in the design: the application must own `NSApplication`
initialization and the run loop (the macOS event model is not a single global
message pump), main-thread affinity is strict (all UI on the main thread — which the
single-UI-thread design already guarantees), and memory semantics follow
Objective-C's reference counting, which the Rust bindings express.

```mermaid
flowchart LR
  NSAPP[NSApplication run loop] --> WIN[NSWindow and NSButton]
  WIN --> TA[target/action wiring]
  WIN --> DEL[delegates: text fields and table views]
  TA --> Q[MacosBackend event queue]
  DEL --> Q
  Q --> UI[UiEvent to application code]
```

*Figure 21.1: The AppKit architecture the design targets — one application run loop, with target/action and delegate callbacks normalized into the backend's event queue (design intent; Cocoa is in development).*

The design is not only on paper: the lane has a working core control set, and the
captures below come from its reviewed screenshot corpus (Chapter 25 covers how that
corpus is produced and audited):

![Button control rendered natively on macOS Cocoa](../../docs/screenshots/macos/widgets/gui_widget_button.png)
![Notepad application running natively on macOS Cocoa](../../docs/screenshots/macos/apps/gui_notepad.png)
*Figure 21.2: The lane's native rendering today: a Button and the Notepad application on macOS Cocoa (in development — documented but not yet GA; macOS capture corpus).*

## The `objc2` migration

The lane's dependencies today are the older `cocoa` and `objc` crates — and the
design documents and backlog track a migration to `objc2`/`objc2-app-kit`, the
modern, safer generation of the Objective-C bindings for Rust. This is a deliberate,
boring, correct choice: `objc2` provides typed message sending, better ownership
semantics, and active maintenance; the migration is scheduled as lane work
(`B-150`/`B-152` family), not smuggled into feature commits.

**What this means for readers: the Cocoa lane is expected to look different in a
year.** If you contribute here, write against the design's abstractions and keep
AppKit calls behind the small surface the backend already owns; the binding
migration should not leak into the shared model, ever.

## Verifying Cocoa from any host

Most contributors (and CI jobs on Linux/Windows) will never run a Mac. The workflow
skill `macos-verify` exists for exactly this, and its core command is a
cross-compile check that only needs the target toolchain:

```bash
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
```

Points to keep straight when you run it:

- **Compile-verification is the floor, not the ceiling.** A green cross-check means
  the lane type-checks against the real macOS SDK bindings; it says nothing about
  runtime behavior. **Compile-verified only** is the phrase the project uses for
  exactly this evidence level, and it appears verbatim in backlog rows for a reason.
- **Deprecation-warning noise is expected** from the older `cocoa`/`objc` crates;
  the migration above is the fix, and CI distinguishes these from genuine warnings.
- **CI cells**: the macOS lane appears in the matrix as `MATRIX-007` (smoke) plus the
  `cocoa-macos` CI job (build, tests, and the deprecation-noise policy). Screenshot
  capture for macOS exists as a script (`capture_macos_screenshots.sh`); its outputs
  enter the same manifest system as the other lanes (Chapter 25).
- **If you do have a Mac**, the on-host counterpart is the *Mac Session Protocol* in
  `docs/macos.md`: gated phases (hygiene → baselines → window close-test → runtime
  smokes → validated captures), separate compile/unit/runtime/screenshot evidence
  tiers, and a privacy sweep on every capture. The lane's history explains the
  strictness: sessions without it produced compile-only "done" claims, unusable
  desktop grabs, and an event-pump defect that left windows unclosable until the
  close-test caught it (B-478/B-479/B-480).

## How to contribute without a Mac

The practical loop, in order:

1. **Pick a lane item.** Search `docs/backlog.md` for `macos`, `cocoa`, `MATRIX-007`,
   `B-150`, `B-152`. The macOS requirements document defines acceptance scope per
   widget; the backlog rows carry status.
2. **Design first.** The lane follows the same doc-first rule as widgets: the
   requirements/design documents are updated before code when the mapping is
   non-obvious.
3. **Implement against the pattern of the shipped lanes.** The Cocoa backend's
   structure intentionally mirrors GTK's (construction match, delegate→queue
   translation) and Win32's (per-kind state ownership), so reviewers can diff
   designs across lanes.
4. **Verify what you can from your host** with `macos-verify`; state the evidence
   level in your PR and in the backlog row. Do not describe a cross-checks-green
   change as "verified on macOS."
5. **Land smoke evidence separately.** Runtime evidence comes from the macOS CI lane
   and its screenshot runs, tracked as `MATRIX-007`; contribute the capture, not a
   promise.

## Why the lane matters to the book

The macOS lane is where the project's honesty discipline is most visible. Three
sentences you will find throughout this book — "Cocoa is in development," "not part
of the Mock + GTK + Win32 gate," "compile-verified only where no host exists" — are
not disclaimers bolted on; they are the project's evidence system working. When you
evaluate this library, this chapter is the one to compare against its README: if a
future release claims full macOS parity, the matrix and screenshot manifest should
show you the evidence, and this chapter should be rewritten to say so.

## Summary

- The Cocoa lane is in development: skeleton backend behind `cocoa-backend`,
  requirements/design/test-plan documents, tracked gaps — and no parity claims.
- The design targets a full AppKit mapping (NSWindow, NSButton, NSTable/TextView,
  NSAlert/NSOpenPanel) with delegate/target-action events normalized into the queue.
- The `cocoa`/`objc` → `objc2`/`objc2-app-kit` migration is scheduled lane work
  (`B-150`/`B-152`), kept out of the shared model.
- Verification from any host uses `macos-verify` cross-compile checks —
  "compile-verified only" is an honest evidence tier, not a euphemism.
- `MATRIX-007` is the macOS evidence cell; screenshots join the common manifest.
- Contributing without a Mac is a supported workflow, with explicit evidence levels
  in PRs and backlog rows.

## Try it

1. Run the cross-target check for the lane from your machine and read the warning
   stream: separate deprecation noise from real warnings and note which is which.
2. Open `docs/macos.md` and find the acceptance criteria for one widget
   of your choice. Then find its backlog row and read the current status.
3. Compare the Cocoa design's event strategy to the GTK chapter's queueing
   discipline. Identify two mechanics that differ (run loop ownership, delegate
   threading) and two that are deliberately identical (queueing, kind-guarded
   setters).

*Sources:* `src/backend/macos_cocoa.rs`, `docs/macos.md`,
`.github/skills/macos-verify/SKILL.md`, `docs/backlog.md` (`MATRIX-007`, B-150,
B-152).

**Next:** [Chapter 22 — Parity, Capabilities, and the Platform Matrix](ch-22-parity-and-capabilities.md) →
