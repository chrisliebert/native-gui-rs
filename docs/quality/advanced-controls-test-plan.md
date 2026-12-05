# Advanced Controls Test Plan

> **Version:** 1.1 | **Date:** 2026-09-28 | **Owner:** advanced-controls program (ADV-003 conformance & test infrastructure) | **Execution record:** section 24

Navigation: [documentation map](../README.md) | [general test plan](test-plan.md) | [platform matrix](testing-matrix.md)

## 1. Purpose and Scope

This plan verifies the portable equivalents of:

- wxPropertyGrid as `PropertyGrid` (capabilities P1-P10).
- wxStyledTextCtrl as `StyledText` (capabilities S1-S18).
- wxWebView as optional `WebView` (capabilities W1-W12).
- wxColourDialog as `ColorDialog` (capabilities C1-C3).
- wxFontDialog as `FontDialog` (capabilities F1-F3).
- wxToolBar as `Toolbar` (capabilities T1-T4).
- Shared advanced-control lifecycle, capabilities, asynchronous operations, policy decisions, batching, conformance, packaging, and release evidence.

The plan covers the Mock, GTK4, Win32, and Cocoa backends. It verifies behavioral equivalence by capability group, not method-for-method compatibility with wxWidgets.

### Implementation state & historical conformance specification

This document originated in September 2026 as the `ADV-003` conformance specification for six control families. Their state in `native-gui` v1.0.0:
- `ColorDialog`, `FontDialog`, and `Toolbar` are implemented, with runtime coverage tracked in [Platform Testing Matrix](testing-matrix.md) and [Widget Reference](../reference/widget-reference.md).
- `PropertyGrid` is implemented behind `--features property-grid` as a composition of native controls (`Ui::create_property_grid`): each property row pairs a `Label` with the native editor for its value type inside titled `GroupBox` categories, so Win32, Cocoa, and GTK render it with their own controls and no new widget kind. Section 7 lists which cases it covers today.
- `StyledText` is implemented behind `--features styled-text` as a native `RichText` control with a shared document model (`Ui::create_styled_text`): lexer styling, undo history, find and replace, line markers and indicators live in `StyledDocument`, and the platform control handles typing, selection, the clipboard and IME. Section 8 lists which cases it covers today.
- `WebView` is implemented behind `--features webview` on the platform engines (`Ui::create_webview`): WebView2 on Windows, `WKWebView` on macOS, and WebKitGTK 6.0 on Linux, hosted inside a native container. Navigation, history, scripts, a page-to-application message bridge and a deny-by-default navigation policy are shared; Section 9 lists which cases it covers today.
- Sections 14, 16, 22, and 23 below specify the target JSON manifest schema, runtime capability snapshot schema, and standalone verification script layout (`docs/quality/manifests/`, `docs/quality/provider-metadata.json`, `scripts/check_capability_manifest.py`, `scripts/verify_runtime_snapshot.py`, `tests/advanced_controls/`) proposed under that specification; those standalone schema files and scripts are not shipped in the current workspace, where verification runs through `cargo test`, `scripts/check_all.py`, and the crate contract suites.

## 2. Result Vocabulary

| Result | Meaning | Release effect |
|---|---|---|
| `pass` | The asserted behavior completed and matched its oracle. | Satisfies the case for the tested backend/version. |
| `fail` | Executable behavior differed from the oracle, crashed, timed out, leaked, or produced an undocumented event. | Blocks the affected capability and any dependent release. |
| `blocked` | Required implementation or agreed fixture does not exist yet. | Does not count as coverage; expected only before the capability's implementation row closes. |
| `skipped` | The case is inapplicable or required local tooling/display is unavailable, with a recorded reason. | Requires another matrix cell or an explicit waiver before GA. |
| `unsupported` | A capability-gated operation returned the documented unsupported result. | Passes only when the portable manifest marks the operation optional on that provider. |
| `ci-only` | The case belongs to a different host OS and must run in CI or on that host. | Requires green CI evidence. |

Rules:

- No silent no-op can pass.
- No `blocked`, unexplained `skipped`, flaky retry-only pass, or undocumented `unsupported` result is allowed in a family GA gate.
- Cancellable requests have a deterministic timeout and default response. Security-sensitive WebView decisions default to deny.
- Each asynchronous result carries the originating `OperationId`; each policy response carries its `DecisionToken` exactly once.

## 3. Entry and Exit Criteria

### Entry criteria for an implementation slice

1. Its capability group is specified in a design document.
2. The public model, error semantics, backend mappings, and events are documented in the widget expansion roadmap.
3. Mock fixtures and oracles are agreed before native code is treated as authoritative.
4. Required provider SDK/runtime versions and licences are pinned or bounded.
5. The owning backlog row is claimed according to the backlog rules.

### Exit criteria for each capability group

- L0 compile checks pass for default features and every applicable optional feature.
- L1 model/unit tests and L2 Mock conformance tests pass.
- GTK4, Win32, and Cocoa produce the same portable events and state transitions.
- Capability-gated differences are reported through the public capability API and tested.
- Error, cancellation, teardown, reentrancy, accessibility, and performance cases for the slice pass.
- Native and Mock examples, API reference, support matrix, and changelog are synchronized.

### Family GA exit criteria

- 100% of the family's portable capability rows below pass on Mock, GTK4, Win32, and Cocoa.
- Zero severity-1 accessibility defects, critical/high security findings, known crashes, or undocumented provider differences remain.
- The family passes a 24-hour native soak on each supported OS when it owns an external engine or long-lived native resource.
- Two external pilots pass for PropertyGrid and StyledText. WebView additionally requires the three-adopter entry evidence.
- Provider version, runtime requirements, deployment instructions, SBOM/licence notices, and upgrade/rollback runbooks are published.

## 4. Test Levels and Suites

The canonical project levels remain unchanged.

| Level | Advanced-control use | Primary oracle |
|---|---|---|
| L0 | Feature combinations compile; examples and public API snippets type-check; unavailable providers fail with documented diagnostics. | Rust compiler and feature-matrix expectations. |
| L1 | Pure models, validation, range handling, serialization, command state, token allocation, capability maps, and fuzz/property tests. | Rust values and invariant checks. |
| L2 | Full workflows on `MockBackend`, including injected user/provider responses and exact event ordering. | Mock state plus emitted event sequence. |
| L3 | Native provider lifecycle, input, focus, modal behavior, rendering, accessibility wiring, runtime availability, and teardown. | Automated native assertions where possible plus scripted smoke checklist. |
| L4 | GTK reference screenshots for visual controls and dialogs; manifest validation. Web content uses deterministic offline fixtures. | Approved image plus manifest and nonblank-region checks. |

Cross-cutting suites supplement, rather than replace, L0-L4:

| Suite | Scope | Gate |
|---|---|---|
| CCT | Cross-backend contract | Same operation sequence produces the same portable state/events on Mock and native providers. |
| A11Y | Accessibility | Keyboard-only completion, correct roles/names/values/states/errors, focus restoration, 200% scale, high contrast. |
| SEC | Security | Web origin/policy/profile boundary tests, parser fuzzing, path traversal, oversized payloads, malicious content, supply-chain review. |
| PERF | Performance | Fixed fixtures, release builds, documented reference hardware, five warm runs plus median/p95; no unexplained >20% accepted-baseline regression. |
| STRESS | Reliability | Repeated create/destroy, cancellation, parent teardown, provider crash/runtime loss, long-duration edit/navigation cycles. |
| COMPAT | Compatibility | Minimum Rust version, provider/runtime version bounds, persisted schema migration, and previous stable public API examples. |

## 5. Platform and Feature Matrix

| Cell | Host | Backend/provider | Required levels | Feature combinations |
|---|---|---|---|---|
| MATRIX-001 | Linux | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-002 | Linux X11 | GTK4 plus Scintilla GTK/WebKitGTK | L0-L4 | `gtk-backend` plus each optional family and aggregate |
| MATRIX-003 | Linux Wayland | GTK4 plus Scintilla GTK/WebKitGTK | L0-L3 | Deferred platform cell; activate before any advanced family GA |
| MATRIX-004 | Windows | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-005 | Windows | Win32 plus Scintilla/WebView2 | L0-L3 | `windows-backend` plus each optional family and aggregate |
| MATRIX-006 | macOS | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-007 | macOS | Cocoa plus Scintilla Cocoa/WKWebView | L0 initially, L1-L3 before family GA | `cocoa-backend` plus each optional family and aggregate |

The independent features are `property-grid`, `styled-text`, and `webview`. ColorDialog, FontDialog, and Toolbar may remain in the native backend features if their doc-first design finds no external dependency. `advanced-controls`, if added, is an aggregate only. Default features remain free of Scintilla and browser dependencies.

Every pairwise family combination compiles in CI. The full Cartesian feature set is unnecessary unless a conflict is discovered; all-families-together is mandatory.

