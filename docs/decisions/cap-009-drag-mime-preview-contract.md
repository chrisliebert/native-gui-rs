# CAP-009 contract: drag-and-drop completion (text, custom MIME, previews)

- **Backlog row:** B-162 (CAP-009), lane L5 (cap-design) of the 2026-09-25 wave-4 dispatch.
- **Status:** **bounded text/custom-MIME vocabulary and Mock sessions landed
  2026-10-07 (B-1027).** `drag.rs` exports the shared model; `Ui` configures
  sources/targets, and Mock emits ordered, exactly-once session events. Native
  sessions remain B-1047 under B-575. B-1048 adds bounded RGBA resources on
  Mock; native providers and drag previews remain unavailable.
  Section 2 is the historical design audit; preview APIs there remain proposals.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`dnd` remainder, `dragimag`; summary rows
  at lines 81/95 and detail rows at 136/138), `crates/native-gui-core/src/ui.rs` (drag/drop accessors, clipboard),
  `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/widgets.rs` (`RowDrag`, `file_drop_target`), `crates/native-gui-core/src/error.rs`,
  `crates/native-gui-gtk/src/lib.rs` (DragSource/DropTarget wiring), `crates/native-gui-win32/src/lib.rs`
  (in-app drag bridge, `WM_DROPFILES`), `crates/native-gui-cocoa/src/lib.rs` (NSTableBridge drag,
  file-drop stub), `crates/native-gui-mock/src/lib.rs` (row-drag state, B-520 modal loop), `docs/backlog.md`
  (B-047, B-052, B-053, B-125, B-153, B-162, B-175, B-520).

## 1. Problem statement

The shipped drag-and-drop surface covers two shapes only:

- **in-app row payloads** - `UiEvent::DragStarted { widget_id, indices }` /
  `UiEvent::Dropped { widget_id, target_index, source_indices }`, enabled per widget through
  `Ui::set_row_drag(widget_id, source, target)` (B-047; consumed by the file manager B-048);
- **OS file payloads** - `UiEvent::FilesDropped { widget_id, paths }`, enabled through
  `Ui::set_file_drop_target` (B-153; Win32 `WM_DROPFILES`/`DragQueryFileW`, GTK URI string
  parsing; Cocoa now returns the typed `drag_file_drop` refusal on enable,
  with shared flag preservation on refusal (B-1036)).

CAP-009 extends the contract to **text and custom MIME payloads**, a **typed drag-preview image
resource**, **drag-session lifecycle events**, and **drop feedback**, while stating exactly what
stays capability-gated per backend. The wxWidgets `dnd` and `dragimag` samples are the source
material; the row extends B-047/B-153.

**Honesty finding from the audit (must be fixed within this contract):**
`MacosCocoaBackend::set_file_drop_target` currently accepts `enabled` and returns `Ok(())`
without any OS wiring or typed refusal (`crates/native-gui-cocoa/src/lib.rs`, the `set_file_drop_target`
implementation) - a silent no-op that contradicts the library's no-silent-approximation rule.
Either the Cocoa file-drop bridge is implemented in the implementation phases, or this method
must return a typed `UnsupportedCapability` identifier until it is.

