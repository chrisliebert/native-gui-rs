# MOB-DESIGN-008 - Native Host Bridge ABI RFC

| Field | Value |
|---|---|
| Item | B-139 (MOB-DESIGN-008) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` section "Local hypothesis and disconfirming check" (B-105 spike), "What portable mobile means" rule 4 (host-private), section 5 strategic debt (hand-written glue first; generated bindings only after both prototypes), Bet 2 key assumption (thin JNI host) |
| Depends on | B-132 (crate/package layout, L7), B-133 (lifecycle state machine, L7), B-138 (proxy and operation IDs, this lane), B-137 (resource handles, L7), B-069 (`OperationId`/`DecisionToken`) |
| Related rows | B-105 (dual-host spike implements the v1 subset), B-140 (simulates the same buffers), B-141/B-142 (host plans realize the platform sides), B-143 (conformance scenarios) |

This RFC freezes the ABI between the shared Rust core and the thin Android
(Kotlin/JNI) and iOS (Swift/Objective-C) hosts. It chooses the callback
direction, the marshaling format for every data type, the reference and
ownership rules, the containment policy, symbol visibility, versioning, and
the boundary between hand-written and generated glue. No code lands in this
row; the B-105 spike implements the v1 subset of this contract.

Sibling documents `001-crate-and-host-layout.md` (B-132) and
`002-lifecycle-state-machine.md` (B-133) landed 2026-09-24; this file is
reconciled against them: artifact names (`libnative_gui_mobile.so` staged by
`cargo-ndk`; a `staticlib` assembled into `NativeGui.xcframework`),
hand-written `extern "C"` symbols with the `ngrs_*` prefix plus an
`ngrs_mobile_abi_version()` startup check (001 section 6), and
`HostGeneration`/`AttachToken`/`UiHost` terminology (002). Kotlin and
Swift/Objective-C class names used below (`NgrsHost`, `HostAdapter`,
`NGRSHostAdapter`) are placeholders: the class lists are owned by
B-141/B-142, while the function, buffer, and symbol shapes are this row's
contract.

---

## 1. Scope, goals, non-goals

**Goals:** one bridge design for both hosts; coarse-grained (one call per
event batch, never per property); data-only (no native objects in either
direction); fail-closed (unknown input is a typed error, never a silent
no-op); auditable (a checklist can find every retained handle).

**Non-goals:**

- No stable ABI promise beyond the major-version rules in section 9.
- No native view/handle passing in either direction: hosts address widgets by
  the stable `WidgetId` u64; the host adapter owns the `View`/`UIView`
  registry (plan section 5, "stable widget IDs vs host recreation").
- No callback function pointers crossing the boundary in v1: both directions
  are single entry points receiving encoded batches (section 3).
- No binding generator in v1 (section 10); no `uniffi`-style surface.
- No promise of identical opcode sets on both hosts at once: each opcode
  table row names its platform availability and its profile (spike/core/later).

---

## 2. Callback direction decision

**Decision: two push-only directions through one encoder/decoder pair.**

| Direction | Transport | Entry point | Contents |
|---|---|---|---|
| Host to Rust (inbound) | one encoded batch per call | Android: `NgrsHost.nativeDispatch(handle, byte[])`; iOS: `ngrs_host_dispatch(handle, bytes, len)` | lifecycle transitions, native control events, operation completions, resource results, policy decisions, host-reported errors |
| Rust to host (outbound) | one encoded batch per call | Android: `HostAdapter.applyBatch(byte[])` (a Kotlin interface implementation passed at create); iOS: `- [NGRSHostAdapter applyBatch:]` (an Objective-C protocol implementation passed at create) | widget create/attach/property/remove operations, alert/document requests, resource requests, diagnostics, shutdown |

Properties that follow from this choice:

1. **No callbacks cross the boundary.** There is no host function pointer
   invoked by Rust and no Rust function pointer invoked by the host beyond the
   three or four fixed session entry points. This removes the classic
   callback-lifetime class of bugs (who owns the closure, on which thread may
   it run, what happens after teardown).
2. **Correlation, not callbacks, for async work.** Anything that completes
   later (dialog accepted, document chosen, read finished) is correlated by
   the B-138 `OperationId`: Rust sends a request opcode carrying the id, and
   the host reports the outcome as an inbound `OperationCompleted` /
   `ResourceResult` record with the same id. Rust validates the id against
   pending operations at drain time; stale ids are counted and dropped (B-138
   section 5.2) - the ABI therefore needs no cancel message for stale work.
3. **Direction is explicit in the batch header,** so a mis-delivered buffer is
   rejected as `E_DIRECTION` instead of misparsed.
4. **The same codec serves the Mock simulator.** B-140 feeds hand-encoded
   inbound batches to the Rust decoder and inspects outbound batches as bytes;
   no Android or iOS SDK is needed to test the bridge (golden vectors,
   section 10.3).

### 2.1 Sequence - inbound (host to Rust)

```mermaid
sequenceDiagram
    participant MA as MainActivity (Kotlin)
    participant HA as HostAdapter (Kotlin)
    participant JN as JNI boundary
    participant RS as Rust session (ngrs_host_dispatch)
    participant HC as Rust host contract (B-133)
    participant UI as Ui application (B-138 drain)

    MA->>HA: click / text change / lifecycle callback (main thread)
    HA->>HA: encode batch: header(magic, abi, kind=inbound, count, len)
    HA->>JN: nativeDispatch(handle, byte[])
    JN->>RS: JNIEnv + jbyteArray (copied to Vec<u8>, local ref released)
    RS->>RS: validate header, version, structure (atomic)
    loop each record
        RS->>RS: decode opcode, apply in order or stop at first failure
    end
    RS->>HC: lifecycle records -> state machine
    RS->>UI: widget records -> UiEvent queue (drained on UI thread)
    RS-->>JN: i32 status (0 ok / first-failure index / negative reject code)
    JN-->>HA: jint
    HA-->>MA: log on failure only
