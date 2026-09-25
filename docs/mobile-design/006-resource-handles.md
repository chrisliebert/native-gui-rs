# MOB-DESIGN-006 — Resource and document-handle contract

> **Status:** design only. No resource API exists; handles, grants, and events
> described here are unimplemented.
>
> **Backlog row:** `B-137` — MOB-DESIGN-006 resource and document-handle contract.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 (MOB-C07 —
> document open/save, opaque resource access, cancellation, parent lifecycle;
> the "`FileChooserDialog` → opaque resource handle" adapted row; "`ResourceHandle`
> abstracts Android content URIs and iOS security-scoped URLs; shared application
> code must not assume that a selected document is a filesystem path"), section 5
> (resource lifetime debt), section 6 item 6 (no raw host objects in the portable
> prelude), section 8 (Y2 Q3/Y4 Q2 resource gates).
>
> **Sibling designs:** `001-crate-and-host-layout.md` (`src/mobile/resources.rs`),
> `002-lifecycle-state-machine.md` (host states, shutdown closes grants),
> `003-desktop-runner-split.md` (`MobileHostBackend` — extended additively here),
> `004-viewport-and-units.md`, `005-capability-contract.md` (`mob.c07.*` ids and
> refusal rules). Lane L8: B-139 (marshaling of the picker result), B-140 (Mock
> resources), B-141/B-142 (document-provider integration), B-143 (scenarios).

## 1. Scope

Defines the opaque handle type, its ownership semantics, the operation set, the
validity scope, URI/path separation, security-scoped lifetime, cancellation,
persistence policy, serialization prohibition, and the `SelectionChanged`
replacement event for document providers.

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | `ResourceHandle` is **pure portable data**: `ResourceId` + display metadata + a release sink. It never contains a URI, path, `JNI` reference, `Activity`, `UIView`, or Objective-C object. Native accessors live behind the backend (host-private). | The row's acceptance: no native object may be retained in shared Rust state. |
| D2 | Handles are **`Clone + Send + Sync`**; clones share one grant. `PartialEq` is identity (`ResourceId`), `Debug` is redacted metadata. | `UiEvent` derives `Clone/PartialEq/Debug`, so the event payload requires these; `Send + Sync` lets background code hold handles (not call operations). |
| D3 | The grant is released when **the last clone is dropped**, on explicit `UiHost::close_resource`, or at `UiHost::shutdown` — whichever happens first. Release is **deferred**: the dropping/close call queues it; the backend performs the platform release on the UI thread at the next drain. | Never blocks or unwinds on arbitrary threads; deterministic for tests via the drain counter. |
| D4 | Explicit close **invalidates outstanding clones**: subsequent operations return `ResourceError::Released`. | The row requires unambiguous close semantics; refcount-only would make "close now" impossible. |
| D5 | Operations exist only on `UiHost` (UI thread): `resource_len`, `read_resource(offset, buf)`, `write_resource(offset, data)`, `close_resource`, plus the host-glue-facing `create_resource`. **"Open" is the picker flow itself** — there is no separate open op and no re-open after release. | Keeps every native call on the UI thread (003 §6) and matches platform pickers, where "open" is the selection act. |
| D6 | Ops are allowed in `Attached`/`Active`/`Suspended`; **refused in `Detached` with `ProviderUnavailable`** (handle stays valid; ops work again after reattach); refused after `Terminated`/`shutdown` with `Released`. | v1 keeps native access behind an attached host; relaxing the detached case later is an additive capability (`mob.c07.resource_detached_access`, OQ-2). |
| D7 | **URI/path separation (normative ban):** no portable API returns or accepts a filesystem path or a raw URI; `ResourceHandle` implements no `AsRef<Path>`/`TryFrom<&str>` conversions; backends may offer such access only in backend-specific extension crates (plan section 6 item 6). | The plan's explicit prohibition; Android content URIs and iOS security-scoped URLs are not paths. |
| D8 | **Serialization prohibition:** `ResourceHandle` and `ResourceId` deliberately implement **no** serde traits; persisting them is a compile error, not a runtime mistake. Across process death a handle is gone; the app re-prompts or stores a content copy via `data_dir`. | The row requires the prohibition; the compiler is the enforcement. |
| D9 | Picker cancel reports the same event shape as success, with `resource: None`; there is exactly one `ResourceSelected` per picker activation. | Mirrors the existing `ColorSelected { Option<…> }`/`DialogResponse` one-shot pattern. |
| D10 | Mock resources are in-memory byte buffers with injectable mode (read-write / read-only) and observable counters; all fixtures run with default features. | The row's Mock fixtures; B-140 owns the harness. |

## 3. Types (`src/mobile/resources.rs`)

```rust
/// Monotonic per-UiHost handle identity (never reused).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ResourceId(pub u64);

/// Provider-supplied metadata captured at mint time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceInfo {
    pub display_name: String,           // e.g. "Report.pdf"; shown to the user
    pub read_only: bool,
    pub content_type: Option<String>,   // MIME-style hint, never a platform type
}

/// The portable document handle. Plain data + release sink (D1/D2).
#[derive(Clone)]
pub struct ResourceHandle { /* Arc<ResourceInner> */ }

impl ResourceHandle {
    pub fn id(&self) -> ResourceId;
    pub fn display_name(&self) -> &str;
    pub fn is_read_only(&self) -> bool;
    pub fn content_type(&self) -> Option<&str>;
}
impl std::fmt::Debug for ResourceHandle { /* id + name + read_only; no sink internals */ }
impl PartialEq for ResourceHandle { /* identity by ResourceId */ }
impl Eq for ResourceHandle {}

/// Operation-level failure taxonomy (carried inside GuiError, §5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResourceError {
    /// The provider refused the operation; `write` distinguishes the direction.
    PermissionDenied { write: bool },
    /// The grant is closed (explicit close, last-drop, or shutdown) (D3/D4).
    Released,
    /// Offset/range invalid for the resource length.
    InvalidRange,
    /// No attached host in this state (D6); the handle itself is still valid.
    ProviderUnavailable,
    /// Provider I/O failure; message is for logs (kept textual to stay Clone/Eq).
    Io { message: String },
}
```

Release sink rules: the sink is `Send + Sync`, **must not keep the host alive**
(captures a weak handle or an atomic flag), and must be non-blocking (queue and
return). If the host is gone, the sink is a no-op — `shutdown` has already closed
outstanding grants.

## 4. Ownership, clone, and drop (normative)

1. Mint: `UiHost::create_resource(info)` assigns the next `ResourceId`, calls
   `MobileHostBackend::resource_register(id, &info)`, and returns the first
   handle. Only host glue (picker resolution) and Mock injectors mint in
   production flows.
2. Clone: cheap; both clones read/write the same provider grant.
3. Last drop: queues the release (D3). Dropping elsewhere than the UI thread is
   safe and never blocks.
4. `close_resource(&handle)`: queues the release immediately **and expires all
   clones** (D4); later ops on any clone return `Released`; a second
   `close_resource` on the same id is an absorbed no-op (`Ok(())`).
5. `shutdown`: expires every live grant and drains the release queue before
   returning; diagnostics must read `live == 0, pending_release == 0`.
6. Diagnostics: `ResourceDiagnostics { live: usize, minted: u64, released: u64,
   pending_release: usize, sink_noops: u64 }` exposed via `UiHost::diagnostics()`.

## 5. Operations and backend hooks

`MobileHostBackend` (003 §3.3) is extended **additively** with defaulted refusals;
a backend that does not implement resources keeps compiling and refuses with
`GuiError::UnsupportedCapability("mob.c07.resource_handle")` (005 D6):

```rust
pub trait MobileHostBackend: Backend {
    // … host_attach / host_detach / drain_queued_events from 003 …

    fn resource_register(&mut self, id: ResourceId, info: &ResourceInfo) -> GuiResult<()> {
        Err(GuiError::UnsupportedCapability("mob.c07.resource_handle".into()))
    }
    fn resource_release(&mut self, id: ResourceId) -> GuiResult<()> { /* refusal, same id */ }
    fn resource_len(&mut self, id: ResourceId) -> GuiResult<u64> { /* refusal */ }
    fn read_resource(&mut self, id: ResourceId, offset: u64, buf: &mut [u8]) -> GuiResult<usize> { /* refusal */ }
    fn write_resource(&mut self, id: ResourceId, offset: u64, data: &[u8]) -> GuiResult<usize> { /* refusal */ }
    fn resource_expire(&mut self, id: ResourceId) -> GuiResult<()> { /* refusal */ }
}
```

`UiHost` surface (UI thread; refuses before any native call, 002 §5 policy):

```rust
impl<B: MobileHostBackend> UiHost<B> {
    /// Host-glue-facing mint (picker resolution); see D5.
    pub fn create_resource(&mut self, info: ResourceInfo) -> GuiResult<ResourceHandle>;
    pub fn resource_len(&mut self, handle: &ResourceHandle) -> GuiResult<u64>;
    /// Reads up to `buf.len()` bytes; returns bytes read (0 == EOF).
    pub fn read_resource(&mut self, handle: &ResourceHandle, offset: u64, buf: &mut [u8]) -> GuiResult<usize>;
    pub fn write_resource(&mut self, handle: &ResourceHandle, offset: u64, data: &[u8]) -> GuiResult<usize>;
    pub fn close_resource(&mut self, handle: &ResourceHandle) -> GuiResult<()>;
}
```

Check order for every op: **UI-thread assertion (003 §6) → host state (D6) →
handle validity (D4/D5) → range/permission → native call.** Refusals are
transactional and never panic. `resource_len` on a released handle returns
`Released`; ranges beyond EOF return `InvalidRange` (no partial writes to
unknown offsets); `read_resource` with an empty buffer returns `Ok(0)`.

The picker result reaches shared code **only** as a handle through the event in
§7; the native URI/URL stays inside the host glue and the backend's registry
(D1). B-139 owns the exact ABI of the mint call.

## 6. Validity scope matrix

| Host state | `create_resource` | `read`/`len`/`write` on a live handle | Close/release drain |
|---|---|---|---|
| `Created` | reject (`IllegalLifecycle`, 002) | reject (`IllegalLifecycle`) | queued releases drain at attach |
| `Attached` / `Active` / `Suspended` | allowed | allowed | drained at `pump`/`deliver_event` |
| `Detached` | reject (`ProviderUnavailable`, D6) | reject (`ProviderUnavailable`); handle stays valid | drained on reattach or shutdown |
| `Terminated` | reject (`HostTerminated`) | reject (`Released`) | `shutdown` drained everything |

## 7. Event shape: `ResourceSelected` (document-provider replacement)

```rust
// New UiEvent variant (additive; UiEvent is not #[non_exhaustive], so this is
// a pre-1.0 breaking addition — landed with the mobile substrate change set).
ResourceSelected {
    widget_id: WidgetId,
    /// `None` = the user cancelled the picker.
    resource: Option<ResourceHandle>,
},
```

Rules:

1. Mobile backends emit `ResourceSelected` for document-provider widgets
   (`FileChooserDialog` on the mobile profile) and **never** emit path-based
   `SelectionChanged` for them. Desktop keeps `SelectionChanged` unchanged — this
   is exactly the plan's "Adapted" tier for `FileChooserDialog`.
2. Exactly one `ResourceSelected` per picker activation, accept or cancel
   (mirrors `ColorSelected`); cancel carries `None` and no handle is minted.
3. `ResourceError` and `GuiResult` are not part of the event: picker failure to
   present is a host/glue concern; a refusal from `create_resource` surfaces to
   the glue (which reports it through platform diagnostics) and produces a
   `None` event.
4. Apps that ignore a delivered handle leak the grant until `shutdown`; the
   diagnostics `live` counter is the leak signal, and B-143 may gate an example
   on holding zero stray grants.
5. Derives: `UiEvent: Debug + Clone + PartialEq` stays satisfied via §3's manual
   impls; `ResourceHandle` is `Send + Sync` (D2) so queueing the event is safe.

## 8. Security-scoped lifetime, cancellation, persistence

- **Lifetime:** the grant lives from mint to release (D3) and is **process-scoped
  in principle** (Android URI grants, iOS security scope both survive
  background/detach within the process) but **host-attached in practice for v1
  operations** (D6). `shutdown` guarantees release; nothing outlives the process.
- **Cancellation:** (a) picker cancel = `ResourceSelected { resource: None }`;
  (b) chunked reads/writes are cooperative — stop calling; (c) async read
  requests (worker threads) are B-138's territory and need operation IDs; a
  future `cancel_resource_op` is out of scope here (OQ-2).
- **Persistence/bookmark policy:** v1 handles are **not persistable** (D8);
  `takePersistableUriPermission`-style bookmarks and iOS bookmark data are a
  later, explicitly gated capability (`mob.c07.bookmarks`, additive to 005's
  registry) — the app's alternative today is copying content into `data_dir`.
- **Security posture:** the app never receives raw grants; a malicious/ignored
  handle cannot be forged (ids are minted, never parsed from strings); the
  backend registry is the only authority on what a `ResourceId` may touch (it is
  a lookup key, not a capability token that survives serialization).

## 9. Mock in-memory resources and fixtures (B-140 harness; expectations frozen here)

Mock injectors (test-only surface on the Mock host):

```rust
mock.add_memory_resource("notes.txt", b"hello".to_vec(), ResourceMode::ReadWrite) -> ResourceHandle;
mock.add_memory_resource("locked.bin", b"…".to_vec(), ResourceMode::ReadOnly) -> ResourceHandle;
mock.simulate_picker_cancel(widget_id) -> ();       // queues ResourceSelected { resource: None }
mock.resource_bytes(id) -> Option<Vec<u8>>;          // assertion accessor
mock.live_resource_count() -> usize;                 // == diagnostics.live
```

| Fixture | Flow | Expected |
|---|---|---|
| R1 — pick + read | mint, `resource_len`, chunked read to EOF | bytes match; `read` at EOF returns 0 |
| R2 — write | mint read-write, write then read back | round-trip matches; `minted == 1` |
| R3 — cancel | `simulate_picker_cancel` | exactly one `ResourceSelected { resource: None }`; no handle minted |
| R4 — permission denied | write to the read-only handle | `Err(GuiError::Resource { error: PermissionDenied { write: true } })`; content unchanged |
| R5 — host-detached | read in Active, `detach`, read again, `attach`, read again | first Ok; second `ProviderUnavailable`; third Ok; handle identity unchanged |
| R6 — last-drop release | drop all clones, `pump` | `live == 0`; `released == 1`; further ops on a stale clone impossible by ownership; `mock.resource_bytes(id) == None` |
| R7 — explicit close | `close_resource` with a second clone alive, then clone op | close `Ok`; clone op `Err(Released)`; second `close_resource` absorbed `Ok` |
| R8 — shutdown | live handle at `shutdown` | `live == 0`, `pending_release == 0`; op `Err(Released)` |
| R9 — invalid range | read/write beyond EOF | `Err(InvalidRange)`; empty-buffer read `Ok(0)` |
| R10 — drop off-thread | move a handle to a worker, drop it there, drain on UI thread | no panic; release counted after drain; `UiHost` untouched from the worker (`!Send` assertion holds) |

Acceptance mapping: R1-R5/R7 prove "valid only under the documented scope";
D7 plus the absence of path/URI APIs proves "cannot be treated as a filesystem
path"; D1 plus R6/R8/R10 prove no native object is retained by shared state
(Mock holds the bytes backend-side, keyed by id).

## 10. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Should `resource_len` be cached in the handle (metadata) to avoid a native call, or always queried? (Chosen: always queried; content may change underneath.) | B-110 |
| OQ-2 | Detached reads (`mob.c07.resource_detached_access`) and async read/cancel via B-138 operations — bundle into one follow-up RFC? | B-138/B-110 |
| OQ-3 | Bookmark/persistence RFC (`mob.c07.bookmarks`): Android persisted grants vs iOS bookmark data; schema-free, handle-minted-from-bookmark flow. | B-115 |
| OQ-4 | `content_type` provenance: provider-supplied MIME vs platform guess; normalization responsibility. | B-141/B-142 |
| OQ-5 | Bulk/streaming writes (large documents): chunk-only in v1 or a writer facade? | B-110 |

## 11. Cross-dependencies

- **002:** state gating (D6) uses its transition rules; `shutdown` gains the
  "live == 0" guarantee; F-fixtures extend to R-fixtures.
- **003:** `MobileHostBackend` extension (six defaulted methods); UI-thread
  assertion and `!Send` host rules apply unchanged; `UiProxy` is the only
  cross-thread path.
- **005:** `mob.c07.resource_handle` is the refusal id for every defaulted hook;
  tier movement follows its §9 rule.
- **B-108/B-113:** host glue mints via `create_resource` and keeps the native
  accessor; their file plans own the platform bookkeeping.
- **B-110/B-115:** document-provider integration, persisted-grant policy, and
  picker UX (adapted `FileChooserDialog`).
- **B-139:** ABI for mint (`create_resource` inputs/outputs) and event delivery.
- **B-140:** Mock injectors and R1-R10.
- **B-143:** scenario IDs consuming R1-R10 and the adapted picker row.
- **Desktop:** untouched — path-based `SelectionChanged`, clipboard, and
  `data_dir` behavior stay exactly as they are.
