# Advanced Controls Test Plan

> **Version:** 1.0 | **Date:** 2026-09-12 | **Owner:** advanced-controls program | **Execution record:** section 16

Navigation: [documentation map](../README.md) | [general test plan](test-plan.md) | [platform matrix](testing-matrix.md) | [five-year strategy](../roadmaps/advanced-controls-five-year-plan.md) | [backlog](../backlog.md)

## 1. Purpose and Scope

This plan verifies the portable equivalents of:

- wxPropertyGrid as `PropertyGrid` (backlog B-071 through B-076; capabilities P1-P10).
- wxStyledTextCtrl as `StyledText` (B-077 through B-083; S1-S18).
- wxWebView as optional `WebView` (B-084 through B-090; W1-W12).
- wxColourDialog as `ColorDialog` (B-091 through B-095; C1-C3).
- wxFontDialog as `FontDialog` (B-091 through B-093 and B-096 through B-097; F1-F3).
- wxToolBar as `Toolbar` (B-091 through B-092 and B-098 through B-099; T1-T4).
- Shared advanced-control lifecycle, capabilities, asynchronous operations, policy decisions, batching, conformance, packaging, and release evidence (B-067 through B-070 and B-100).

The plan covers the Mock, GTK4, Win32, and Cocoa backends. It verifies behavioral equivalence by capability group, not method-for-method compatibility with wxWidgets.

### Current implementation state

The six control families are backlog work, not implemented API. Therefore this first execution has two valid outcomes:

1. The existing repository baseline passes on every runnable local matrix cell.
2. Advanced-control feature cases are `blocked (not implemented)`, not failed and not silently marked as passing.

Do not add ignored placeholder Rust tests. Add executable tests with the implementation slice that makes them meaningful, then change their manifest state from `blocked` to `active`.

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

1. Its capability group is specified in [the five-year strategy](../roadmaps/advanced-controls-five-year-plan.md) or the B-092 doc-first addendum.
2. The public model, error semantics, backend mappings, and events are documented in [the widget expansion roadmap](../roadmaps/widget-expansion-roadmap.md).
3. Mock fixtures and oracles are agreed before native code is treated as authoritative.
4. Required provider SDK/runtime versions and licences are pinned or bounded.
5. The owning backlog row is claimed according to [the backlog rules](../backlog.md).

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
- Two external pilots pass for PropertyGrid and StyledText. WebView additionally requires the three-adopter entry evidence from B-085.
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

| Cell | Host | Backend/provider | Required levels | Planned feature combinations |
|---|---|---|---|---|
| MATRIX-001 | Linux | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-002 | Linux X11 | GTK4 plus Scintilla GTK/WebKitGTK | L0-L4 | `gtk-backend` plus each optional family and aggregate |
| MATRIX-003 | Linux Wayland | GTK4 plus Scintilla GTK/WebKitGTK | L0-L3 | Deferred platform cell; activate before any advanced family GA |
| MATRIX-004 | Windows | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-005 | Windows | Win32 plus Scintilla/WebView2 | L0-L3 | `windows-backend` plus each optional family and aggregate |
| MATRIX-006 | macOS | Mock | L0-L2 | default, each family alone, all advanced families together |
| MATRIX-007 | macOS | Cocoa plus Scintilla Cocoa/WKWebView | L0 initially, L1-L3 before family GA | `cocoa-backend` plus each optional family and aggregate |

Planned independent features are `property-grid`, `styled-text`, and `webview`. ColorDialog, FontDialog, and Toolbar may remain in the native backend features if their doc-first design finds no external dependency; B-092 records the decision. `advanced-controls`, if added, is an aggregate only. Default features remain free of Scintilla and browser dependencies.

Every pairwise family combination compiles in CI. The full Cartesian feature set is unnecessary unless a conflict is discovered; all-families-together is mandatory.

## 6. Shared Infrastructure Cases