## 6. Shared Infrastructure Cases

| ID | Level/suite | Scenario and oracle | Activation |
|---|---|---|---|
| ADV-CAP-001 | L1/L2 CCT | Query compile-time and runtime capabilities; names, provider versions, required/optional flags, and unavailable reasons are deterministic and serializable. | — |
| ADV-CAP-002 | L0/L2 | Call an optional unsupported operation; receive `GuiError::UnsupportedCapability` with family/operation/provider context and no state mutation. | — |
| ADV-OP-001 | L1/L2 CCT | Start concurrent operations, complete out of order, and prove each terminal event has the correct unique `OperationId`. | — |
| ADV-OP-002 | L2/L3 STRESS | Cancel before start, during work, after completion, and during parent teardown; exactly one terminal result is observable and late callbacks are ignored safely. | — |
| ADV-DEC-001 | L1/L2 CCT/SEC | Accept, deny, duplicate, unknown, and expired `DecisionToken`; exactly one valid response is consumed and timeout uses the documented default. | — |
| ADV-BATCH-001 | L1/L2 CCT | Nested batch/freeze scopes coalesce redraw and intermediate events, preserve final state, and recover after an error or panic boundary. | — |
| ADV-LIFE-001 | L2/L3 STRESS | Create, attach, show, hide, reparent where supported, remove, recreate, and destroy parent first; no callback targets a freed object. | — |
| ADV-THREAD-001 | L1/L3 | Wrong-thread calls return the documented error; approved UI-thread marshalling preserves operation/event order. | — |
| ADV-FEAT-001 | L0 COMPAT | Default, single-family, native-plus-family, pairwise, aggregate, examples, doctests, and MSRV combinations compile as specified. | First family feature |
| ADV-MANIFEST-001 | L1 | Every declared portable capability maps to at least one active test ID per required backend; no stale or duplicate IDs. | — |

## 7. PropertyGrid Cases

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| P1 Typed property model | PG-P1-001..006 | L1/L2 CCT | Round-trip every built-in value type; stable IDs survive update/reorder; incompatible values/editors and numeric overflow are rejected without mutation. |
| P2 Hierarchy/categories | PG-P2-001..004 | L1/L2/L3 | Nested categories/properties expand and collapse; category-free projection preserves values and IDs; cycles, duplicate IDs, and invalid parents fail deterministically. |
| P3 Native editors | PG-P3-001..012 | L2/L3/A11Y | Each built-in editor opens with current value, commits once, cancels without mutation, validates input, restores focus, and exposes the correct accessible role/value/error. |
| P4 Mutation/lookup | PG-P4-001..008 | L1/L2 CCT | Append, insert, remove subtree, clear, get/set, enable, hide, read-only, and ensure-visible maintain model/native parity and reject stale IDs. |
| P5 Validation/events | PG-P5-001..009 | L1/L2/L3 CCT | Changing precedes Changed; veto and timeout roll back; select/activate/expand/collapse order is exact; rejected edits never emit Changed; programmatic path follows its documented event rule. |
| P6 Selection | PG-P6-001..005 | L2/L3/A11Y | Single/multi selection, Ctrl/Shift keyboard ranges, programmatic focus, filtered/hidden selection, and removal of selected items preserve a valid stable-ID set. |
| P7 Columns/splitters | PG-P7-001..005 | L2/L3/L4 | Two-plus columns, splitter resize and persisted restore, label editing, narrow/200%-scale layout, and column read-only state behave without clipping or overlap. |
| P8 Sort/filter/batch | PG-P8-001..007 | L1/L2/L3/PERF | Categorized/alphabetic/custom order and filtering preserve IDs/edits; nested batch emits one final update; no focus loss or hidden invalid editor remains. |
| P9 Extensibility/appearance | PG-P9-001..006 | L1/L2/L3/L4 | Custom codec/editor registration, attributes, swatches/images, theme changes, unsupported editor fallback, and extension teardown are deterministic and panic-free. |
| P10 Production quality | PG-P10-001..008 | L2-L4/A11Y/PERF/STRESS/COMPAT | 10,000-property fixture, state serialization, diagnostics, accessibility, repeated rebuild, schema migration, examples, and WYSIWYG migration pass on every backend. |

### Current PropertyGrid coverage

The shipped grid covers part of this specification. Unit tests live in `crates/native-gui-core/src/property_grid.rs`; the cross-backend contract is `crates/native-gui/tests/property_grid_native.rs`, which runs the same assertions on Mock and on the host's native backend (GTK under Xvfb, Win32, or Cocoa) and can save a window capture.

| Capability | State | Evidence |
|---|---|---|
| P1 Typed property model | Covered | Every built-in value type maps to an editor and round-trips through `format_property_value` / `parse_property_text`; unparsable text emits `PropertyEditRejected` and leaves the model unchanged. |
| P2 Hierarchy/categories | Partial | Categories render as titled frames, nested categories indent, and the category-free projection keeps IDs and values. Expand and collapse are programmatic (`set_property_expanded`); there is no user-facing disclosure toggle yet. |
| P3 Native editors | Partial | Text, number, path, and aggregate values use `TextInput` (commit on Enter or focus loss, Escape restores); booleans use `Checkbox`, enums `ComboBox`, flags `MultiSelect`, dates `DatePicker`, colors a `ColorDialog` button. Read-only rows are disabled. Custom editors are not supported. |
| P4 Mutation/lookup | Partial | `update_property_grid` refreshes editors in place and rebuilds rows when the shape changes; stale IDs fail with `PropertyError`. |
| P5 Validation/events | Covered | `PropertyChanging` precedes `PropertyChanged` when veto is on; `resolve_property_change` accepts or rolls back; rejected edits never emit `PropertyChanged`; programmatic writes are silent. |
| P6 Selection | Partial | Single selection through `select_property` and editor focus (`PropertySelected`). Multi-selection is not supported. |
| P7 Columns/splitters | Partial | Two columns with a configurable label width (`set_property_grid_label_width`); no draggable splitter. |
| P8 Sort/filter/batch | Partial | Categorized and category-free views in model order; batch edits go through one `update_property_grid` call. No sorting or filtering. |
| P9, P10 | Not covered | No custom codecs or editors, no virtualization (every row is a native control), no state serialization. |

Initial performance targets to ratify on the first reference run: populate 10,000 simple properties in at most 1,000 ms, commit a visible edit at p95 at most 50 ms, and avoid work proportional to 10,000 for a single visible-row edit. Accepted baselines then carry the no-regression gate.

## 8. StyledText Cases

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| S1 Document editing | ST-S1-001..010 | L1/L2 CCT/FUZZ | UTF-8 set/get/append/insert/delete/replace, empty/end ranges, embedded NUL policy, invalid boundaries, read-only behavior, and large edits match the reference document. |
| S2 Caret/selection | ST-S2-001..009 | L1-L3/A11Y | Position-line-column conversion across ASCII/combining/non-BMP text, selection direction, selected text, goto, point mapping capability, and ensure-visible are consistent. |
| S3 Undo/save points | ST-S3-001..008 | L1-L3 CCT | Undo/redo, nested grouping, coalescing, save-point dirty transitions, redo truncation, no-op edits, and programmatic/user edits follow one documented history policy. |
| S4 Search/replace | ST-S4-001..010 | L1/L2 FUZZ | Forward/backward, case, whole-word, regex, Unicode, zero-length match, capture replacement, target range, not-found, and invalid regex behavior are bounded and deterministic. |
| S5 Clipboard/commands | ST-S5-001..008 | L2/L3/A11Y | Cut/copy/paste/select-all, line copy policy, disabled/read-only states, custom keymaps, collisions, command execution, and platform clipboard Unicode round-trip pass. |
| S6 EOL/tabs/indentation | ST-S6-001..008 | L1-L3/L4 | LF/CRLF conversion, mixed input, visible EOL/whitespace, tabs versus spaces, width, indent/dedent, guides, and paste conversion preserve text and view state. |
| S7 View control | ST-S7-001..008 | L2-L4/PERF | Wrap modes, scroll-to/caret visibility, zoom bounds, long-line edge, caret-line highlight, 200% scale, resize, and read-only presentation produce stable geometry. |
| S8 Style definitions | ST-S8-001..009 | L1-L4 CCT | Named style allocation, foreground/background/font/weight/italic/underline, reset/inheritance, style spans, overlap, selection/caret colors, and invalid style IDs behave consistently. |
| S9 Lexing | ST-S9-001..009 | L1-L3/PERF | Plain, Rust, JSON, and Markdown lexers; keyword sets; properties; incremental colorization; edit invalidation; style-needed ranges; unknown lexer; and provider version pass. |
| S10 Core events | ST-S10-001..010 | L2/L3 CCT | Modified ranges/text, before/after ordering, selection/caret/UI updates, save-point transitions, focus, errors, event masks, batching, and teardown callbacks match the event contract. |
| S11 Margins/markers | ST-S11-001..009 | L1-L4/A11Y | Line-number/symbol margins, width/type, click, marker define/add/delete/query/navigation, line shifts after edits, breakpoint scenario, and accessible activation pass. |
| S12 Indicators/annotations | ST-S12-001..009 | L1-L4 | Indicator style/value/range overlap/clear/hit-test and line/EOL annotation text/style/visibility/clear track document edits and invalid ranges safely. |
| S13 Folding | ST-S13-001..009 | L1-L4/A11Y | Fold levels/parents/children, toggle/all, automatic fold, hidden-line mapping, ensure-visible, edit invalidation, keyboard operation, and persisted expansion pass. |
| S14 Completion/lists | ST-S14-001..010 | L2-L4/A11Y | Show/cancel/complete, typed prefix, filtering/case/order, separators, choose-single, fill-up/stop characters, icon capability, selected event, and focus restoration pass. |
| S15 Call tips/hotspots | ST-S15-001..008 | L2-L4/A11Y | Show/cancel/position/highlight/colors, above/below capability, backspace cancellation, hotspot hover/activation, and keyboard access pass without stealing editor input. |
| S16 Advanced selection | ST-S16-001..010 | L1-L4/A11Y | Multiple carets, add/drop/rotate/main selection, multi-typing/paste, rectangular selection, virtual space, undo grouping, clipboard, IME, and accessibility fallback preserve document integrity. |
| S17 Shared documents/large files | ST-S17-001..009 | L1-L3/PERF/STRESS | Two views share edits/markers/folds, independent view state, reference lifetime, background load/cancel/error, parent teardown, 5 MiB file, and bounded memory pass. |
| S18 Production quality | ST-S18-001..010 | L0-L4/A11Y/PERF/STRESS/COMPAT | IME composition, Unicode corpus, screen reader, print/export capability, provider/runtime diagnostics, crash recovery, 24-hour soak, examples, upgrade, and migration guide pass. |