**Implementation update (B-1036, 2026-10-07):** the Cocoa generic file-drop
setter now returns `UnsupportedCapability("drag_file_drop")` on enable rather
than silently accepting an inert flag. Disabling remains valid; this closes
the refusal defect, not the native file-delivery phase. The source audit below
is the historical design baseline.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Row drag payloads | `UiEvent::DragStarted`/`Dropped`; `WidgetSpec.row_drag_source`/`row_drop_target`; `Backend::set_row_drag` + `Ui::set_row_drag` (kind-guarded) | `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs` |
| GTK row drag | `gtk::DragSource` with a `ContentProvider::for_value(STRING)` carrying serialized indices; per-row `gtk::DropTarget` (`Type::STRING`) emitting `Dropped`, attached when items are populated (`row_drop_targets` set, `splice_data_list_widget_items`) | `crates/native-gui-gtk/src/lib.rs` |
| Win32 row drag | mouse-threshold in-app drag -> `DragStarted`; `WM_BRIDGED_DROP` + `LB_ITEMFROMPOINT` -> `Dropped` (no OLE session) | `crates/native-gui-win32/src/lib.rs` |
| Cocoa row drag | real `NSTableBridge` drag source/target (`NS_DRAG_OPERATION_MOVE`, registered drag type) -> `DragStarted`/`Dropped` | `crates/native-gui-cocoa/src/lib.rs` |
| OS file drops | `UiEvent::FilesDropped`; `set_file_drop_target`; Win32 `DragAcceptFiles`/`WM_DROPFILES`; GTK URI-string `DropTarget`; Cocoa silent stub | `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*` |
| Text transfer substrate | `Ui::{copy_to_clipboard, paste_from_clipboard}`, `Backend::{set_clipboard_text, clipboard_text}` (GTK real OS clipboard, Win32 `CF_UNICODETEXT`, Mock buffer) | `crates/native-gui-core/src/ui.rs`, `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/*`, B-052/B-053 |
| Typed image resources | **Not shipped for widgets.** `Image` takes a path string (`set_image_source`); `artprov` documents "until typed image resources accept pixels directly"; B-125 (DRAW-007) owns `CanvasImageId`/handle - still open | `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/artprov.rs`, `docs/backlog.md` B-125 |
| Nested-pump model | Mock `run_modal_loop` / `ModalLoopOutcome` (B-520) models OS drag sessions and nested pumps deterministically | `crates/native-gui-mock/src/lib.rs` |
| Mock drag state | `set_row_drag` stores flags on the spec; file-drop flag stored; no payload/session events beyond tests pushing them | `crates/native-gui-mock/src/lib.rs` |

**Gap summary:** no text payload model, no custom-MIME model, no drag-preview resource, no
enter/move/leave session events, no drop-effect feedback, no cross-application text drag on any
backend, and the Cocoa file-drop stub above.

## 3. Contract vocabulary (proposed - validated at implementation)

### 3.1 Payload model

```rust
pub enum DragPayloadKind { Text, Custom { mime: String } }   // row/file payloads stay as-is

pub enum DragPayload {                 // what a drop delivers
    Rows { indices: Vec<usize> },      // existing B-047 shape, unchanged
    Files { paths: Vec<String> },      // existing B-153 shape, unchanged
    Text { text: String },             // new
    Custom { mime: String, bytes: Vec<u8> },  // new; bounded, documented size cap
}

pub struct DragSourceOptions {         // set through Ui::set_drag_source (additive)
    pub kinds: Vec<DragPayloadKind>,   // what this source can offer (in preference order)
    pub preview: Option<DragPreview>,  // None = backend default feedback
}

pub struct DragPreview {               // typed preview resource; see 3.4
    pub image: ImageResourceId,        // typed handle (see 3.4), NOT a path string
    pub hotspot: (i32, i32),           // logical px from the image's top-left
}
```

Rows and files keep their existing events and setters. The new surface is **additive**: it must
not change `DragStarted`/`Dropped`/`FilesDropped` semantics; existing consumers (file manager)
keep working unmodified.

### 3.2 Session lifecycle and drop feedback

```rust
pub struct DragSessionId(pub u64);     // monotonic, assigned by Ui at drag start

pub enum DropEffect { None, Copy, Move, Link }

pub enum DragPhaseEvent {
    DragSessionStarted { widget_id: WidgetId, session: DragSessionId, kinds: Vec<DragPayloadKind> },
    DragEntered  { target: WidgetId, session: DragSessionId, position: (i32, i32), offered: Vec<String> /* mimes */ },
    DragMoved    { target: WidgetId, session: DragSessionId, position: (i32, i32) },
    DragExited   { target: WidgetId, session: DragSessionId },
    DragDropped  { target: WidgetId, session: DragSessionId, position: (i32, i32), payload: DragPayload, effect: DropEffect },
    DragCancelled { session: DragSessionId, reason: DropCancelReason },
}
pub enum DropCancelReason { Escape, FocusLost, SourceRemoved, OwnerClosed, BackendFailed }
```