```

### 2.2 Sequence - outbound (Rust to host)

```mermaid
sequenceDiagram
    participant UI as Rust Ui drain (UI thread)
    participant BE as Rust mobile backend
    participant CO as Rust codec
    participant JN as JNI / ObjC call
    participant HA as HostAdapter (Kotlin / ObjC)
    participant NW as native widget registry

    UI->>BE: apply batch (create/set/attach/remove)
    BE->>CO: coalesce into one outbound batch
    CO->>JN: applyBatch(bytes) (main thread only)
    JN->>HA: Kotlin byte[] / NSData
    HA->>HA: validate header + decode records
    HA->>NW: apply each op to View / UIView (main thread)
    HA-->>JN: i32 status (0 / first-failure index / negative code)
    JN-->>CO: status
    CO-->>BE: record outcome; failures surface as typed GuiError
```

---

## 3. Wire format (v1)

**One versioned binary format, little-endian, used in both directions.** The
format is hand-written on both sides in v1 (section 10). No JSON/bundle
payloads on the ABI path; a JSON dump mode may exist for diagnostics only.

### 3.1 Batch header (16 bytes)

| Offset | Size | Field | Value |
|---|---|---|---|
| 0 | 4 | `magic` | `0x4E475253` ("NGRS" LE) |
| 4 | 2 | `abi_version` | current `1` |
| 6 | 1 | `kind` | `1` = inbound, `2` = outbound |
| 7 | 1 | `flags` | bit 0 reserved for `is_reply`; all other bits 0 |
| 8 | 4 | `count` | number of records, 0..=4096 |
| 12 | 4 | `payload_len` | bytes after the header; total batch <= 1 MiB |

### 3.2 Record framing

Each record is `u8 opcode`, `u16 record_flags` (0 in v1), `u32 record_len`,
then the payload. Unknown opcodes are a validation failure (fail-closed), not
a skip.

### 3.3 Scalar encodings (marshaling table)

| Type | Encoding | Notes |
|---|---|---|
| bool | `u8` 0/1 | values other than 0/1 are malformed |
| integer ids (widget, operation, resource handle, generation) | `u64` LE | `WidgetId.0`, `OperationId.0`, `ResourceHandle` token, `HostGeneration` |
| counts / indexes | `u32` LE (count), `i64` LE (index) | -1 allowed for "no selection" |
| numeric values (slider/spin) | `i32` LE | matches `Ui::set_value` |
| float values (geometry, viewport) | `f64` LE (IEEE-754) | logical units per B-135; never pixels |
| **string** | `u32 byte_len` + UTF-8 bytes (no NUL) | invalid UTF-8 rejects the batch (`E_MALFORMED`); empty string is valid; max 256 KiB |
| **string array** | `u32 count` + count x (string) | e.g. DataList items |
| **row array** (grid rows, later profile) | `u32 rows` + rows x (string array) | - |
| **color** | `u32` `0xRRGGBBAA` LE, straight (non-premultiplied) alpha | exact bytes of `Rgba` as stored by the shared model; hosts convert to their native color space at the edge |
| **lifecycle record** | opcode + `u64 generation` + per-event payload | generation is the B-133 `HostGeneration` at emission |
| **viewport metrics** | `f32` `size.width`, `f32` `size.height`, `f64` `scale_factor`, `u8` `orientation`, `f32` x4 `safe_area` in **top/right/bottom/left order**, `u8` `keyboard.visible`, `f32` `keyboard.height`, `u8` x2 `size_classes` (horizontal, vertical) | only in `HostAttached`; field order and units follow 004 section 4 exactly (004 OQ-2 answered: insets order is the ABI order) |
| **error** | `i32 code` + `u16 capability_len` + capability string + string message | codes in section 6 |
| **resource reference** | `u64 handle` + string `display_name` + string `mime` | no bytes on the ABI; content flows via chunked ops (section 5.4) |
| **decision** | `u64 operation` + `u8 allowed` | answers a B-069 `DecisionToken`; default-deny on timeout stays in Rust |

### 3.4 Opcodes

Ranges: `0x00-0x7F` inbound, `0x80-0xEF` outbound, `0xF0-0xFF` reserved for
diagnostics. Numbers are never reused; new opcodes are appended.

Inbound (host to Rust):

| Opcode | Name | Payload | Profile |
|---|---|---|---|
| `0x01` | `LifecycleHostAttached` | generation + viewport metrics | spike |
| `0x02` | `LifecycleResumed` | generation | spike |
| `0x03` | `LifecycleSuspended` | generation | spike |
| `0x04` | `LifecycleHostDetached` | generation | spike |
| `0x05` | `LifecycleMemoryWarning` | generation | core |
| `0x06` | `LifecycleTerminating` | generation | spike |
| `0x10` | `WidgetClicked` | widget | spike |
| `0x11` | `WidgetTextChanged` | widget + string | core |
| `0x12` | `WidgetTextSubmitted` | widget + string | core |
| `0x13` | `WidgetSelectionChanged` | widget + index + string | core |
| `0x14` | `WidgetToggled` | widget + bool | core |
| `0x15` | `WidgetValueChanged` | widget + i32 | core |
| `0x16` | `WidgetClosed` | widget | spike |
| `0x20` | `OperationCompleted` | operation + `u8 ok` + error + message | core |
| `0x21` | `ResourceResult` | operation + resource reference + error | later |
| `0x22` | `ResourceChunk` | operation + `u64 offset` + `u32 len` + bytes | later |
| `0x30` | `HostError` | error | spike (diagnostics) |
| `0x31` | `DecisionResponse` | decision | core |

Outbound (Rust to host):

| Opcode | Name | Payload | Profile |
|---|---|---|---|
| `0x80` | `WidgetCreate` | widget + `u16 kind` + `u32 flags` + optional string | spike |
| `0x81` | `WidgetAttach` | parent + child | spike |
| `0x82` | `WidgetSetText` | widget + string | spike |
| `0x83` | `WidgetSetEnabled` | widget + bool | core |
| `0x84` | `WidgetSetVisible` | widget + bool | core |
| `0x85` | `WidgetSetChecked` | widget + bool | core |
| `0x86` | `WidgetSetValue` | widget + i32 | core |
| `0x87` | `WidgetSetSize` | widget + 2 x f64 | core |
| `0x88` | `WidgetSetPosition` | widget + 2 x f64 | core |
| `0x89` | `WidgetRemove` | widget | spike |
| `0x8A` | `WidgetSetItems` | widget + string array | core |
| `0x8B` | `WidgetSetColor` | widget + color | core |
| `0x90` | `RequestPresentAlert` | operation + title + message + `u8 buttons` | core |
| `0x91` | `RequestDocumentOpen` | operation + accept mime + `u8 multiple` | later |
| `0x92` | `RequestDocumentSave` | operation + suggested name + mime | later |
| `0x93` | `ResourceRead` | operation + handle + `u64 offset` + `u32 len` | later |
| `0x94` | `ResourceWrite` | operation + handle + `u64 offset` + bytes | later |
| `0xA0` | `SessionShutdown` | `u8 reason` | spike |
| `0xF0` | `DiagnosticError` | error | spike (Rust diagnostics to host log) |

The **spike subset** (B-105 counter app) is exactly: lifecycle records,
`WidgetClicked`, `WidgetCreate` (Label/Button/Window/Container), `WidgetAttach`,
`WidgetSetText`, `WidgetRemove`, `SessionShutdown`, `HostError`,
`DiagnosticError`. Everything else waits for the profile rows.

### 3.5 Status codes

Every entry point returns `i32`:

| Return | Meaning |
|---|---|
| `0` | all records applied |
| `> 0` | 1-based index of the first record that failed at apply time; records before it were applied, later records were not attempted (explicit partial application) |
| `< 0` | batch rejected before any application: `-E_ABI_VERSION`, `-E_MALFORMED`, `-E_DIRECTION`, `-E_LIMITS`, `-E_POISONED`, `-E_PANIC` |

Structural validation (header, version, direction, framing, limits, unknown
opcodes, UTF-8) is **atomic**: any structural failure means zero records
applied. Execution failures (invalid widget id, unsupported capability) stop
at that record; detail is delivered as a `DiagnosticError`/`HostError` record
and reported through the B-138 error path (`TaskFailure::Gui`).

### 3.6 RPC surface (return-valued calls)

Batches are one-way. A small set of operations **needs a return value** and is
delivered as synchronous, main-thread RPCs instead - never from workers, never
batched. This section is the ABI for the resource mint that 006 assigns here
(006: "B-139 owns the exact ABI of the mint call") plus the matching read/
write/length/release calls.

**Inbound RPC (host glue calls Rust; one dedicated entry point):**

| Platform | Call | Returns |
|---|---|---|
| Android | `NgrsHost.createResource(handle: Long, widgetId: Long, nativeKey: Long, info: ByteArray): Long` | `>= 0`: `ResourceId`; `< 0`: `-E_*` status |
| iOS | `int64_t ngrs_resource_mint(uint64_t handle, uint64_t widget_id, uint64_t native_key, const uint8_t *info, size_t len)` | same convention |

`nativeKey` is a host-private slot id for the resolved provider object
(Android content URI, iOS security-scoped URL). It never leaves the host
layer; Rust stores it only inside the backend's resource registry keyed by
`ResourceId` (006 D1) and passes it back on the RPCs below. The legacy
`0x21 ResourceResult` batch record remains only for *one-shot* completion
reports without return values; new resource flows use the mint RPC.

**Outbound RPC (Rust backend calls host adapter; synchronous):**

| Adapter method (Android / iOS) | Returns | Convention |
|---|---|---|
| `resourceLength(id: Long): Long` / `- (int64_t)resourceLength:` | length or `-E_*` | `0` valid for empty |
| `readResource(id: Long, offset: Long, max: Int): ByteArray` / `- (NSData *)readResource:offset:max:` | bytes | empty = EOF at `offset`; `null/nil` = error, code from the status channel |
| `writeResource(id: Long, offset: Long, data: ByteArray): Int` / `- (int32_t)writeResource:offset:data:` | bytes written or `-E_*` | partial writes allowed; caller loops |
| `releaseResource(id: Long)` / `- (void)releaseResource:` | none | fire-and-forget; must not throw |

**Status channel (error detail for null-returning calls):** after a
`null/nil`/negative return, Rust immediately calls `lastErrorCode(): Int` /
`- (int32_t)lastErrorCode` on the same thread; the value is one of section 6's
codes. The channel is read-once per failed call and never batched. This is
the single sanctioned exception to "no return-value side channels"; it exists
because Java/ObjC array returns cannot carry a status.

RPC rules: main thread only; synchronous (the caller blocks; these are rare,
bounded operations - the 1 MiB batch cap does not apply, but hosts must cap a
single read at 64 KiB and callers loop); no RPC may be issued from inside an
`applyBatch` call (reentrancy, section 12.3); a refused RPC maps to the
matching `ResourceError` (006) or `GuiError` variant at the Rust boundary.

---

## 4. JNI reference rules (Android)

1. **`JNIEnv` is call-scoped.** Rust never stores a `JNIEnv` pointer. Each
   inbound call receives one; outbound calls obtain one for the current thread
   at call time. The JavaVM is the only process-lifetime handle.
2. **Threading.** The ABI is main-thread-only in both directions. Work on
   other threads goes through the B-138 `UiProxy`; the proxy drain (main
   thread) is the only place that may produce outbound calls. A Rust
   `debug_assert` and an audit item enforce "outbound only from the UI
   thread"; a `JNIEnv` obtained via `GetEnv` failing with `EDETACHED` is a
   bug, not a case to handle by attaching an arbitrary worker.
3. **Local references.** Inbound: the `jbyteArray` is copied to `Vec<u8>` and
   its local ref is released immediately; a `PushLocalFrame`/`PopLocalFrame`
   pair bounds locals for any exception/logging helpers. Outbound: a
   `NewByteArray` result is released before returning. No local ref is ever
   cached.
4. **Global references.** Exactly the following survive past the call that
   creates them: the `JavaVM`, the `HostAdapter` instance (a global ref), the
   `HostAdapter` class (global ref), and the cached `jmethodID`s for the
   adapter methods. All are created during `create`, released in `destroy`
   (class + instance globals deleted; `jmethodID`s are not refs). The lifetime
   table (section 7) is the checklist.
5. **Exceptions.** After every JNI call, `ExceptionCheck`; a pending Java
   exception is converted to a typed Rust error (`E_HOST_ERROR`, message from
   `Throwable.getMessage`), then cleared with `ExceptionClear`. A pending
   exception is never left across the boundary, and Rust never throws a Java
   exception (including on panic - panics become status codes).
6. **Registration.** `JNI_OnLoad` registers exactly the native methods with
   `RegisterNatives`, so Kotlin method names are decoupled from Rust symbol
   names and the exported surface stays allowlisted (section 8).

## 5. Swift/Objective-C ownership rules (iOS)

1. **Session object.** `ngrs_host_create` retains the adapter object
   (`objc_retain`); `ngrs_host_destroy` releases it (`objc_release`). The
   adapter must outlive every dispatch; the host framework guarantees it by
   owning the session for the scene's lifetime.
2. **No view pointers.** The adapter keeps `widget_id -> UIView` in its own
   registry; the ABI never carries a `UIView*`. Rust holds no Objective-C
   object other than the adapter.
3. **Autorelease pools.** Rust entry points that call into Objective-C
   (`dispatch` when emitting outbound batches, `destroy`) wrap their calls in
   an autorelease pool, because they may be invoked from contexts without one.
   Objects Rust creates for a call (`NSData` batch wrappers) are drained by
   that pool.
4. **Block/selector policy.** No blocks cross the ABI. The adapter implements
   protocol methods; Rust calls them via `objc_msgSend` (`objc2` crate) with
   selector caches created at session creation and released at destroy.
5. **Exceptions.** Objective-C adapter methods MUST be exception-free. An
   Objective-C exception crossing a Rust frame is undefined behavior and is
   treated as a host contract violation; the audit checklist (section 11)
   requires `@throw`-free adapter code and no `NSException`-raising calls in
   adapter methods, with error reporting through status codes and
   `HostError` records instead.
6. **Swift errors.** Adapter methods are non-`throws`; failures are status
   codes or `HostError` records. This keeps the C ABI free of Swift's error
   ABI.

---

## 6. Error codes

| Code | Name | Meaning |
|---|---|---|
| 1 | `E_ABI_VERSION` | header version unsupported |
| 2 | `E_MALFORMED` | framing, UTF-8, limits, or flag violation |
| 3 | `E_UNKNOWN_OPCODE` | opcode outside the known tables |
| 4 | `E_DIRECTION` | batch kind does not match the entry point |
| 5 | `E_LIMITS` | batch/record/string exceeds the caps in section 3 |
| 6 | `E_HOST_ERROR` | host-reported failure (Java exception, adapter error) |
| 7 | `E_PANIC` | contained Rust panic at an entry point |
| 8 | `E_POISONED` | session poisoned by an earlier panic |
| 9 | `E_DENIED` | a B-069 default-deny decision resolved denied |
| 10 | `E_CANCELLED` | operation cancelled (B-138) before completion |
| 11 | `E_INVALID_WIDGET` | record names a widget unknown to the portable graph |
| 12 | `E_UNSUPPORTED` | capability-gated operation; capability string present |

Every nonzero code maps to a typed Rust side (`GuiError::UnsupportedCapability`
for 12, `TaskFailureKind::Gui`/`Cancelled` for 9/10); no code path may turn a
nonzero code into a silent success.

---

## 7. Lifetime table - every retained handle

Android:

| Handle | Created | Owner | Released | Thread |
|---|---|---|---|---|
| `JavaVM*` | `JNI_OnLoad` | Rust (static) | process exit | any (static) |
| `HostAdapter` global ref | `create` | Rust session | `destroy` | main |
| `HostAdapter` class global ref | `create` (or first outbound) | Rust session | `destroy` | main |
| cached `jmethodID`s (applyBatch, log) | `create` | Rust session | not refs; stale after class unload (impossible in practice while app alive) | main |
| inbound `jbyteArray` local ref | each dispatch | JVM | before dispatch returns | caller (main) |
| outbound `jbyteArray` | each `applyBatch` | JVM | before `applyBatch` returns | main |
| runtime handle (`jlong`) | `create` | Kotlin `NgrsHost` | `destroy` | main |
| `OperationId`s | B-138 `begin_operation` | Rust `Ui` | completion/cancel (B-138) | main |
| resource handles (B-137) | mint RPC (§3.6) | Rust `ResourceHandle` | final clone drop; scope end (006 D3) | main |

iOS:

| Handle | Created | Owner | Released | Thread |
|---|---|---|---|---|
| adapter object (retained) | `ngrs_host_create` | Rust session | `ngrs_host_destroy` | main |
| selector caches | `create` | Rust session | `destroy` | main |
| `NSData` batch wrapper | each outbound call | autorelease pool of the entry point | end of call | main |
| opaque `ngrs_host_t` | `create` | Swift host | `destroy` | main |
| `OperationId`s | B-138 | Rust `Ui` | completion/cancel | main |
| resource handles (B-137) | mint RPC (§3.6) | Rust `ResourceHandle` | final clone drop; scope end (006 D3) | main |

Rule of review: a handle missing from this table is a bug in the design, not
an omission to fix silently.

---

## 8. Symbol visibility

**Android (single `cdylib`, `libnative_gui_mobile.so`, staged by `cargo-ndk`
into `jniLibs/` per 001 section 5.1):**

- Exported: `JNI_OnLoad` (fixed name per JNI), plus the Rust functions bound
  by `RegisterNatives` (they may be `pub(crate)` Rust functions with
  `extern "system"` signatures; only what `RegisterNatives` binds matters),
  including the registered version probe `nativeAbiVersion() -> jint`.
- The `extern "C"`/JNI items live in `src/backend/android.rs`; 001 D13 keeps
  `src/mobile/` free of `extern "C"`.
- Nothing else is exported: `pub extern` is allowed only for the backend's
  FFI module; CI checks with `nm -D --defined-only` against an allowlist (the
  check runs where an NDK toolchain exists - Android CI lane, tracked by
  B-106).

**iOS (a `staticlib` assembled into `NativeGui.xcframework` per 001 section
5.2):**

- Exported C symbols: `ngrs_mobile_abi_version` (the name 001 section 6
  freezes), `ngrs_host_create`, `ngrs_host_dispatch`, `ngrs_host_destroy` -
  declared in `include/ngrs_mobile.h` (hand-maintained, section 10).
- All other Rust symbols hidden; CI/lint check: `nm -gU` allowlist.

**Both:** the symbol set is part of the ABI contract. Adding a symbol is a
minor-version change; changing a signature is major (section 9).

## 9. Versioning and ABI compatibility policy

1. `NGRS_ABI_VERSION: u32 = 1`; returned by `ngrs_mobile_abi_version()` (iOS)
   / `nativeAbiVersion()` (Android) and carried in every batch header. `create` refuses on mismatch with `E_ABI_VERSION`
   (returning a null/invalid handle); `dispatch` re-verifies per batch.
2. **Major** (`2+`): any change to an existing record's layout, any function
   signature change, any semantic change to an existing opcode. Both sides
   must be rebuilt together.
3. **Minor**: new opcodes only, appended to the tables; opcode numbers never
   reused; ranges fixed per section 3.4.
4. **Fail-closed decoding:** an unknown opcode fails the batch (atomic
   validation). Silent skipping is forbidden - it would violate the "no
   silent no-op" portability rule.
5. **Skew bounds:** the AAR/XCFramework ships host and library together, so
   version skew exists only in development builds; the carried version exists
   to make such builds fail loudly, not to enable permanent mixed versions.
6. **Deprecation:** an opcode may be marked deprecated in documentation and
   stop being *sent*; it keeps being *accepted* for the remainder of the
   major, and is removed only in a major bump with a migration note.
7. **Semantic ABI:** the opcode table (with meanings and payload layouts) is
   the normative contract; the C/JNI function signatures are normative too.
   Neither may change without a major bump unless the tables say "minor".

---

## 10. Generated vs manual binding boundaries

1. **v1 is hand-written on all sides.** The opcode table in this document is
   the schema of record. Rust codec constants live in a pure-data module
   (substrate-side is allowed; 001 D13 keeps `extern "C"` items out of
   `src/mobile/`, so the FFI entry points and JNI registration live in
   `src/backend/android.rs`/`ios.rs`); the Kotlin mirror
   (`NGRSConstants.kt`) and the Objective-C header constants
   (`NGRSConstants.h`) are hand-maintained copies.
2. **Drift prevention now:** golden vectors. Rust produces canonical encoded
   batches (`.ngrb` hex files) checked into `tests/fixtures/bridge/`; Kotlin
   and Swift unit tests decode them and re-encode the same bytes; a host-side
   decode of a foreign version must fail with `E_ABI_VERSION`.
3. **Rust-side fuzzing:** the decoder is fuzzed/property-tested (no panic on
   arbitrary input, structural failures are typed, caps enforced).
4. **Codegen later:** adoption criteria - after B-105 validates both hosts,
   when the opcode count exceeds ~30, or when a drift incident is recorded.
   Generated files must be checked in with a "generated - do not edit" header
   and regenerated by a documented command; hand-written remains only for the
   host glue (adapter classes, JNI registration, Xcode/Gradle wiring).
5. **Never generated:** lifecycle adapters and packaging; they stay thin
   hand-audited glue per the plan's "thin host" rule.

---

## 11. Static audit checklist (acceptance)

Each item is a review gate for any bridge change; CI or review records the
check. This is the checklist the B-139 acceptance criterion requires.

| # | Check | How verified |
|---|---|---|
| A1 | No `JNIEnv` stored beyond a call; `GetEnv` results treated as call-scoped | grep for `JNIEnv` in the bridge module + review |
| A2 | Local references bounded (copy-and-release for inbound arrays; `PushLocalFrame` for helpers); no local ref cached | review + ASAN/`-Xcheck:jni` device run (B-141) |
| A3 | Global refs exactly those in section 7; every one released in `destroy` | lifetime table review + leak check on repeated create/destroy |
| A4 | `ExceptionCheck` after every JNI call; no pending exception crosses the boundary | review |
| A5 | Objective-C retain/release balanced for adapter and selector caches; no `UIView*` retained by Rust | review + Instruments (B-142) |
| A6 | No `@throw`/`NSException` path in adapter methods; adapter methods non-`throws` | review |
| A7 | No unwinding across FFI: every entry point wrapped in `catch_unwind`; mobile profile uses `panic = "unwind"`; panics produce `E_PANIC` + poison | build profile check + test injecting a panic (B-140) |
| A8 | No native pointers/handles in any batch (repeat of B-138 rule 2 against these specific opcodes) | decode-level review + golden-vector test |
| A9 | Symbol allowlist matches sections 8 (`nm` diff) | Android/iOS CI lanes |
| A10 | Coarse-graining: outbound batches coalesce per drain; no per-property call sites outside the batch encoder | review + batch-count assertion in B-140 tests |
| A11 | Thread rule: outbound only from the UI thread; inbound dispatch only on the main thread | debug assertions + host plans (B-141/B-142) naming call sites |
| A12 | Version carried and verified; unknown opcodes fail closed | golden-vector + fuzz tests |

---

## 12. Operational rules (coarse-graining and limits)

1. **One batch per drain/pump.** The backend coalesces all widget mutations
   produced by one B-138 drain into one outbound batch. Target: at most one
   outbound batch per UI frame; no rule requires batching *across* frames
   (latency matters more).
2. **Limits:** batch <= 1 MiB, `count` <= 4096, string <= 256 KiB, resource
   chunks <= 64 KiB. Exceeding any limit fails the batch (`E_LIMITS`) before
   mutation; the caller splits.
3. **Non-reentrancy:** the host must not call `dispatch` from inside
   `applyBatch`; Rust must not call `applyBatch` while decoding an inbound
   batch (outbound work produced during decoding is queued until the batch
   handler completes). Both sides carry a reentrancy flag + `debug_assert`.
4. **Single session per host:** v1 supports one session (one Activity root /
   one foreground scene); additional windows/scenes are future capability
   work (plan section 5 strategic debt).

---

## 13. Open questions and cross-dependencies

| # | Question / dependency | Owner |
|---|---|---|
| Q1 | Whether to use the `jni` crate vs hand-rolled `extern "system"` functions, and where the shared codec constants live (001 fixes the FFI homes: `src/backend/android.rs`/`ios.rs`; the codec itself may sit beside other shared modules or in the substrate). This RFC assumes no wrapper changes the wire format. | B-132/B-108 |
| Q2 | `HostGeneration` semantics for `LifecycleHostAttached` on first attach (generation 1 vs 0) must match B-133 exactly. | B-133 |
| Q3 | Chunked resource ops (`0x22`, `0x93`, `0x94`) must match B-137's read/write and cancellation contract before being implemented. | B-137 |
| Q4 | `RequestPresentAlert` button semantics (count vs labels) may grow; keep the record extensible via a future opcode rather than changing `0x90`. | B-143 scenario design |
| Q5 | Whether `is_reply` in the header is needed at all (correlation already uses operation ids); currently reserved, not used. | spike findings (B-105) |
| Q6 | Golden-vector location and the Android/iOS CI lanes that run `nm` allowlist checks. | B-106 |
| Q7 | Whether host-side Kotlin/Swift decoders should be generated from the table earlier than section 10.4 predicts. | spike findings (B-105) |

Cross-dependencies recorded for the tranche: B-140 encodes/decodes the same
buffers for Mock tests (no SDKs); B-141 and B-142 instantiate the hosts
(Kotlin `NgrsHost`/`HostAdapter`, Swift/Objective-C `NGRSHostAdapter`) and
name the main-thread scheduling points; B-143 turns A1-A12 and the spike
subset into conformance scenarios with evidence.

Answers recorded for sibling documents: `DesktopEventSource` naming confirmed
as chosen (003 OQ-1); insets order `top/right/bottom/left` is the ABI order
(004 OQ-2); the resource mint/read/write/length/release RPC surface in
section 3.6 is the ABI for 006's mint call; the legacy chunked resource
opcodes (`0x22`/`0x93`/`0x94`) are superseded by the RPC surface for new
flows and stay in the table only for a future asynchronous profile.