Fixed performance fixture: UTF-8 source corpus of at least 5 MiB and 200,000 logical lines with long lines, mixed EOLs, combining marks, emoji, CJK, and foldable syntax. Initial targets to ratify: load at most 2 seconds, visible edit-to-paint p95 at most 50 ms, incremental style request p95 at most 100 ms, and resident memory at most 10 times UTF-8 input size excluding the shared provider binary.

### Current StyledText coverage

The shipped editor covers part of this specification. Unit tests live in `crates/native-gui-core/src/styled_text.rs`; the cross-backend contract is `crates/native-gui/tests/styled_text_native.rs`, which runs the same assertions on Mock and on the host's native backend (GTK under Xvfb, Win32, or Cocoa) and can save a window capture.

| Capability | State | Evidence |
|---|---|---|
| S1 Document editing | Covered | Insert, delete, replace, append, set and load with character positions; NUL and out-of-range edits are rejected; read-only documents refuse edits and revert typing in the control. |
| S2 Caret/selection | Partial | Line/column conversion, caret query, go to line, and the selection through `Ui::text_selection`. No point mapping or ensure-visible API. |
| S3 Undo/save points | Covered | Undo and redo, nested groups, keystroke coalescing that breaks at word starts, redo truncation, and save-point dirty transitions; native typing and API edits share one history. The platform's own undo shortcut stays with the native control and arrives as a user edit. |
| S4 Search/replace | Partial | Forward and backward find with case and whole-word options, wrapping find from the selection, and replace-all as one undo step. No regular expressions. |
| S5 Clipboard/commands | Platform | Cut, copy, paste and select-all are the native control's own commands. No custom keymap. |
| S6 EOL/tabs/indentation | Partial | CRLF and CR normalize to LF on load, insert and paste; indent and dedent of line ranges with a configurable unit. No visible whitespace or indent guides. |
| S7 View control | Not covered | Wrapping, zoom and scrolling follow the native control's defaults. |
| S8 Style definitions | Covered | Named style table with foreground, background, bold, italic, underline and strikethrough; the application's definitions win over a lexer's suggestions. |
| S9 Lexing | Partial | Plain, Rust and JSON lexers and a `StyledTextLexer` trait for custom ones; the whole document is restyled after each edit and only changed runs are pushed. No Markdown lexer and no incremental lexing. |
| S10 Core events | Partial | `StyledTextModified` (position, deleted, inserted) and `StyledTextSavePointChanged`; programmatic changes are silent. No before-change event or event masks. |
| S11 Margins/markers | Partial | Line markers shade a line's background, move with edits, and support next/previous queries. No margins or line numbers. |
| S12 Indicators/annotations | Partial | Range indicators layer a style, track edits, disappear with their text, and support hit-testing. No line annotations. |
| S13-S17 | Not covered | Folding, completion lists, call tips, multiple selections and shared documents. |
| S18 Production quality | Partial | IME, accessibility and Unicode input come from the native control; no performance baseline yet. |

## 9. WebView Cases

All network-independent CI cases use a repository-owned local HTTP fixture bound to loopback on an ephemeral port. External internet access is forbidden in required tests.

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| W1 Lifecycle/capabilities | WV-W1-001..009 | L0-L3 CCT/STRESS | Runtime present/missing, async created/failed, calls before ready, provider/version/profile report, parent teardown during init, recreate, and concurrent views produce one terminal result each. |
| W2 Navigation/content | WV-W2-001..010 | L2/L3 | Load HTTP/file policy, set HTML/base URL, relative assets, redirect, reload, stop, URL/title/busy transitions, malformed URL, and offline error match the state machine. |
| W3 Policy/errors | WV-W3-001..012 | L2/L3 SEC/CCT | Main/subframe navigation allow/deny/timeout, loaded/error, new window, close, fullscreen, permission, download, user cancellation, duplicate response, and teardown default securely. |
| W4 History | WV-W4-001..008 | L2/L3 CCT | Back/forward state and navigation, redirect entries, reload behavior, history list/load/clear/disable capability, and new navigation after Back behave or explicitly report unsupported. |
| W5 Page interaction | WV-W5-001..010 | L2-L4/A11Y | Find count/next/reset/case/whole-word, zoom bounds, selected text/source capability, select/clear/delete, clipboard, context-menu state, and keyboard/screen-reader interaction pass. |
| W6 Async scripts | WV-W6-001..012 | L2/L3 SEC/STRESS | Primitive/JSON result, exception, syntax error, timeout, cancellation, out-of-order completion, navigation during script, teardown, oversized result, non-finite values, and reentrant callback are bounded. |
| W7 Messaging/user scripts | WV-W7-001..012 | L2/L3 SEC | Add/remove handlers, allowed/denied origins, frame origin, spoof attempt, string/JSON payload, size limit, flood/backpressure, document start/end injection, removal, navigation, and teardown pass. |
| W8 Local content | WV-W8-001..012 | L1-L3 SEC/FUZZ | Scheme or virtual host, MIME/charset/status/headers, relative resources, streaming, missing route, encoded traversal, path normalization, range request capability, cancellation, large response, and concurrent requests pass. |
| W9 Security/profiles | WV-W9-001..014 | L1-L3 SEC/COMPAT | Ephemeral/persistent isolation, explicit data directory, cookie/cache/local storage separation, user agent, proxy timing capability, clear-data completion, TLS error policy, permissions deny, profile reuse, and cleanup pass. |
| W10 Browser controls | WV-W10-001..009 | L2/L3 | DevTools enable/show capability, accelerator keys, context menu, editable capability, undo/redo state, source/text queries, diagnostics, and unsupported behavior are explicit. |
| W11 Print/PDF | WV-W11-001..008 | L2/L3 | Print UI invocation, PDF start/result correlation, output validity (`%PDF-` and nonzero pages), cancellation/error, settings capability, concurrent export, teardown, and unwritable path pass. |
| W12 Production quality | WV-W12-001..012 | L0-L4/A11Y/SEC/PERF/STRESS/COMPAT | Runtime loss/crash report, accessibility, offline determinism, data-clear result, documentation/OAuth examples, 24-hour soak, provider upgrade/rollback, deployment, SBOM, screenshot, and support matrix pass. |

Initial local-fixture targets to ratify: created-to-ready p95 at most 3 seconds, local simple-page load p95 at most 2 seconds after provider warm-up, script and host-message round-trip p95 at most 100 ms for a 1 KiB payload, and no unbounded queue growth during a 10,000-message flood test.

### Current WebView coverage

The shipped WebView covers part of this specification. Unit tests live in `crates/native-gui-core/src/webview.rs`; the cross-backend contract is `crates/native-gui/tests/webview_native.rs`, which runs the same assertions on Mock and on the host's engine (WebKitGTK under Xvfb, WebView2, or `WKWebView`) and reports the engine and version it ran against. The contract loads `data:` URLs and inline HTML only, so it needs no network; a refused loopback port stands in for an offline server.