Rules (normative):

1. **One active session per `Ui`.** A second drag cannot start while a session is live; the
   attempt reports the typed `drag_busy` refusal (or is ignored per backend reality, but never
   interleaves).
2. **Exactly-once phases.** Every started session ends in exactly one terminal event
   (`DragDropped`, or `DragCancelled` with a reason); enter/exit pair per target; stale
   session ids are dropped, never replayed.
3. **Terminal-state teardown.** Removing the drag source mid-session cancels deterministically
   (`SourceRemoved`); closing the owner window cancels (`OwnerClosed`); a backend drag that
   fails to start reports `BackendFailed` and leaves no session state.
4. **Drop feedback.** The drop target declares accepted kinds + its intended `DropEffect` per
   drag (`Ui::set_drag_source_options` on the target side, or a target callback returning the
   effect); the platform drag cursor must reflect it where the backend supports feedback
   (capability `drop_feedback`). Backends without feedback still deliver the events and report
   the capability false - apps can draw their own in-window feedback from `DragMoved`.
5. **Positions** are window-relative logical pixels (the same space as pointer events,
   `UiEvent::PointerDown/Move/Up`).

### 3.3 Backend/Ui additions and typed gates

- `Ui::set_drag_source(widget_id, &DragSourceOptions)` / `Ui::set_drop_target(widget_id,
  &[DragPayloadKind])` (kind-guarded; additive next to `set_row_drag`/`set_file_drop_target`);
- session events surfaced through the existing event loop (`poll_event`/`wait_event`,
  `dispatch_events`), including re-entrant delivery inside the B-520-style nested pump model on
  Mock;
- typed unsupported-capability identifiers (existing `UnsupportedCapability(String)` style):

| Identifier | Refused operation |
|---|---|
| `drag_text` | text payload source/target on a backend without cross- or in-app text drag |
| `drag_custom_mime` | custom MIME payloads without `drop_custom_mime` |
| `drag_preview` | `DragSourceOptions.preview` on a backend without preview support |
| `drop_feedback` | target-declared `DropEffect` on a backend without cursor feedback (events still flow) |
| `drag_busy` | a second concurrent session attempt |
| `drag_file_drop` | OS file drops on a backend without a file-drop bridge (the Cocoa fix below) |

### 3.4 Image resources and deferred drag previews

**Implemented foundation (B-1048):** `ImageData::from_rgba(width, height,
pixels)` validates positive dimensions, checked byte arithmetic and an exact
row-major RGBA8 buffer. A resource is limited to 64 MiB; one `Ui` retains at
most 256 MiB of live resource bytes. `Ui::{image_resource_capabilities,
load_image_resource,image_resource_is_live,release_image_resource}` provides
monotonic identifiers and explicit release. A failed load consumes neither an
id nor registry bytes; a failed release leaves the resource live. Unknown or
released ids return `GuiError::Backend("Image resource not found: {id}")`.
Mock stores validated pixels; native backends return
`UnsupportedCapability("image_resource_rgba")`. Paths, codecs, Image-widget
binding and drag previews are not provided by this foundation.

The remaining preview design below is not a shipped API. `ImageResourceId`
is distinct from the existing canvas-specific `CanvasImageId`; no implicit
conversion or shared native lifetime is promised.

