# MOB-DESIGN-012 - Mobile Conformance Manifest and Agent Handoff

| Field | Value |
|---|---|
| Item | B-143 (MOB-DESIGN-012) |
| Status | Design complete - 2026-09-25 |
| Lane | L8 mobile design B (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` sections 2 (MOB-C01-C12 profile) and 8 (quarterly gates); the plan's Recommendation 3 ("parity by scenarios"; a support claim without a tier and scenario blocks release) |
| Depends on | B-133/002 (F fixtures), B-134/003 (fixtures), B-135/004 (V fixtures), B-136/005 (capability ids + documentation format), B-137/006 (R fixtures), B-138/007 (S scenarios), B-139/008 (ABI + audit checklist), B-140/009 (Mock host + M scenarios), B-141/010 + B-142/011 (host matrices) |
| Related rows | B-106 (implements the harness this manifest drives), B-105/B-108…B-116 (implementation rows the prompts target) |

This document is the design-time home of the **mobile conformance manifest**:
the canonical, versioned scenario registry that converts MOB-C01-C12 into
executable scenarios with a Mock oracle, Android and iOS expectations,
adapted/unsupported classification, required artifacts, and pass/fail evidence
- plus one implementation prompt per design row for the agent handoff.
**Promotion step:** when B-106 implements the harness, this content is
promoted to `docs/mobile-conformance.md` (per B-143's row text) by copying the
registry sections; the promotion is mechanical and must preserve scenario IDs
verbatim. Until then, this file is normative.

---

## 1. Scope

In scope: ID and versioning rules, classification rules, evidence format,
test-module mapping, the scenario registry (all twelve groups), the blocked
list, maintenance rules, and the eleven implementation prompts.

Out of scope: the harness implementation (B-106), the host plans' device
matrices (B-141/B-142 own their tables; the manifest references them), and any
support claim: this manifest describes *how claims are earned*, and every
scenario is unpassed until evidence exists (005 D8/D9).

---

## 2. Versioning and ID rules

1. `MANIFEST_VERSION = 1` (schema). The promoted document carries it in a
   header field; tooling may serialize the registry with this number.
2. Scenario IDs use the permanent format **`MOB-S-C<nn>-<nn>`** where the
   first number is the MOB-C group (`C01`-`C12`) and the second is the
   sequence within the group. Examples: `MOB-S-C01-01`, `MOB-S-C07-04`.
3. **IDs are never reused and never renumbered.** A semantic change to a
   scenario's assertions creates a new ID (`...-01` -> `...-012` slot or next
   free number) and retires the old one with a note; both stay listed.
4. Additive scenarios and status/evidence updates keep `MANIFEST_VERSION = 1`.
   Changing the ID grammar, the evidence schema, or classification semantics
   bumps the major version and requires a migration note.
5. Every scenario row names its **source alias** (the fixture/scenario name
   already frozen in the design docs: `F2`, `S-003`, `R5`, `M-03`, `V-3`,
   `V10`, `V-1`, ...) so nothing from the design tranche is orphaned.

## 3. Classification (mirrors 005)

| Classification | Meaning in the manifest | Evidence requirement |
|---|---|---|
| **Portable** | Same observable behavior on Mock, Android, iOS | pass on all three platforms; Mock oracle is the reference |
| **Adapted** | Intent portable; presentation follows platform convention; the manifest names the adaptation | pass on all three platforms + the adapted summary matches the platform's observed behavior ("the adaptation is the pass") |
| **Unsupported** | Refused by design or not implemented | a typed-refusal scenario: the exact `GuiError::UnsupportedCapability` payload (005) is asserted; **never** a silent no-op |

Platform overrides are allowed per row (e.g. `mob.c11.vulkan_android`:
Android gated/portable-when-present, iOS `Unsupported { OperationNotSupported }`).

## 4. Evidence format and pass/fail semantics

Each scenario run produces one JSON record (one file per platform run,
aggregated per gate):

```json
{
  "manifest_version": 1,
  "scenario": "MOB-S-C07-04",
  "platform": "mock | android | ios",
  "device": "emulator-5554 | iPhone16,1 | host",
  "os_version": "API 34 | iOS 18.0 | -",
  "backend_version": "0.1.0+ngrs_abi1",
  "result": "pass | fail | blocked | skipped",
  "artifacts": [{ "kind": "log|json|screenshot|video", "path": "target/conformance/..." }],
  "run_at": "2026-…",
  "notes": ""
}
```

Rules:

1. `pass` requires the scenario's observable to be asserted by a test
   (not by human observation) except where the row explicitly lists a
   screenshot artifact (adapted rows); a screenshot alone is never a pass.
2. `blocked` must name the blocking row id; a scenario may not stay `blocked`
   once its row lands (stale blocks are a release-gate failure).
3. A **gate** is a named set of scenarios (section 10); a gate passes only
   when every included scenario is `pass` on every platform the gate covers.
4. Tier movement (005 section 9) requires the scenario's evidence attached to
   the same change that moves the tier.
5. Kill criteria are scenario-level (section 7 tables) and gate-level
   (section 10); a fired kill criterion stops the covered work and reopens
   the design (e.g. plan Bet 1's "freeze backend work" rule).

## 5. Test-module mapping (one-to-one rule)

| Platform | Module | Naming |
|---|---|---|
| Mock | `tests/mobile_conformance/` (one file per group: `c01_lifecycle.rs`, …, `c12_distribution.rs`) | one `#[test] fn mob_s_c01_01_…()` per scenario; the function name is the lowercased ID + slug |
| Android | `mobile/android/nativegui/src/androidTest/kotlin/…/ConformanceC01Test.kt` (+ unit-test variants for decoder rows) | one test method per scenario, named after the ID |
| iOS | `mobile/apple/NativeGui/Tests/NativeGuiHostTests/ConformanceC01Tests.swift` | one XCTest method per scenario, named after the ID |

Every scenario maps to **exactly one** module per platform; the manifest row
names the module. Splitting or merging tests requires the same change to
update this mapping (acceptance requirement: one-to-one).

---

## 6. Registry

Column key: **Source** = design fixture alias; **Blocked by** = row that must
land before the scenario can pass (all rows are `blocked` today; the
substrate rows B-134-B-139 unblock Mock execution first); **Kill** = the
scenario-level stop condition. Evidence column lists required artifacts.

### 6.1 MOB-C01 - host lifecycle (`c01_lifecycle`)

| ID | Source | Setup / action | Observable (Mock oracle; Android/iOS expectation unless noted) | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C01-01 | F1, V-1 | new host; boot/attach (metrics) | states Created->Attached; callbacks `build`, `HostAttached(gen1)`; `build_count == 1` | shutdown | JSON + log | build twice or missing callback | substrate |
| MOB-S-C01-02 | F3, V-4 | resume; suspend; resume | state order Active/Suspended/Active; events during Suspended dropped+counted (002 F3) | resume+shutdown | JSON | events queued or lost differently per platform | substrate |
| MOB-S-C01-03 | F6 | call resume in Created; second attach in Attached | `IllegalLifecycle` each; state unchanged; `rejected_calls` +1 | shutdown | JSON | reject mutates state or panics | substrate |
| MOB-S-C01-04 | F7 | duplicate resume/suspend/detach | absorbed; `absorbed_duplicates` +1; no callback | shutdown | JSON | duplicates deliver callbacks | substrate |
| MOB-S-C01-05 | F10 | memory_warning in Active / Detached / Created | callback / absorbed / rejected per 002 table | shutdown | JSON | wrong classification per state | substrate |
| MOB-S-C01-06 | F8, V-7 | terminate; shutdown; post after | one `Terminating`, one `finish`; posts `Closed`; no callbacks after | - | JSON + log | any callback or native call after teardown | substrate |
| MOB-S-C01-07 | F11 | app returns `AppFlow::Exit` | `is_exit_requested` true; events absorbed; `Terminating` still delivered | shutdown | JSON | termination skipped after Exit | substrate |
| MOB-S-C01-08 | F5, V-6 | deliver with generation-N token after reattach | `StaleAttachToken`; `late_callbacks`+1; graph unchanged | shutdown | JSON | stale callback reaches app code | substrate |

### 6.2 MOB-C02 - graph restoration (`c02_restoration`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C02-01 | F2, V-3 | build label/button; rotate/reattach | same `WidgetId`s; `build_count == 1`; generation +1; native rebuild before callback | shutdown | JSON + Android log / iOS log | ids renumbered or graph reset | B-108 / B-113 |
| MOB-S-C02-02 | F9 | mutate graph inside `HostDetached`; reattach | mutations present after rebuild; zero native calls in the window | shutdown | JSON | native call attempted while detached | B-108 / B-113 |
| MOB-S-C02-03 | F4, V-5 | kill process; relaunch | fresh host; app reloads from `data_dir`; no cross-host callbacks | - | JSON | stale generation accepted | B-108 / B-113 |
| MOB-S-C02-04 | M-09 | queue widget mutations while detached; reattach | all mutations visible; order preserved | shutdown | JSON | mutations lost or reordered | substrate |

### 6.3 MOB-C03 - viewport and layout (`c03_viewport`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C03-01 | V1-V9 | pure metrics conversions (scale, rounding, insets, validation) | per 004 fixtures, exact values | - | JSON | any rounding oscillation | substrate |
| MOB-S-C03-02 | V10, M-01 | three `set_viewport` calls between pumps | exactly one `WindowResized` with latest metrics | shutdown | JSON | N notifications for N calls | substrate |
| MOB-S-C03-03 | V6, M-02 | keyboard show then hide | layout height changes and returns exactly; no drift | shutdown | JSON + screenshot (device) | drift or oscillation | B-108 / B-113 |
| MOB-S-C03-04 | V3, V4 | portrait -> landscape | metrics replace; one coalesced notification; widgets relayout | shutdown | JSON + screenshot | rotation triggers rebuild/lifecycle | B-108 / B-113 |

### 6.4 MOB-C04 - core controls (`c04_controls`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C04-01 | V-2 | label create; set text | native text updates exactly once (no echo) | shutdown | JSON + screenshot | echo loop | B-109 / B-114 |
| MOB-S-C04-02 | V-2 | button tap | `WidgetClicked` delivered; app handler runs | shutdown | JSON + log | missing/duplicate click | B-109 / B-114 |
| MOB-S-C04-03 | - | checkbox toggle | `WidgetToggled`; `setChecked` round-trip | shutdown | JSON | state desync | B-109 / B-114 |
| MOB-S-C04-04 | - | slider drag | `WidgetValueChanged`; `setValue` round-trip | shutdown | JSON | jitter/duplicate events | B-109 / B-114 |
| MOB-S-C04-05 | - | progress set | visual + spec value match | shutdown | JSON + screenshot | silent no-op | B-109 / B-114 |
| MOB-S-C04-06 | - | image set | shows; no decode pipeline claim before B-109 | shutdown | screenshot | decode claimed early | B-109 / B-114 |
| MOB-S-C04-07 | - | root/container layout | children at Taffy positions at 1x/2x/3x density | shutdown | JSON + screenshot | density mismatch > rounding bound | B-109 / B-114 |

### 6.5 MOB-C05 - text and IME (`c05_text_ime`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C05-01 | M-05 | type text; edit | `Char`/`TextChanged` per commit; no echo of applied text | shutdown | JSON | composition corruption | B-109 / B-114 |
| MOB-S-C05-02 | M-05 | IME compose then commit | preedit sequence; one commit `Char`; end marker once | shutdown | JSON + video (device) | text corrupted or double commit | B-109 / B-114 |
| MOB-S-C05-03 | M-06 | IME cancel | end marker only; text unchanged | shutdown | JSON | phantom commit | B-109 / B-114 |
| MOB-S-C05-04 | - | focus move; keyboard dismissal | `FocusChanged` order; keyboard inset returns to 0 | shutdown | JSON | focus desync | B-109 / B-114 |

### 6.6 MOB-C06 - choice and collections (`c06_collections`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C06-01 | 005 registry | choice (ComboBox-equivalent) | adapted picker flow; `SelectionChanged`-equivalent portable event | shutdown | JSON | native picker leaks model | B-109 / B-114 |
| MOB-S-C06-02 | 005 registry | tabs | in-content tabs; selection events | shutdown | JSON | blocking navigation semantics | B-109 / B-114 |
| MOB-S-C06-03 | 005 registry | DataList virtualization | bounded updates; stale rows not applied | shutdown | JSON | unbounded native writes | B-109 / B-114 |
| MOB-S-C06-04 | 005 registry | DataGrid/TreeView/SplitPane | `Unsupported` refusal until expansion profile passes | - | JSON | counted toward GA | B-117 |

### 6.7 MOB-C07 - dialogs and resources (`c07_resources`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C07-01 | - | alert/confirm present; accept/cancel | `OperationCompleted` correlated by id; dialog torn down on detach | shutdown | JSON + screenshot | modal leak across detach | B-110 / B-115 |
| MOB-S-C07-02 | R3, V-1 | picker cancel | exactly one `ResourceSelected { resource: None }`; nothing minted | shutdown | JSON | second event or mint on cancel | B-110 / B-115 |
| MOB-S-C07-03 | R1, V-1 | picker select; read chunks to EOF | bytes match; EOF at end; handle mint via RPC | close_resource | JSON | path/URI in portable type | B-110 / B-115 |
| MOB-S-C07-04 | R2 | write then read back | round-trip matches | close_resource | JSON | write silently dropped | B-110 / B-115 |
| MOB-S-C07-05 | R4 | write to read-only handle | `PermissionDenied { write: true }`; content unchanged | shutdown | JSON | no-op success | B-110 / B-115 |
| MOB-S-C07-06 | R5 | read; detach; read; reattach; read | Ok / `ProviderUnavailable` / Ok; handle identity stable | shutdown | JSON | handle invalid after reattach | B-110 / B-115 |
| MOB-S-C07-07 | R6-R8 | last-drop, explicit close, shutdown | releases drained; `Released` on stale ops; `live == 0` | - | JSON | leaked grant | B-110 / B-115 |

### 6.8 MOB-C08 - commands and navigation (`c08_commands`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C08-01 | - | overflow/navigation actions | adapted action list; portable activation events | shutdown | JSON | actions bypass app state | B-110 / B-115 |
| MOB-S-C08-02 | - | back navigation / deep link | back event delivered; deep link routed once | shutdown | JSON | duplicate routing | B-110 / B-115 |
| MOB-S-C08-03 | M-08 | long-press context action | `Unsupported` refusal until the shared event vocabulary lands | - | JSON | silent gesture loss | B-136/B-143 vocabulary |

### 6.9 MOB-C09 - threading and async (`c09_threading`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C09-01 | S-001/2 | completion before detach | `Finished` delivered; `applied == 1` | shutdown | JSON | lost completion | substrate |
| MOB-S-C09-02 | S-003 | host-bound op; detach; late completion | fenced at detach; completion `stale == 1`; no native call | shutdown | JSON | stale reaches native | substrate |
| MOB-S-C09-03 | S-004 | host-independent op across detach | delivered after reattach per state policy | shutdown | JSON | completion dropped silently when it must queue (or vice versa) | substrate |
| MOB-S-C09-04 | S-005/6 | cancellation races (both orders) | exactly one classification; token flag observable | shutdown | JSON | double delivery or deadlock | substrate |
| MOB-S-C09-05 | S-007/8 | queue overflow (lossy + lossless deadline) | `Full` semantics per 007; recovery after drain | shutdown | JSON | silent loss of lossless token | substrate |
| MOB-S-C09-06 | S-009 | duplicate completion | second stale; one event | shutdown | JSON | duplicate applied | substrate |
| MOB-S-C09-07 | S-010/11 | callback reentrancy; scripted ordering | FIFO; exact event vector equality | shutdown | JSON | nondeterministic order | substrate |
| MOB-S-C09-08 | S-012 | terminate with queued work | `Closed`; idempotent shutdown | - | JSON | post after termination accepted | substrate |
| MOB-S-C09-09 | S-013/14 | UI-thread `send_lossless` misuse; worker cannot name natives | debug assert; compile-time prohibition | - | JSON | worker mutates UI | substrate |
| MOB-S-C09-10 | 003 §6 | entry point from non-main thread | `HostThreadViolation`; no state change | shutdown | JSON | crash instead of refusal | B-108 / B-113 |

### 6.10 MOB-C10 - accessibility and adaptation (`c10_accessibility`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C10-01 | V-6 | VoiceOver/TalkBack over the slice | every interactive control announces its name | shutdown | JSON + video | unnamed interactive control | B-110 / B-115 |
| MOB-S-C10-02 | M-12 | platform profile switch (Android vs iOS) | adaptation differences explicit in diagnostics | shutdown | JSON | incidental divergence | B-140/B-143 |
| MOB-S-C10-03 | - | dynamic text / locale / theme | adapted behavior per platform; no layout break | shutdown | JSON + screenshot | unhandled text scaling | B-110 / B-115 |

### 6.11 MOB-C11 - input and graphics (`c11_input_graphics`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C11-01 | M-07 | touch drag on canvas | `PointerDown/Move/Up` order and logical coordinates preserved | shutdown | JSON | coordinate conversion drift | B-109 / B-114 |
| MOB-S-C11-02 | - | canvas paint/lifecycle scenarios | per B-122/B-124 manifest (referenced, not duplicated) | shutdown | JSON + screenshots | canvas claimed before manifest passes | B-124 |
| MOB-S-C11-03 | 005 | graphics surface: Android Vulkan vs iOS | capability tiers reported; iOS `Unsupported { OperationNotSupported }`; no parity claim | - | JSON | iOS Vulkan parity claimed | B-110 / B-115 |

### 6.12 MOB-C12 - distribution and operations (`c12_distribution`)

| ID | Source | Setup / action | Observable | Teardown | Evidence | Kill | Blocked by |
|---|---|---|---|---|---|---|---|
| MOB-S-C12-01 | 001 M8/M7 | assemble AAR + XCFramework; version handshake | `ngrs_mobile_abi_version() == NGRS_ABI_VERSION`; artifact builds reproducibly | - | JSON + artifact hashes | version skew undetected | B-106 |
| MOB-S-C12-02 | 001 M9 | `cargo metadata` desktop graphs | no `jni`/`ndk-context`/`objc2*` in desktop feature graphs | - | JSON | desktop graph contaminated | substrate |
| MOB-S-C12-03 | 001 §11 | boundary check | `check_mobile_boundaries.py` passes (no platform crates/cfg in `src/mobile/`) | - | JSON | boundary drift | B-106 |
| MOB-S-C12-04 | 010 §11 / 011 §11 | device/emulator matrix run | per platform matrices (D1-D8) executed; evidence files present | - | JSON + artifacts | missing physical-device smoke | B-111 / B-116 |
| MOB-S-C12-05 | 008 A9 | symbol allowlist | `nm` diffs match 008 section 8 | - | JSON | extra exported symbol | B-106 |

---

## 7. Status summary and blocked list

- **Blocked on the substrate (B-133-B-140 implementations):** 18 scenarios
  (all of `c01`, `c02-04`, `c03-01/02`, `c09-01…09`, `c12-02`) executable on
  Mock without SDKs; they form the first CI tranche.
- **Blocked on Android/iOS host implementation (B-108…B-115):** the device
  expectations in `c02-01/02/03`, `c03-03/04`, `c04`, `c05`, `c06-01/02/03`,
  `c07`, `c08`, `c09-10`, `c10`.
- **Unsupported/expansion by design:** `c06-04` (grids/trees/split),
  `c08-03` (context menu vocabulary pending), `c11-03` (iOS graphics surface)
  - these rows assert *refusals*, never passes.
- No scenario in this registry depends on an unimplemented API without a
  `Blocked by` value, satisfying the B-143 acceptance rule.

## 8. Gate sets (named for release use)

| Gate | Scenarios | Covers |
|---|---|---|
| Mobile substrate (Y1) | C01-01…08, C02-04, C03-01/02, C09-01…09 | Mock only; default-feature CI |
| Android first slice (Y2 Q1) | C01-01, C02-01/02, C03-01/02/04, C04-01/02/03, C07-06, C09-01/02/10, C12-01 | Mock + Android |
| Android core (Y2 Q4) | + C03-03, C04-04…07, C05-01…04, C07-01…05, C08-01/02, C10-01 | Mock + Android; C05 rows include IME evidence |
| iOS first slice (Y3 Q4) | same set as Android first slice | + iOS |
| iOS core (Y4 Q4) | Android core set | Mock + Android + iOS; **close only when every portable row passes all three** |
| Cross-mobile GA (Y5) | all non-unsupported scenarios | Mock + Android + iOS + pilot evidence (B-117) |

Gate-level kill criteria mirror the plan: any unresolved lifecycle
severity-1 issue stops the gate (Y2 Q4); missing Apple ownership or failing
scene restoration keeps iOS experimental (Y3 Q3/Y4 Q4); a claim without tier +
scenario + evidence blocks release (Recommendation 3).

## 9. Maintenance rules

1. The row implementing a scenario updates its status/evidence **in the same
   change** that lands the implementation (005 section 9 rule); the promoted
   `docs/mobile-conformance.md` is the single support-claim surface.
2. Retired scenario IDs remain listed with a retirement note; never delete.
3. Snapshot drift (005 D9) and manifest drift are reviewed together: adding a
   capability ID requires at least one scenario referencing it.
4. Quarterly reviews (B-117/B-144) reconcile gate sets with actual evidence
   and reopen fired kill criteria as design changes, not as overrides.

---

## 10. Implementation prompts (one per design row)

Each prompt is self-contained for an implementing agent; all carry the same
rules: work in the listed files only, keep default-feature CI green, update
the backlog row, and do not move capability tiers without evidence.

**P-B132 (001 crate/layout):** Implement the `src/mobile/` module skeleton
(`mod/lifecycle/host/viewport/capabilities/resources/mock_host`), the
`android-backend`/`ios-backend` feature gates, and `scripts/check_mobile_boundaries.py`;
acceptance: `cargo check --lib` default + `cargo test --lib mobile::` pass,
boundary script passes, `cargo metadata` desktop graphs clean (001 section 9).

**P-B133 (002 lifecycle):** Implement `HostState`/`LifecycleEvent`/`HostGeneration`/`AttachToken`,
`UiHost` with the frozen transition table, `HostDiagnostics`, and the
`IllegalLifecycle`/`StaleAttachToken`/`HostTerminated` errors; acceptance:
fixtures F1-F11 as Mock tests.

**P-B134 (003 runner split):** Move `poll_event`/`wait_event` into
`DesktopEventSource`, constrain the runner family, add `MobileHostBackend`,
extract the task drain, and pin the compile-only compatibility fixtures
(003 section 9); acceptance: desktop suites unchanged + both `compile_fail`
doctests.

**P-B135 (004 viewport):** Implement `src/mobile/viewport.rs` exactly per
section 4 + fixtures V1-V9; acceptance: exact-value tests for rounding,
insets, validation; V10 lands with B-140.

**P-B136 (005 capabilities):** Implement `CapabilityId` registry,
`SupportTier`/`UnsupportedReason`, `PlatformCapabilities`, `DeviceProfile`,
the defaulted `Backend::capabilities`, and the JSON snapshot fixture;
acceptance: snapshot test + consistency probes.

**P-B137 (006 resources):** Implement `ResourceHandle`/`ResourceId`/`ResourceInfo`/
`ResourceError`, the six defaulted `MobileHostBackend` hooks, the `UiHost`
ops, and `UiEvent::ResourceSelected`; acceptance: R1-R10 fixtures on Mock.

**P-B138 (007 proxy):** Implement the `OperationScope`/`OperationRecord`
registry, `begin_operation`, unified `OperationToken`, `TaskFailure`,
`TaskDrainReport.stale`, `TaskChannelStats`, the fence/close hooks (R6.1-R6.4),
and scenarios S-001…S-014; acceptance: default-feature Mock suite.

**P-B139 (008 ABI):** Implement the codec (header/opcodes/RPC surface),
`JNI_OnLoad` registration, the iOS C exports, symbol allowlists, and golden
vectors; acceptance: round-trip + fuzz tests, `nm` checks on the CI lanes.

**P-B140 (009 Mock host):** Implement `HostGatedBackend`, `MockMobileHost`,
`MockClock`, fixtures, and the script runner; acceptance: F1-F11, M-01…M-12,
S/F/R/V alias runs in default CI with no sleeps.

**P-B141 (010 Android host):** Implement the `mobile/android/` tree and
`AndroidBackend` per the file list; acceptance: M4/M5/M8 lanes + vertical
slice V-1…V-8 on the matrix devices.

**P-B142 (011 iOS host):** Implement `mobile/apple/` and `IosBackend` per the
file list; acceptance: M6a/M6b/M7/M9 + slice V-1…V-8 on simulator/device.

---

## 11. Cross-dependencies

- **B-106** builds the harness (module skeletons, JSON emitter, CI lanes) this
  manifest drives; the promotion to `docs/mobile-conformance.md` happens there.
- **B-105/B-108…B-116** execute the implementation prompts; each landed row
  updates its scenarios' evidence.
- **B-117/B-144** own quarterly reconciliation and capacity/gate bookkeeping.
- **005 section 7** remains the documentation-format authority for support
  claims; this manifest is its scenario side.