| Capability | State | Evidence |
|---|---|---|
| W1 Lifecycle/capabilities | Partial | `webview_engine` reports the engine name and version; a missing WebView2 Runtime returns `RuntimeUnavailable` with install guidance; WebView2 calls made before the engine is ready are queued in order; removing the host closes the view. No profile report or recreate-after-crash test. |
| W2 Navigation/content | Partial | URL and HTML loads with a base URL, reload, stop, URL, title and loading state, URL validation, and load failure with the engine's message. No redirect, relative-asset or file-URL cases. |
| W3 Policy/errors | Partial | Page-started navigations are checked against URL prefixes and refused with `WebViewNavigationBlocked`; new-window requests are always refused; permission requests are denied. No download, fullscreen or close-request handling. |
| W4 History | Covered | Back and forward state and commands across two loads, with no policy check on history moves. On WebKitGTK an inline HTML document is not a history entry. |
| W5 Page interaction | Not covered | No find, zoom, selection or clipboard API. |
| W6 Async scripts | Partial | Results return as JSON, exceptions as text, matched to the call by `OperationId`. No timeout, cancellation or size limit. |
| W7 Messaging/user scripts | Partial | `window.nativeGui` is injected at document start in the top frame; page-to-application and application-to-page messages; subframe messages are ignored. No per-origin allow list or flood control. |
| W8 Local content | Partial | Inline HTML served at an application-chosen base URL (WebView2 answers it through a resource handler). No custom scheme or virtual host mapping. |
| W9 Security/profiles | Partial | Custom user agent; WebView2 keeps its data folder under the per-user local application data directory. No ephemeral or separate profiles and no clear-data API. |
| W10 Browser controls | Partial | Developer tools can be turned on. No API to open them or to change accelerators or the context menu. |
| W11 Print/PDF | Not covered | |
| W12 Production quality | Partial | Content-process termination is reported as `WebViewEngineFailed`; gallery screenshots on all three desktop lanes. No soak, accessibility audit or deployment guide. |

## 10. ColorDialog Cases

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| C1 Color data/palette | CD-C1-001..007 | L1/L2 CCT/COMPAT | Default/current RGBA value, black and transparent edge cases, exactly 16 custom slots, invalid index, unset entries, serialization round-trip, and migration preserve values. |
| C2 Alpha/full-mode capabilities | CD-C2-001..006 | L1-L3/L4 | Alpha enabled/disabled, provider support query, full/basic preference, unsupported behavior, 200% scale, and persisted preference are explicit and visually usable. |
| C3 Preview/accept/cancel | CD-C3-001..009 | L2-L4 CCT/A11Y/STRESS | Parent modality, accepted result, cancellation with no committed value, live preview where supported, preview rollback, one terminal event, parent teardown, keyboard flow, and repeated open/close pass. |

Win32's native chooser limitations for alpha/live preview are valid `unsupported` outcomes only if reported before showing the dialog. Mock must inject preview, accept, cancel, and provider-error responses deterministically.

## 11. FontDialog Cases

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| F1 Font descriptor | FD-F1-001..009 | L1/L2 CCT/COMPAT | Family, generic fallback, style, weight, stretch capability, point size, underline, strikeout, foreground color, serialization, and missing-font fallback round-trip. |
| F2 Effects/range/restrictions | FD-F2-001..008 | L1-L3 | Effects on/off, min/max and invalid range, scalable/fixed-pitch filters, symbol-font policy, Help capability, unsupported restrictions, and preference persistence are explicit. |
| F3 Accept/cancel/help | FD-F3-001..009 | L2-L4 CCT/A11Y/STRESS | Initial font, accepted chosen font/color/effects, cancel preserving initial state, one terminal event, Help where supported, parent modality/teardown, keyboard flow, installed-font variance, and repeated open/close pass. |

Tests must not assume a specific font is installed outside a small per-platform fixture/allowlist. Mock uses synthetic fonts so all descriptor branches remain deterministic.

## 12. Toolbar Cases

| Capability | Test IDs | Level/suite | Required scenarios and pass gate |
|---|---|---|---|
| T1 Model/layout | TB-T1-001..009 | L1-L4 CCT/A11Y | Stable `ToolId`, horizontal/vertical orientation, supported edge placement, icon/text modes, margins/packing, high-DPI image selection, resize, overflow behavior, and accessible toolbar/name/order pass. |
| T2 Lifecycle/state | TB-T2-001..012 | L1-L3 CCT/STRESS | Add/insert/find/order/count, realize/batch, remove/reinsert/delete/clear, enable/disable, check toggle, consecutive radio exclusivity/default, programmatic state without activation, and stale ID errors pass. |
| T3 Controls/dropdowns/events | TB-T3-001..012 | L2-L4 CCT/A11Y | Embedded controls, separators, stretch spaces, dropdown menu ownership, activate/check/radio/dropdown events, menu-command interoperability, hover/right-click capabilities, tooltips/long help, keyboard traversal, and focus restoration pass. |
| T4 Production/adoption | TB-T4-001..008 | L0-L4/PERF/STRESS/COMPAT | GTK4 native-control composition, Win32 toolbar control, Cocoa toolbar, dynamic updates, theme/DPI changes, repeated teardown, native/Mock examples, and migration of file manager/DataGrid/WYSIWYG toolbars pass. |

GTK4 has no `GtkToolbar`; a composition of GTK native controls is conforming if it passes the same model, event, accessibility, and layout cases. Provider-specific hover/right-click/dropdown behavior remains capability-gated; activation, enabled/check/radio state, help, separators, layout, and embedded controls are required.

## 13. Cross-Cutting Fixtures and Oracles

### Required fixtures

- `property_grid_10k.json`: deterministic nested categories, all built-in values, disabled/read-only/hidden items, invalid candidates, and stable IDs.
- `styled_text_unicode.txt`: mixed EOL, tabs, combining marks, bidi samples, emoji, CJK, NUL-policy case, long lines, and invalid range corpus.
- `styled_text_200k.rs`: generated deterministic 5 MiB/200,000-line foldable source fixture; store a generator and digest instead of a large checked-in file.
- `web/`: offline HTML/CSS/JS, nested frames, redirects, downloads, popups, permission requests, malformed content, large payloads, and print/PDF pages served by the local test server.
- `dialog_choices.json`: deterministic color palettes, RGBA edge values, synthetic Mock font catalogue, options, preview sequences, accept/cancel/errors.
- `toolbar_model.json`: every tool kind, duplicate/stale ID errors, image variants, embedded controls, separators, stretch spaces, dropdowns, and dynamic mutations.

### Oracle precedence

1. Shared Rust model and documented portable contract.
2. Mock event/state trace generated from that contract.
3. Native provider trace normalized to portable fields.
4. Screenshots and manual observations for visual behavior only.

Native behavior never overrides the portable contract silently. If all native providers disagree with the model, revise the doc and tests through an explicit API decision.

### Determinism controls

- Freeze locale, time zone, scale factor, theme, fixture fonts, random seeds, and local-server responses where the provider permits.
- Never require internet access or third-party pages.
- Normalize provider-specific error text to typed categories while retaining raw diagnostics as optional fields.
- Use virtual/model time for Mock timeouts. Native timeout tests use generous bounded deadlines and record elapsed time.
- Quarantine is temporary, owned, and expires within 14 days; it cannot satisfy a release gate.

## 14. Versioned Capability Manifest Specification

### 14.1 Architecture and Purpose

Advanced controls introduce complex, multi-provider surfaces where different operating systems and engine backends (e.g., Scintilla, WebView2, WebKitGTK, WKWebView, native Win32/GTK4 controls) have nuanced capability distributions. To prevent silent regressions, undocumented no-ops, or drifting API contracts across platforms, native-gui mandates **versioned capability manifests**.

The capability manifest is a machine-readable, canonical contract stored under `docs/quality/manifests/` (e.g. `advanced_capabilities.v1.json`) that catalogs every discrete capability across all advanced families:
- Shared Advanced Substrate (`ADV-CAP`, `ADV-OP`, `ADV-DEC`, `ADV-BATCH`, `ADV-LIFE`, `ADV-THREAD`, `ADV-FEAT`, `ADV-MANIFEST`)
- PropertyGrid (`P1` through `P10`)
- StyledText (`S1` through `S18`)
- WebView (`W1` through `W12`)
- ColorDialog (`C1` through `C3`)
- FontDialog (`F1` through `F3`)
- Toolbar (`T1` through `T4`)