| ID | Level/suite | Scenario and oracle | Activation |
|---|---|---|---|
| ADV-CAP-001 | L1/L2 CCT | Query compile-time and runtime capabilities; names, provider versions, required/optional flags, and unavailable reasons are deterministic and serializable. | B-069 |
| ADV-CAP-002 | L0/L2 | Call an optional unsupported operation; receive `GuiError::UnsupportedCapability` with family/operation/provider context and no state mutation. | B-069 |
| ADV-OP-001 | L1/L2 CCT | Start concurrent operations, complete out of order, and prove each terminal event has the correct unique `OperationId`. | B-069 |
| ADV-OP-002 | L2/L3 STRESS | Cancel before start, during work, after completion, and during parent teardown; exactly one terminal result is observable and late callbacks are ignored safely. | B-069 |
| ADV-DEC-001 | L1/L2 CCT/SEC | Accept, deny, duplicate, unknown, and expired `DecisionToken`; exactly one valid response is consumed and timeout uses the documented default. | B-069 |
| ADV-BATCH-001 | L1/L2 CCT | Nested batch/freeze scopes coalesce redraw and intermediate events, preserve final state, and recover after an error or panic boundary. | B-069 |
| ADV-LIFE-001 | L2/L3 STRESS | Create, attach, show, hide, reparent where supported, remove, recreate, and destroy parent first; no callback targets a freed object. | B-069/B-070 |
| ADV-THREAD-001 | L1/L3 | Wrong-thread calls return the documented error; approved UI-thread marshalling preserves operation/event order. | B-069 |
| ADV-FEAT-001 | L0 COMPAT | Default, single-family, native-plus-family, pairwise, aggregate, examples, doctests, and MSRV combinations compile as specified. | First family feature |
| ADV-MANIFEST-001 | L1 | Every declared portable capability maps to at least one active test ID per required backend; no stale or duplicate IDs. | B-070 |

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

## 14. Automation Layout

Add tests alongside implementation in this structure unless the owning RFC chooses an equivalent established layout:

```text
tests/
  advanced_controls.rs
  advanced_controls/
    capabilities.rs
    property_grid.rs
    styled_text.rs
    webview.rs
    picker_dialogs.rs
    toolbar.rs
  fixtures/
    advanced_controls/
examples/
  gui_widget_property_grid.rs
  gui_widget_styled_text.rs
  gui_widget_webview.rs
  gui_widget_color_dialog.rs
  gui_widget_font_dialog.rs
  gui_widget_toolbar.rs
```

Mock workflow coverage belongs in L1/L2 tests. Focused `mock_*` binaries are justified only for app-like multi-step demonstrations, not as substitutes for assertions. Every new `WidgetKind` is added to `functional_all_widget_kinds_create_attach_show`.

Each executable test name begins with its lower-case test ID, for example `pg_p5_003_veto_rolls_back_without_changed_event`. Native harness output includes the same ID so CI results can be joined to the manifest.

## 15. Execution Procedure

### Pre-implementation inventory

1. Verify every backlog capability group has a test-plan row.
2. Search `WidgetKind`, Cargo features, examples, and tests for each family.
3. Record absent families as `blocked (not implemented)`.
4. Run the existing project matrix to establish that the starting branch is green before implementation.

### Current Windows host

Detect the host and runner first. Use `cargo nextest run --profile ci` when installed; otherwise use the documented `cargo test` fallback.

```powershell
cargo test
cargo check --examples
cargo check --examples --features windows-backend
cargo test --no-default-features --features windows-backend
powershell -ExecutionPolicy Bypass -File .\scripts\run_windows_widget_examples.ps1
```

The native L3 script is interactive: each window must be inspected and closed. If the execution environment cannot interact with native windows, record L3 as `skipped (interactive runner unavailable)` and run the L0 native compile and L1/L2 native-feature tests; do not call that an L3 pass.

CI parity checks after the matrix succeeds:

```powershell
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo clippy --all-targets --features windows-backend -- -D warnings
```

### Linux and macOS

Run the commands in [the canonical platform matrix](testing-matrix.md). GTK additionally runs the headless examples and screenshot capture/manifest verification. Cocoa's existing suite runs headless unit/bridge tests in CI but has no native L3 evidence; every advanced-control family requires native L3 and accessibility evidence before its GA.

### Failure protocol

1. Stop the matrix at the first failing runnable level.
2. Record command, host, compiler/provider versions, exit code, and the smallest relevant error excerpt.
3. Classify as regression, environment/tooling, expected pre-implementation block, flaky, or undocumented capability difference.
4. Fix regressions in the owning slice and rerun the same focused case before widening.
5. Resume the matrix from the failed level; never infer later levels passed.

## 16. Baseline Execution Record - 2026-09-12

### Environment