The preview is a **typed resource handle**, not a widget path string:
`ImageResourceId` is an opaque, `Copy`, stable id owned by `Ui`, produced by
`Ui::load_image_resource(&ImageData)` (in-memory RGBA initially; encoded PNG/JPEG decode is a
bounded follow-up owned by B-125's codec work - B-175 for extra formats). This deliberately
reuses the vocabulary B-125 defines for Canvas images rather than inventing a second image
identity: if B-125 lands first, `ImageResourceId` should be that type or a shared superset;
the implementation row must reconcile the two names in one place (`src/windowing.rs`-style
shared module) and note the merge.

Preview rules: the backend renders the resource at the drag cursor (hotspot offset in logical
px); a backend without preview support refuses with `drag_preview`; previews never block the
drag; dangling resource ids are refused at set time (`ImageResourceId` validated against the
Ui's resource registry).

## 4. Capability specifications

### 4.1 Text payloads

- **In-app text**: source offers `DragPayloadKind::Text` (content supplied via
  `DragSourceOptions` or pulled from the widget's selection through the same text-extraction
  path the clipboard uses); targets accepting `Text` receive `DragDropped { payload: Text }`.
- **Cross-application text**: where the OS drag session uses the clipboard transport format
  (GTK drags are `GdkClipboard`-backed; Win32 OLE `IDataObject` with `CF_UNICODETEXT`; Cocoa
  `NSPasteboard` strings), text written by the source must also be pasteable after the drag -
  the contract aligns the drag payload with `set_clipboard_text` vocabulary, so an app's drag
  and clipboard paths never disagree on encoding (UTF-8 internally, `cf_unicodetext` on Win32
  as B-053 ships).
- **Bounded:** large texts follow the clipboard convention (no artificial limit is promised
  until measured; the implementation must document its bound rather than silently truncate).

### 4.2 Custom MIME payloads

- `DragPayloadKind::Custom { mime }` with a normalized lowercase mime string
  (`application/x-native-gui-row-ids` is the reserved family for library-defined formats;
  apps may define their own `application/vnd.*`).
- Delivery carries bounded bytes (`DragPayload::Custom`); the contract documents the size cap
  the implementation enforces (proposed: 8 MiB per payload) and refuses oversize at set time
  instead of truncating.
- Cross-application custom MIME is capability-gated per platform: GTK and Cocoa expose
  registered pasteboard/atom types naturally; Win32 requires OLE `RegisterClipboardFormat` +
  a bounded `IDataObject`. Until a platform proves the mapping, its identifier is
  `drag_custom_mime` and the capability flag stays false.

### 4.3 Drag-session lifecycle (see 3.2 rules)

Additionally: a session started from a widget that is removed mid-drag must emit exactly one
`DragCancelled` (Mock fixture injects the removal at a scripted phase; native lanes mirror it).
Backend failure paths (e.g. Win32 OLE returning an error) surface as `DragCancelled
{ BackendFailed }`, not as a silent dead session.

### 4.4 Drop feedback

Targets declare accepted kinds; the library maps acceptance to the platform effect (cursor,
highlight) on backends that support it. Where feedback is unsupported, the events still flow
(`DragEntered`/`DragMoved`/`DragExited`) so applications can render in-window feedback; the
capability note must state that the OS cursor shows the platform default.

### 4.5 Per-backend capability matrix (targets, not evidence)

`T` = implementation target, `G` = typed gate (planned refusal), `-` = structurally out of v0.

| Payload / feature | Mock | Win32 | GTK4 | Cocoa |
|---|---|---|---|---|
| row payloads (shipped) | T (state) | T | T | T (bridge exists; runtime Mac-gated) |
| file paths (shipped) | T | T | T | **fix stub: bridge or `drag_file_drop` gate** |
| in-app text | T | T | T | T |
| cross-app text | T (model) | T (OLE `IDataObject`, Windows lane) | T (`GdkClipboard`) | T (NSPasteboard; runtime Mac-gated) |
| custom MIME | T (model) | T bounded (registered format) | T | T (runtime Mac-gated) |
| session lifecycle events | T | T | T | T |
| drop feedback (cursor) | T (recorded) | T | T | T (Mac-gated verification) |
| drag preview (`ImageResourceId`) | T (recorded fixture) | T (image list/IDragSourceHelper or gate) | T (`DragSource::set_icon`) | T (`NSDraggingItem`) |
| cross-app on GTK without compositor quirks | n/a | n/a | T **verify** | n/a |

Evidence rules mirror the rest of the project: Mock tests for the full model; Win32 runtime
evidence on the Windows host; GTK runtime evidence under Xvfb; Cocoa compile-lane evidence
here plus Mac runtime evidence on the Mac lanes. A flag may only be raised with its lane's
evidence; until then the setter refuses with the identifier.

## 5. Implementation plan (Mock first)

- **Phase 1 - vocabulary + Mock:** payload/session/preview types; `Ui::set_drag_source` /
  `set_drop_target`; Mock fixture to script a full session (start -> enter -> move -> drop or
  cancel, per phase, with removal injection); typed-refusal tests per identifier; event
  exactly-once tests. Exit: `cargo test` green; existing row/file consumers untouched.
- **Phase 2 - GTK4:** text + custom MIME through `GdkContentProvider`; enter/move/leave/feedback
  through `DropTarget` motion signals; preview through `DragSource::set_icon` once
  `ImageResourceId` exists (otherwise gate); WSL/Xvfb evidence.
- **Phase 3 - Win32:** in-app text first, then a bounded OLE session (registered custom format +
  `CF_UNICODETEXT`) for cross-app; preview via the platform drag-image path or explicit gate;
  Windows runtime evidence.
- **Phase 4 - Cocoa:** NSPasteboard-backed text/custom types + `NSDraggingItem` preview on the
  existing NSTableBridge surface; **fix the `set_file_drop_target` silent stub** (bridge or
  typed refusal); compile-lane evidence, runtime Mac-gated.
- **Phase 5 - docs/examples:** `docs/reference/widget-reference.md` drag-and-drop section, a headless
  walkthrough example exercising a text drop and a cancelled session; capture needs recorded
  for the capture lane (captures belong to that lane).
- Dependency note: the preview half should land after or together with the `ImageResourceId`
  decision; B-125 (typed Canvas image resources) is the natural home - the implementation row
  must state explicitly whether it consumes B-125's type, ships a preview-only subset first, or
  waits.

## 6. Acceptance criteria (traceable to B-162)

1. **Text + custom MIME beyond the file-URI path:** Mock scripts a text drop and a custom-MIME
   drop end to end; at least one native backend carries each across the OS boundary with lane
   evidence; unsupported combinations return their typed identifier.
2. **Drag-preview image resource:** a preview set from an `ImageResourceId` renders on the
   proving backends; unsupported backends refuse with `drag_preview`; no path-string smuggling.
3. **Drag-session lifecycle:** exactly-once terminal events, `drag_busy` arbitration, and
   cancellation reasons each covered by a Mock test, including mid-drag source removal.
4. **Drop feedback:** target-declared effects reflect in the platform cursor where supported;
   where not, events still flow and the capability notes say so.
5. **Per-backend gating stated:** the section 4.5 matrix is updated to evidence statuses as
   lanes land; the Cocoa file-drop stub is either a real bridge or a typed refusal.

## 7. Boundaries (explicitly out of scope)

- Clipboard semantics (B-052/B-053 shipped; CAP-009 only aligns encodings).
- Window-level drag previews as windows (CAP-008 B-161 owns transient windows; previews are
  drag images, not windows).
- OS drag-session UI beyond preview images (snap areas, spring-loading folders, drag-to-tab).
- Image codec expansion (B-175) and the full Canvas resource surface (B-125) beyond the shared
  `ImageResourceId` identity.
- File *copy* outcome automation: the library reports payloads; apps perform the file work
  (the file manager's `move_paths_to` pattern stays app-side).

## 8. Open questions and risks

1. **`ImageResourceId` ownership** - reconcile with B-125's `CanvasImageId` before Phase 2 so
   the project does not ship two image identities (flagged in 3.4).
2. **Win32 OLE session cost** - a real `IDropSource`/`IDataObject` implementation is the
   largest native chunk; the fallback (in-app text only, cross-app gated with `drag_text`) is
   an acceptable bounded first cut if runtime evidence shows compositor/COM edge cases consume
   the lane budget.
3. **GTK string-vs-custom drag migration** - current row drags serialize indices into a STRING
   provider; moving to typed MIME must keep the B-047 events intact for existing consumers.
4. **Feedback ergonomics** - whether target-declared effects need a per-position callback
   (move-between-zones highlighting) or the static accept-list suffices; decide with the first
   real consumer (the file manager's row-into-folder flow is the natural pilot).