### 14.2 Canonical JSON Schema (`capability_manifest.v1.schema.json`)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "NativeGuiAdvancedCapabilityManifest",
  "type": "object",
  "required": [
    "schema_version",
    "manifest_version",
    "generated_date",
    "families"
  ],
  "properties": {
    "schema_version": {
      "type": "string",
      "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+$"
    },
    "manifest_version": {
      "type": "string",
      "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+$"
    },
    "generated_date": {
      "type": "string",
      "format": "date"
    },
    "families": {
      "type": "object",
      "additionalProperties": {
        "type": "object",
        "required": [
          "family_name",
          "cargo_feature",
          "groups"
        ],
        "properties": {
          "family_name": { "type": "string" },
          "cargo_feature": { "type": "string" },
          "groups": {
            "type": "array",
            "items": {
              "type": "object",
              "required": [
                "group_id",
                "group_name",
                "capabilities"
              ],
              "properties": {
                "group_id": { "type": "string" },
                "group_name": { "type": "string" },
                "capabilities": {
                  "type": "array",
                  "items": {
                    "type": "object",
                    "required": [
                      "capability_id",
                      "title",
                      "tier",
                      "required_backends",
                      "operation_type",
                      "test_ids",
                      "min_test_level",
                      "status"
                    ],
                    "properties": {
                      "capability_id": { "type": "string" },
                      "title": { "type": "string" },
                      "description": { "type": "string" },
                      "tier": {
                        "type": "string",
                        "enum": ["portable", "capability_gated", "native_extension"]
                      },
                      "required_backends": {
                        "type": "array",
                        "items": {
                          "type": "string",
                          "enum": ["mock", "gtk4", "win32", "cocoa"]
                        }
                      },
                      "unsupported_identifier": { "type": "string" },
                      "operation_type": {
                        "type": "string",
                        "enum": ["synchronous", "asynchronous", "policy_decision", "batch"]
                      },
                      "test_ids": {
                        "type": "array",
                        "items": { "type": "string" }
                      },
                      "min_test_level": {
                        "type": "string",
                        "enum": ["L0", "L1", "L2", "L3", "L4"]
                      },
                      "status": {
                        "type": "string",
                        "enum": ["planned", "active", "blocked", "deprecated"]
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}
```

### 14.3 Concrete Manifest Definition Example

```json
{
  "schema_version": "1.0.0",
  "manifest_version": "1.0.0",
  "generated_date": "2026-09-28",
  "families": {
    "property_grid": {
      "family_name": "PropertyGrid",
      "cargo_feature": "property-grid",
      "groups": [
        {
          "group_id": "P1",
          "group_name": "Typed property model",
          "capabilities": [
            {
              "capability_id": "PG-P1-001",
              "title": "Primitive and compound property value round-tripping",
              "description": "Round-trips all built-in types (text, bool, i64, u64, f64, enum, flags, color, date, path, aggregate) through PropertyValue invariants.",
              "tier": "portable",
              "required_backends": ["mock", "gtk4", "win32", "cocoa"],
              "unsupported_identifier": "",
              "operation_type": "synchronous",
              "test_ids": ["pg_p1_001_primitive_roundtrip", "pg_p1_002_compound_roundtrip"],
              "min_test_level": "L1",
              "status": "active"
            },
            {
              "capability_id": "PG-P1-002",
              "title": "Stable property identity preservation",
              "description": "PropertyId remains immutable across sorting, filtering, projection changes, and category expansion/collapse.",
              "tier": "portable",
              "required_backends": ["mock", "gtk4", "win32", "cocoa"],
              "unsupported_identifier": "",
              "operation_type": "synchronous",
              "test_ids": ["pg_p1_003_stable_ids_under_mutation"],
              "min_test_level": "L1",
              "status": "active"
            }
          ]
        },
        {
          "group_id": "P8",
          "group_name": "Sort, filter, and batch operations",
          "capabilities": [
            {
              "capability_id": "PG-P8-004",
              "title": "Virtualized large-dataset presentation (10k items)",
              "description": "Enables lazy realization and view virtualization for models with 10,000+ properties.",
              "tier": "capability_gated",
              "required_backends": ["mock", "win32"],
              "unsupported_identifier": "property_grid_virtualization_10k",
              "operation_type": "synchronous",
              "test_ids": ["pg_p8_004_virtualization_10k"],
              "min_test_level": "L2",
              "status": "planned"
            }
          ]
        }
      ]
    },
    "styled_text": {
      "family_name": "StyledText",
      "cargo_feature": "styled-text",
      "groups": [
        {
          "group_id": "S1",
          "group_name": "Document editing core",
          "capabilities": [
            {
              "capability_id": "ST-S1-001",
              "title": "UTF-8 range mutation and boundary safety",
              "description": "Safe insertion, replacement, and deletion bounded by UTF-8 scalar boundaries.",
              "tier": "portable",
              "required_backends": ["mock", "gtk4", "win32", "cocoa"],
              "unsupported_identifier": "",
              "operation_type": "synchronous",
              "test_ids": ["st_s1_001_utf8_boundaries"],
              "min_test_level": "L1",
              "status": "planned"
            }
          ]
        },
        {
          "group_id": "S16",
          "group_name": "Advanced selection",
          "capabilities": [
            {
              "capability_id": "ST-S16-001",
              "title": "Disjoint multi-caret text insertion",
              "description": "Simultaneous typing at multiple non-contiguous caret positions.",
              "tier": "capability_gated",
              "required_backends": ["mock", "gtk4", "cocoa"],
              "unsupported_identifier": "styled_text_multi_caret",
              "operation_type": "synchronous",
              "test_ids": ["st_s16_001_multi_caret"],
              "min_test_level": "L2",
              "status": "planned"
            }
          ]
        }
      ]
    },
    "webview": {
      "family_name": "WebView",
      "cargo_feature": "webview",
      "groups": [
        {
          "group_id": "W1",
          "group_name": "Lifecycle and capabilities",
          "capabilities": [
            {
              "capability_id": "WV-W1-001",
              "title": "Asynchronous engine initialization",
              "description": "Reports async creation or engine absence via OperationId without blocking UI thread.",
              "tier": "portable",
              "required_backends": ["mock", "gtk4", "win32", "cocoa"],
              "unsupported_identifier": "",
              "operation_type": "asynchronous",
              "test_ids": ["wv_w1_001_async_init"],
              "min_test_level": "L2",
              "status": "planned"
            }
          ]
        },
        {
          "group_id": "W11",
          "group_name": "Print and PDF export",
          "capabilities": [
            {
              "capability_id": "WV-W11-002",
              "title": "Asynchronous PDF document export",
              "description": "Renders active page DOM to PDF file or memory buffer.",
              "tier": "capability_gated",
              "required_backends": ["mock", "win32", "cocoa"],
              "unsupported_identifier": "webview_print_pdf",
              "operation_type": "asynchronous",
              "test_ids": ["wv_w11_002_pdf_export"],
              "min_test_level": "L2",
              "status": "planned"
            }
          ]
        }
      ]
    }
  }
}
```

### 14.4 Capability Tiering Semantics

1. **`portable` Tier:**
   - Guaranteed identical semantics and event signatures across Mock, GTK4, Win32, and Cocoa.
   - Calling a portable capability method on any backend MUST succeed without raising `GuiError::UnsupportedCapability`.
   - Represents the core public promise of `native-gui`.
2. **`capability_gated` Tier:**
   - Represents advanced capabilities supported on some platforms but technically unavailable on others (e.g. multi-caret input on certain IME bridges, PDF export on older engines, or 10k virtualization).
   - Calling an unsupported gated capability MUST return `GuiError::UnsupportedCapability("<unsupported_identifier>")` with a stable identifier string defined in the manifest.
   - Gated capabilities must NEVER fail silently, return fake success, or panic.
3. **`native_extension` Tier:**
   - Platform-specific extension traits (e.g., `Win32PropertyGridExt`, `WebKitGtkExt`).
   - Excluded from the portable manifest and parity calculations. Must live in platform-gated submodules.

### 14.5 Manifest Versioning and Evolution Protocol

- **Semantic Versioning Rules:**
  - `schema_version` bumps **MAJOR** when the manifest JSON schema changes breakingly.
  - `manifest_version` bumps **PATCH** for doc updates, typo fixes, or adding test IDs to existing capabilities.
  - `manifest_version` bumps **MINOR** when adding new capabilities or groups.
  - `manifest_version` bumps **MAJOR** if a capability is removed, its tier is changed, or its semantics break backwards compatibility.
- **Manifest Hygiene Tooling (`scripts/check_capability_manifest.py`):**
  - Validates `advanced_capabilities.v1.json` against `capability_manifest.v1.schema.json`.
  - Ensures every `capability_id` is unique and matches its group prefix.
  - Ensures every `test_id` exists in the test suite and maps back to exactly one capability (`ADV-MANIFEST-001`).
  - Verifies that every `capability_gated` entry specifies an `unsupported_identifier`.

---

## 15. Reusable Backend Contract Suites Architecture

### 15.1 Core Design: Author Once, Run on All Backends

To prevent duplicative test authoring and ensure identical behavior across Mock, Win32, GTK4, and Cocoa, advanced-control conformance tests are structured as **reusable generic contract suites**. Tests are written against the shared `Ui<B>` facade and backend extension traits, rather than backend-specific types.

```text
               +--------------------------------------------------+
               |        Reusable Contract Suite (Generic B)       |
               | tests/conformance/advanced_controls_contract.rs |
               +--------------------------------------------------+
                                        |
        +-------------------------------+-------------------------------+
        |                               |                               |
        v                               v                               v
+-------------------+           +-------------------+           +-------------------+
|  tests/mock_adv.rs|           | tests/win32_adv.rs|           |  tests/gtk_adv.rs |
| (MockBackend)     |           | (Win32Backend)    |           | (LinuxGtkBackend) |
+-------------------+           +-------------------+           +-------------------+
```

### 15.2 Test Fixture Contract (`AdvancedControlFixture`)

Every backend test harness provides an implementation of `AdvancedControlFixture<B>`:

```rust
pub trait AdvancedControlFixture<B: Backend> {
    /// Access the Ui instance.
    fn ui(&mut self) -> &mut Ui<B>;

    /// Create an isolated top-level window for advanced control hosting.
    fn create_window(&mut self, title: &str, width: u32, height: u32) -> GuiResult<WidgetId>;

    /// Drain all pending events delivered by the backend.
    fn drain_events(&mut self) -> Vec<UiEvent>;

    /// Pump the native or simulated event loop until a condition is met or timeout expires.
    fn pump_events_until(
        &mut self,
        timeout: std::time::Duration,
        predicate: impl Fn(&Ui<B>) -> bool,
    ) -> bool;

    /// Advance virtual time (Mock only; no-op on native).
    fn advance_virtual_time(&mut self, duration: std::time::Duration);
}
```

### 15.3 Reusable Suite Definitions

Contract suites are exported as generic runner functions:

```rust
pub mod conformance {
    use super::*;

    /// Verifies base Backend hosting hook, idempotence, and WidgetNotFound errors.
    pub fn run_substrate_contract_suite<B: Backend>(fixture: &mut impl AdvancedControlFixture<B>) {
        // ADV-LIFE-001: Creation, attach, idempotence, and teardown
        // ADV-THREAD-001: Thread validation
    }

    /// Verifies OperationId allocation, out-of-order resolution, and cancellation.
    pub fn run_operation_id_contract_suite<B: Backend>(fixture: &mut impl AdvancedControlFixture<B>) {
        // ADV-OP-001: Concurrent operations and unique OperationId correlation
        // ADV-OP-002: Cancellation and stale ID safety
    }

    /// Verifies DecisionToken one-shot semantics, default-deny on drop/timeout, and counters.
    pub fn run_policy_decision_contract_suite<B: Backend>(fixture: &mut impl AdvancedControlFixture<B>) {
        // ADV-DEC-001: Accept, deny, duplicate, and timeout default-deny
    }

    /// Verifies BatchScope mutation coalescing, single-commit refresh, and panic safety.
    pub fn run_batch_coalescing_contract_suite<B: Backend>(fixture: &mut impl AdvancedControlFixture<B>) {
        // ADV-BATCH-001: Nested batch scopes and event storm suppression
    }

    #[cfg(feature = "property-grid")]
    pub fn run_property_grid_contract_suite<B: Backend + PropertyGridBackend>(
        fixture: &mut impl AdvancedControlFixture<B>,
    ) {
        // P1-P10 comprehensive scenario execution
    }

    #[cfg(feature = "styled-text")]
    pub fn run_styled_text_contract_suite<B: Backend + StyledTextBackend>(
        fixture: &mut impl AdvancedControlFixture<B>,
    ) {
        // S1-S18 comprehensive scenario execution
    }

    #[cfg(feature = "webview")]
    pub fn run_webview_contract_suite<B: Backend + WebViewBackend>(
        fixture: &mut impl AdvancedControlFixture<B>,
    ) {
        // W1-W12 comprehensive scenario execution
    }
}
```

### 15.4 Deterministic Event-Order Assertion DSL

To eliminate race conditions and enforce strict temporal ordering, conformance suites use `EventLogAssertion`:

```rust
pub struct EventLogAssertion {
    events: Vec<UiEvent>,
}

impl EventLogAssertion {
    pub fn new(events: Vec<UiEvent>) -> Self {
        Self { events }
    }

    /// Asserts that the specified sequence of events occurred in exact relative order.
    pub fn assert_exact_order(self, expected: &[ExpectedEvent]) -> Self {
        // Validates event types, widget IDs, OperationIds, and token resolution
        self
    }

    /// Asserts that no events other than expected filtered events were emitted.
    pub fn assert_no_spurious_events(self) {
        // Fails if unexpected Change or Action events leaked during batching or veto
    }
}
```

---

## 16. Runtime Capability Snapshot Formats and Diffing Protocol

### 16.1 Purpose of Runtime Capability Snapshots

Compile-time feature flags indicate which APIs are present in the binary, but they do not prove that an external engine runtime (such as WebView2 Evergreen runtime or WebKitGTK 6 shared libraries) is available or functioning on the host. The **Runtime Capability Snapshot** captures the live operational profile of the backend at startup or on demand.

### 16.2 Runtime Capability Snapshot Schema (`runtime_snapshot.v1.schema.json`)

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "title": "NativeGuiRuntimeCapabilitySnapshot",
  "type": "object",
  "required": [
    "snapshot_version",
    "captured_at_utc",
    "environment",
    "backend",
    "families",
    "diagnostics"
  ],
  "properties": {
    "snapshot_version": { "type": "string" },
    "captured_at_utc": { "type": "string", "format": "date-time" },
    "environment": {
      "type": "object",
      "required": ["os", "os_version", "arch", "rustc_version", "cargo_features"],
      "properties": {
        "os": { "type": "string" },
        "os_version": { "type": "string" },
        "arch": { "type": "string" },
        "rustc_version": { "type": "string" },
        "cargo_features": { "type": "array", "items": { "type": "string" } }
      }
    },
    "backend": {
      "type": "object",
      "required": ["name", "windowing_subsystem", "default_scale", "color_scheme"],
      "properties": {
        "name": { "type": "string" },
        "windowing_subsystem": { "type": "string" },
        "default_scale": { "type": "number" },
        "color_scheme": { "type": "string", "enum": ["light", "dark", "high_contrast"] }
      }
    },
    "families": {
      "type": "object",
      "additionalProperties": {
        "type": "object",
        "required": ["supported", "portable", "capabilities", "unsupported_operations"],
        "properties": {
          "supported": { "type": "bool" },
          "portable": { "type": "bool" },
          "engine": {
            "type": "object",
            "properties": {
              "name": { "type": "string" },
              "version": { "type": "string" },
              "api_level": { "type": "string" }
            }
          },
          "capabilities": {
            "type": "object",
            "additionalProperties": { "type": "boolean" }
          },
          "unsupported_operations": {
            "type": "array",
            "items": {
              "type": "object",
              "required": ["id", "reason"],
              "properties": {
                "id": { "type": "string" },
                "reason": { "type": "string" }
              }
            }
          }
        }
      }
    },
    "diagnostics": {
      "type": "object",
      "required": ["decision_counters", "operation_counters"],
      "properties": {
        "decision_counters": {
          "type": "object",
          "required": ["requested", "allowed", "denied", "timed_out"],
          "properties": {
            "requested": { "type": "integer" },
            "allowed": { "type": "integer" },
            "denied": { "type": "integer" },
            "timed_out": { "type": "integer" }
          }
        },
        "operation_counters": {
          "type": "object",
          "required": ["allocated", "completed", "cancelled", "timed_out"],
          "properties": {
            "allocated": { "type": "integer" },
            "completed": { "type": "integer" },
            "cancelled": { "type": "integer" },
            "timed_out": { "type": "integer" }
          }
        }
      }
    }
  }
}
```

### 16.3 Concrete Snapshot Example

```json
{
  "snapshot_version": "1.0.0",
  "captured_at_utc": "2026-09-28T05:00:00Z",
  "environment": {
    "os": "windows",
    "os_version": "10.0.26200",
    "arch": "aarch64",
    "rustc_version": "rustc 1.94.1 (e408947bf 2026-03-25)",
    "cargo_features": ["property-grid", "styled-text", "webview", "windows-backend"]
  },
  "backend": {
    "name": "windows_win32",
    "windowing_subsystem": "win32_desktop",
    "default_scale": 1.25,
    "color_scheme": "dark"
  },
  "families": {
    "property_grid": {
      "supported": true,
      "portable": true,
      "engine": {
        "name": "win32_native_composite",
        "version": "1.0.0",
        "api_level": "comctl32_v6"
      },
      "capabilities": {
        "PG-P1-001": true,
        "PG-P1-002": true,
        "PG-P8-004": false
      },
      "unsupported_operations": [
        {
          "id": "property_grid_virtualization_10k",
          "reason": "Large model virtualization is not optimized yet"
        }
      ]
    },
    "styled_text": {
      "supported": true,
      "portable": false,
      "engine": {
        "name": "scintilla",
        "version": "5.5.4",
        "api_level": "lexilla_5.4.3"
      },
      "capabilities": {
        "ST-S1-001": true,
        "ST-S16-001": false
      },
      "unsupported_operations": [
        {
          "id": "styled_text_multi_caret",
          "reason": "Win32 Imm32/TSF bridge does not support multi-caret composition in v1"
        }
      ]
    },
    "webview": {
      "supported": true,
      "portable": false,
      "engine": {
        "name": "webview2",
        "version": "131.0.2903.86",
        "api_level": "evergreen"
      },
      "capabilities": {
        "WV-W1-001": true,
        "WV-W11-002": true
      },
      "unsupported_operations": []
    }
  },
  "diagnostics": {
    "decision_counters": {
      "requested": 14,
      "allowed": 12,
      "denied": 2,
      "timed_out": 0
    },
    "operation_counters": {
      "allocated": 26,
      "completed": 25,
      "cancelled": 1,
      "timed_out": 0
    }
  }
}
```

### 16.4 Snapshot Diffing and Conformance Verification Protocol

1. **Snapshot Generation:** At test initialization or when requested via `Ui::runtime_capability_snapshot()`, the active backend serializes its current capability state to JSON.
2. **Automated Diffing (`scripts/verify_runtime_snapshot.py`):**
   - The verification script loads the canonical manifest `advanced_capabilities.v1.json` and the generated runtime snapshot.
   - **Check 1: Portable Parity Guarantee.** Every capability marked `tier: "portable"` in the manifest MUST have `"capabilities": { "<id>": true }` in the snapshot. Any `false` value immediately triggers a build-breaking conformance failure.
   - **Check 2: Gated Capability Accuracy.** Every capability with `"capabilities": { "<id>": false }` MUST appear in `unsupported_operations` with an identifier exactly matching `unsupported_identifier` from the manifest.
   - **Check 3: Zero Silent Dropping.** If an operation is invoked at runtime that is listed as unsupported, the test asserts that `GuiError::UnsupportedCapability("<id>")` is returned.

---

## 17. Deterministic Async, Policy, and Batch Test Harnesses

### 17.1 Asynchronous Operation (`OperationId`) Conformance Harness

Asynchronous operations across WebView initialization, script evaluation, PDF generation, and PropertyGrid background binding must adhere to strict concurrency invariants:

1. **Monotonic Allocation:** Every `Ui` facade allocates `OperationId` monotonically. Two operations created within the same process NEVER share an ID.
2. **Out-of-Order Completion:** The test harness dispatches 50 concurrent async operations, simulates randomized completion arrival times, and asserts that every completion event matches its originating request without cross-talk.
3. **Idempotent Cancellation:** Calling `Ui::cancel_operation(id)` on a pending operation must:
   - Deliver exactly one terminal event carrying `Cancelled` status.
   - Ensure subsequent engine callbacks for that operation are discarded safely without error or panic.
4. **Stale ID Safety:** Passing an unknown, expired, or previously completed `OperationId` to cancellation or completion accessors returns `false` or `None` and NEVER panics.

### 17.2 Policy Decision (`DecisionToken`) and Default-Deny Harness

Policy decisions (e.g. WebView navigation filter, permission grant, file download confirmation, or PropertyGrid validation veto) must follow default-deny semantics:

1. **Default-Deny Invariants:**
   - **Dropped Token:** Dropping a `DecisionToken` without calling `decide()` automatically resolves the policy request to `Decision::Denied`.
   - **Timeout Expiry:** If the application does not resolve the token before the calibrated timeout deadline, the token automatically resolves to `Decision::Denied`.
   - **Host Teardown:** Destroying the parent window or removing the host widget while decisions are pending resolves all outstanding tokens to `Decision::Denied`.
2. **One-Shot Enforcement:** `DecisionToken::decide(self, allowed: bool)` consumes `self` by value, making double-resolution impossible at compile time.
3. **Diagnostic Counter Auditing:** Every decision transition increments `DecisionCounters`:
   - `requested` = total tokens issued.
   - `allowed` = tokens resolved with `allowed: true`.
   - `denied` = tokens resolved with `allowed: false`, dropped tokens, or timed-out tokens.
   - `timed_out` = subset of denied tokens caused by timeout expiry.

### 17.3 BatchScope Coalescing and Event-Storm Suppression Harness

High-frequency property updates and document operations must coalesce to prevent UI thread lockups:

1. **Mutation Buffering:** Mutating 500 properties inside a `BatchScope` performs in-memory updates to the Rust-owned model and records dirty nodes without invoking native control redraws.
2. **Single Coalesced Commit:** Upon `scope.commit()` or scope exit, the harness asserts that:
   - Exactly one backend redraw/refresh is performed on the host widget.
   - Exactly one coalesced completion event is delivered.
3. **Nested Scope Collapsing:** When multiple nested `BatchScope` blocks are opened, only the outermost scope commit triggers the backend update.
4. **Panic Safety:** If a panic or error occurs during batch processing, the scope unwinding drops uncommitted mutations safely, leaving the last committed UI state intact.

---

## 18. Performance Harnesses and Calibrated Budgets

### 18.1 Deterministic Test Fixtures

Performance evaluations MUST be executed against standardized, repository-tracked fixtures:
- `property_grid_10k.json`: 10,000 properties organized into 100 categories and 5 nesting levels with mixed data types.
- `styled_text_200k.rs`: Deterministic 200,000-line syntactically valid Rust source file (~5 MiB UTF-8) with mixed line endings, comments, emoji, and fold points.
- `web/`: Offline local HTTP server fixture containing 100 pages, nested frames, scripts, and local CSS/images.

### 18.2 Measurement Protocol

1. **Quiesced Execution:** Tests must run on a machine without active background compilations or heavy CPU load.
2. **Warm-up and Repetition:** 5 warm-up iterations followed by 10 measured runs.
3. **Statistical Metrics:** Calculate median, 95th percentile (p95), and standard deviation.
4. **Regression Gate:** An unexplained regression >20% against the accepted baseline on the reference machine blocks the release gate.

### 18.3 Performance Budgets

| Family | Operation | Target Metric | Budget Ceiling |
|---|---|---|---|
| **PropertyGrid** | Full population of 10,000 properties | Wall-clock elapsed time | `<= 1,000 ms` |
| **PropertyGrid** | Single property inline editor commit | p95 latency | `<= 50 ms` |
| **PropertyGrid** | Coalesced batch update of 100 properties | Wall-clock elapsed time | `<= 25 ms` |
| **StyledText** | Initial load of 5 MiB / 200,000-line file | First paint elapsed time | `<= 2,000 ms` |
| **StyledText** | Keystroke insertion to paint | p95 latency | `<= 50 ms` |
| **StyledText** | Incremental lexing / restyle of visible view | p95 latency | `<= 100 ms` |
| **StyledText** | Resident memory ceiling | Heap memory ratio | `<= 10x` UTF-8 file size |
| **WebView** | Engine initialization to ready state | p95 latency | `<= 3,000 ms` |
| **WebView** | Local offline page load (100 KiB) | p95 latency | `<= 2,000 ms` |
| **WebView** | Script bridge message round-trip (1 KiB JSON) | p95 round-trip | `<= 100 ms` |
| **WebView** | Message flood test (10,000 messages) | Dropped message count | `0` (bounded memory) |

---

## 19. Accessibility Verification and Screen-Reader Bridges

### 19.1 Native Accessibility Bridges

Advanced controls must expose complete accessibility trees via OS-native accessibility APIs:
- **Windows:** Microsoft UI Automation (UIA) via `IUIAutomationTreeWalker`, `ValuePattern`, `SelectionPattern`, `ExpandCollapsePattern`, and `TextPattern`.
- **Linux:** AT-SPI2 / ATK via `AtkObject`, `AtkComponent`, `AtkText`, `AtkValue`, `AtkSelection`, and `AtkAction`.
- **macOS:** NSAccessibility protocols via `NSAccessibilityElement`, `NSAccessibilityValueAttribute`, and `NSAccessibilityRoleAttribute`.

### 19.2 Automated Verification Requirements

1. **Role and Structure Exposure:**
   - PropertyGrid exposes `Table` or `Outline` role, categories expose `Row` or `Group` with expandable state, and properties expose `Row` with child editable elements.
   - StyledText exposes `Document` or `TextArea` role with caret position, selection spans, and accessible text attributes.
   - WebView exposes `WebArea` role and propagates internal DOM accessibility nodes to the OS tree.
2. **Keyboard Traversal and Focus Restoration:**
   - 100% of capabilities must be operable without a mouse.
   - Inline editors must trap Tab/Shift-Tab within the row or move focus cleanly to the adjacent cell.
   - Escape or Enter must commit or cancel editing and return focus to the parent property row.
3. **Screen-Reader Event Announcements:**
   - Property validation failures must fire accessible alert announcements or error description events.
   - Category expand/collapse must fire state change notifications.
4. **Visual Accessibility:**
   - All controls must respect OS high-contrast themes.
   - All text and controls must scale cleanly up to 200% system DPI scaling without truncation or clipping.

---

## 20. Provider and SBOM Metadata Specifications

### 20.1 Upstream Engine Provenance

Advanced controls integrating external libraries or platform browser runtimes must track complete provenance metadata in `docs/quality/provider-metadata.json`:

```json
{
  "scintilla": {
    "pinned_version": "5.5.4",
    "lexilla_version": "5.4.3",
    "upstream_repository": "https://github.com/ScintillaOrg/lexilla",
    "pinned_commit": "e6f42b3a1c8d...",
    "source_hash_sha256": "4b92a6c1...",
    "license_spdx": "BSD-3-Clause",
    "cve_monitoring_feed": "https://nvd.nist.gov/vuln/search/results?form_type=Basic&results_type=overview&query=scintilla"
  },
  "webview2": {
    "sdk_version": "1.0.2903.40",
    "minimum_runtime_version": "131.0.2903.86",
    "distribution_model": "evergreen_redistributable_loader",
    "license_spdx": "Proprietary-Redistributable",
    "cve_monitoring_feed": "https://learn.microsoft.com/en-us/microsoft-edge/webview2/release-notes"
  }
}
```

### 20.2 SBOM Export Requirements

- native-gui releases including optional advanced features must export machine-readable SBOMs in **CycloneDX v1.5 JSON** and **SPDX 2.3 JSON** formats.
- **Security SLA:** Any Critical or High CVE published against an integrated engine triggers an emergency review within 48 hours and an updated patch or provider release within 14 calendar days.

---

## 21. CI Matrix Configuration for Optional Advanced Features

### 21.1 GitHub Actions Workflow Matrix

The CI pipeline runs automated conformance suites across dedicated matrix cells:

```yaml
jobs:
  advanced-controls-conformance:
    strategy:
      fail-fast: false
      matrix:
        include:
          - os: ubuntu-24.04
            features: "advanced-controls"
            name: "Mock (All Advanced Families)"
            command: "cargo nextest run --profile ci --features advanced-controls"
          - os: windows-latest
            features: "windows-backend,property-grid"
            name: "Windows (Win32 PropertyGrid)"
            command: "cargo nextest run --profile ci --no-default-features --features windows-backend,property-grid"
          - os: ubuntu-24.04
            features: "gtk-backend,property-grid"
            name: "Linux (GTK4 PropertyGrid under Xvfb)"
            command: "xvfb-run cargo nextest run --profile ci --no-default-features --features gtk-backend,property-grid"
          - os: macos-14
            features: "cocoa-backend,advanced-controls"
            name: "macOS (Cocoa Advanced Controls Cross-Check)"
            command: "cargo check --target aarch64-apple-darwin --features cocoa-backend,advanced-controls"
```

### 21.2 Feature Isolation Verification

To guarantee that advanced families remain independently usable without cross-family coupling, CI executes pairwise isolation checks:
1. `cargo check --no-default-features --features property-grid` (must NOT compile styled-text or webview).
2. `cargo check --no-default-features --features styled-text` (must NOT compile property-grid or webview).
3. `cargo check --no-default-features --features webview` (must NOT compile property-grid or styled-text).
4. `cargo check --examples` (default features must remain completely free of advanced dependencies).

---

## 22. Automation Layout and Test File Taxonomy

```text
tests/
  advanced_controls/
    common/
      fixture.rs            # AdvancedControlFixture implementation for Mock and native
      assertions.rs         # EventLogAssertion and temporal ordering DSL
    suites/
      substrate.rs          # ADV-CAP, ADV-OP, ADV-DEC, ADV-BATCH suites
      property_grid.rs      # P1-P10 generic test suites
      styled_text.rs        # S1-S18 generic test suites
      webview.rs            # W1-W12 generic test suites
    mock_runner.rs          # Mock execution of all contract suites
    win32_runner.rs         # Win32 native contract execution (windows-backend)
    gtk_runner.rs           # GTK4 native contract execution (gtk-backend)
    cocoa_runner.rs         # Cocoa native contract execution (cocoa-backend)
docs/
  quality/
    manifests/
      capability_manifest.v1.schema.json
      advanced_capabilities.v1.json
      runtime_snapshot.v1.schema.json
    provider-metadata.json
scripts/
  check_capability_manifest.py
  verify_runtime_snapshot.py
```

Each executable test function begins with its lowercase capability test ID, for example `pg_p5_003_veto_rolls_back_without_changed_event`. Native harness output outputs these IDs in structured JUnit reports so CI results join directly to the capability manifest.

---

## 23. Execution Procedure

### 23.1 Conformance Verification Protocol

1. **Manifest Validation:** Run `python scripts/check_capability_manifest.py` to ensure manifest schema compliance, ID uniqueness, and 100% test-to-manifest linkage.
2. **Mock Conformance Execution:** Run `cargo nextest run --profile ci --features advanced-controls` to verify L1 models and L2 Mock workflows.
3. **Platform Conformance Execution:** On each supported host (Windows, Linux, macOS), execute the backend contract runner under the platform feature.
4. **Runtime Snapshot Audit:** Emit runtime capability snapshot and verify with `python scripts/verify_runtime_snapshot.py --manifest docs/quality/manifests/advanced_capabilities.v1.json --snapshot <path>`.
5. **Feature Isolation Audit:** Verify that all pairwise feature combinations compile warning-free.

---

## 24. Baseline Execution Record - 2026-09-12 & Updates

### Environment (2026-09-12 Baseline)

| Field | Value |
|---|---|
| Host | Windows 10.0.26200 on ARM64 |
| Rust target | `aarch64-pc-windows-msvc` |
| Toolchain | `rustc 1.94.1 (e408947bf 2026-03-25)`; `cargo 1.94.1 (29ea6fb6a 2026-03-24)` |
| Test runner | `cargo-nextest 0.9.144` installed with `--no-default-features`. |
| Working tree | Verified clean baseline before advanced-control program execution. |

### Baseline Results (2026-09-12)

| Test/cell | Backend | Level/suite | Result | Evidence |
|---|---|---|---|---|
| PLAN-AUDIT-001 | Documentation | Traceability | pass | Exact one-row coverage: P=10, S=18, W=12, C=3, F=3, T=4; 10 shared infrastructure groups. |
| FEATURE-INVENTORY-001 | Shared API | L0 inventory | pass (expected blocked) | Baseline inventory recorded zero source or Cargo-feature hits before implementation started. |
| MATRIX-004 | Mock/Windows | L1-L2 | pass | `cargo nextest run --profile ci`: 73 passed, 0 skipped. |
| MATRIX-005 | Win32 | L1-L2 | pass | `cargo nextest run --profile ci --no-default-features --features windows-backend`: 73 passed. |
| CI-PARITY-FMT/CLIPPY | Shared | Quality | pass | Clean formatting and clippy gates. |

### Advanced-Control Program Updates (2026-09-14 through 2026-09-28)

1. **ADV-002 Substrate Spike (2026-09-14):** Landed minimum `Backend::host_advanced_control` hook, `OperationId`, `DecisionToken` default-deny, and `BatchScope` coalescing in `crates/native-gui-core/src/ui.rs` and `crates/native-gui-mock/src/lib.rs` / `windows_win32.rs`.
2. **PG-001 & PG-002 (2026-09-14 - 2026-09-16):** Delivered `crates/native-gui-core/src/properties.rs` typed property model, hierarchical categories, projections, mutation, and `PropertyEvent` validation/veto state machine with 34 comprehensive tests.
3. **NPC-001 through NPC-003 (2026-09-14 - 2026-09-16):** Delivered `crates/native-gui-core/src/pickers.rs` RGBA and font foundations plus `WidgetKind::ColorDialog` shared contract.
4. **ADV-003 Conformance Specification (2026-09-28):** Established complete versioned capability manifest specification (`capability_manifest.v1.schema.json`), reusable generic backend contract suites architecture (`AdvancedControlContractFixture`), runtime capability snapshot format (`runtime_snapshot.v1.schema.json`), async/policy/batch test harnesses, performance budgets, accessibility bridges, SBOM requirements, and CI matrix configuration.