| Field | Value |
|---|---|
| Host | Windows 10.0.26200 on ARM64 |
| Rust target | `aarch64-pc-windows-msvc` |
| Toolchain | `rustc 1.94.1 (e408947bf 2026-03-25)`; `cargo 1.94.1 (29ea6fb6a 2026-03-24)` |
| Test runner | `cargo-nextest 0.9.144` installed with `--no-default-features`; the default install's optional self-update TLS stack failed to compile `aws-lc-sys` on ARM64. The `cargo test` fallback was also executed. |
| Working tree | Contains pre-existing user changes; test execution will not revert them |
| Advanced-control implementation | All six requested families are absent from `src/`, `examples/`, `tests/`, and Cargo features as expected before B-069/B-072/B-078/B-085/B-092 begin |

### Results

| Test/cell | Backend | Level/suite | Result | Evidence |
|---|---|---|---|---|
| PLAN-AUDIT-001 | Documentation | Traceability | pass | Exact one-row coverage: P=10, S=18, W=12, C=3, F=3, T=4; 10 shared infrastructure groups; local links and Markdown table structure pass. |
| FEATURE-INVENTORY-001 | Shared API | L0 inventory | pass (expected blocked) | Zero source or Cargo-feature hits for PropertyGrid, StyledText, WebView, ColorDialog, FontDialog, and Toolbar; their 450 family cases plus 10 shared groups remain blocked, not falsely passed. |
| MATRIX-004 | Mock/Windows | L1-L2 | pass | `cargo nextest run --profile ci`: 73 passed, 0 skipped. Fallback `cargo test`: 62 library tests, 11 functional tests, and 1 doctest passed. |
| MATRIX-004 | Mock/Windows | L0 | pass | `cargo check --examples` completed successfully without warnings. |
| MATRIX-005 | Win32 | L0 | pass | `cargo check --examples --features windows-backend` completed successfully on ARM64 Windows without warnings. |
| MATRIX-005 | Win32 | L1-L2 | pass | `cargo nextest run --profile ci --no-default-features --features windows-backend`: 73 passed, 0 skipped. Fallback Cargo test also passed 62 library tests, 11 functional tests, and 1 doctest. |
| MATRIX-005 | Win32 | L3 | skipped (interactive runner unavailable) | `scripts/run_windows_widget_examples.ps1` compiled/launched a partial native sequence, then waited for manual window inspection/closure. The background process was terminated; partial launch is not counted as L3 coverage. |
| CI-PARITY-FMT | Shared | Formatting | pass | Applied canonical `cargo fmt --all`; `cargo fmt --all -- --check` passes on the finished tree. |
| CI-PARITY-CLIPPY | Mock/Win32 | Lint | pass | Both `cargo clippy --all-targets -- -D warnings` and `cargo clippy --all-targets --features windows-backend -- -D warnings` pass without diagnostics. |
| MATRIX-001/002/003/006/007 | Other hosts | L0-L4 | ci-only | Linux and macOS evidence cannot be produced on this Windows host. |

### Advanced-family status

| Family | Planned cases | Current result | Unblock condition |
|---|---:|---|---|
| Shared infrastructure | 10 groups | blocked (not implemented) | B-069/B-070 implementation begins. |
| PropertyGrid | 70 cases across P1-P10 | blocked (not implemented) | B-072 through B-076 add active cases. |
| StyledText | 163 cases across S1-S18 | blocked (not implemented) | B-078 provider spike and B-079 through B-083 add active cases. |
| WebView | 128 cases across W1-W12 | blocked (not implemented) | B-085 entry gate and B-086 through B-090 add active cases. |
| ColorDialog | 22 cases across C1-C3 | blocked (not implemented) | B-092 through B-095 add active cases. |
| FontDialog | 26 cases across F1-F3 | blocked (not implemented) | B-092/B-093/B-096/B-097 add active cases. |
| Toolbar | 41 cases across T1-T4 | blocked (not implemented) | B-092/B-098/B-099 add active cases. |

### Execution conclusion

The existing automated Windows baseline and CI formatting/lint gates are green for Mock and Win32. The advanced-control plan is fully traceable but has no executable product cases yet because implementation has not started. Windows L3 still needs a human-driven run, and Linux/GTK plus macOS/Cocoa evidence remains CI-only from this host.

**Next action:** Complete a human-driven Windows L3 run, then obtain the Linux GTK and macOS Cocoa results from CI before claiming the platform matrix complete.

The execution record is updated in place after each run. Historical runs should be copied to a dated file under `docs/test-results/` only when preserving them is useful; the canonical plan keeps the latest baseline and release-gate status.
