# MOB-DESIGN-005 — Capability and unsupported-result contract

> **Status:** design only. No capability API is implemented; no operation listed
> here is supported.
>
> **Backlog row:** `B-136` — MOB-DESIGN-005 capability and unsupported-result
> contract.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 1 ("What
> 'portable mobile' means" items 1-3), section 2 (pillar P2; the "Mobile semantic
> profile" table; MOB-C01-C12), section 5 ("identical API vs native convention"
> tension), section 8 (Y1 Q4 "capability snapshots" gate), section 10
> (Recommendation 3: parity by scenarios; the "Watch" rule that a documented
> support claim without a tier and scenario blocks release).
>
> **Sibling designs:** `001-crate-and-host-layout.md` (`src/mobile/capabilities.rs`),
> `002-lifecycle-state-machine.md` (states/refusals), `003-desktop-runner-split.md`
> (refusal payloads), `004-viewport-and-units.md` (size classes, device facts),
> `006-resource-handles.md` (`mob.c07.*` resource ops). Lane L8: B-140 (Mock
> snapshot fixture), B-143 (manifest that consumes this vocabulary).

## 1. Scope

Defines `PlatformCapabilities`, the capability-ID vocabulary, the versioned
schema, compile-time vs runtime support semantics, device-profile queries, the
`GuiError::UnsupportedCapability` payload contract, the feature-gated vs
runtime-gated rule, the no-silent-no-op rule, and the documentation format every
portable/adapted/unsupported operation must follow.

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | One **ID grammar**: `mob.cNN.<snake_case_name>` where `cNN` is the MOB-C group (c01-c12). IDs are `&'static str` values on a `CapabilityId` newtype with one `const` per operation; they are stable forever within schema major version 1. | The row requires stable capability names; dot-separated ids match the plan's MOB-C grouping and are greppable in docs, logs, and snapshots. |
| D2 | Three tiers, exactly the plan's: `SupportTier::{Portable, Adapted { summary }, Unsupported { reason }}`; three refusal reasons: `BackendAbsent`, `DeviceProfileUnavailable`, `OperationNotSupported`. | The row's acceptance names exactly three distinguishable "unsupported" situations; tiers mirror the plan's portable/adapted/capability-gated language. |
| D3 | `CapabilityId::ALL` enumerates every id; a `PlatformCapabilities` value is **complete** by construction (every id present). Querying an id absent from the value's map (e.g. a newer constant against an older snapshot) returns `Unsupported { BackendAbsent }`. | Totality removes "missing entry" ambiguity; forward compatibility is explicit. |
| D4 | `Backend::capabilities(&self) -> PlatformCapabilities` is a new **defaulted** method (default: every id `Unsupported { BackendAbsent }`), mirroring the existing by-value capability facades (`theme_capabilities`, `display_capabilities`, `art_capabilities`). `Ui::capabilities()` and `UiHost::capabilities()` are thin facades. | Defaulted keeps desktop backends compiling untouched; mobile backends and Mock override. |
| D5 | The `GuiError::UnsupportedCapability(String)` **variant is unchanged**; its payload is frozen as one capability ID string. Callers must not parse it — `capabilities()` is the supported query path. (No change needed to the shared error surface here; B-543 covers unrelated error-shape work.) | Avoids another breaking error change; keeps refusals greppable. |
| D6 | **No silent no-ops (normative):** an operation whose tier is `Unsupported` must return `Err(GuiError::UnsupportedCapability(<that id>))`; it may not return `Ok`, may not do nothing, and may not approximate an unrelated behavior. `Adapted` must perform the documented adaptation. | The row's primary acceptance criterion; the plan's "never a silent no-op" promise. |
| D7 | Device-profile queries are **semantic only** (form factor, size classes, orientation, input facts, accessibility facts). No OS/brand enum, no native SDK version numbers, no framework types. | Plan section 6 item 6: raw platform identity does not belong in the portable prelude; apps should branch on capability, not platform. |
| D8 | Tiers describe *shipped, scenario-verified* support only. A tier may move to `Portable`/`Adapted` only when the B-143 scenario passes on every platform the claim covers (§9). | The plan's over-claim guard (Recommendation 3 "Watch" rule); prototypes and designs stay `Unsupported`. |
| D9 | A capability snapshot fixture (serde_json, existing dependency) pins schema version + every id + tier per profile and fails CI on unrecorded drift. | The row requires a Mock snapshot fixture; JSON snapshots are diffable in review. |

## 3. Types (`src/mobile/capabilities.rs`)

```rust
pub const CAPABILITY_SCHEMA_VERSION: u16 = 1;

/// Stable capability identifier, e.g. "mob.c07.document_picker".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CapabilityId(&'static str);

impl CapabilityId {
    pub const fn as_str(&self) -> &'static str;

    // Group constants exist for tables/manifest headings; operation constants
    // are the refusal payload unit. Initial registry (§7) — values frozen:
    pub const HOST_ATTACH:        Self = Self("mob.c01.host_attach");
    pub const HOST_DETACH:        Self = Self("mob.c01.host_detach");
    pub const MEMORY_WARNING:     Self = Self("mob.c01.memory_warning");
    pub const DESKTOP_RUNNER:     Self = Self("mob.c01.desktop_runner");
    pub const GRAPH_REBUILD:      Self = Self("mob.c02.graph_rebuild");
    pub const SHOW_HIDE:          Self = Self("mob.c02.show_hide");
    pub const VIEWPORT_RELAYOUT:  Self = Self("mob.c03.viewport_relayout");
    pub const KEYBOARD_INSETS:    Self = Self("mob.c03.keyboard_insets");
    pub const WINDOW_ROOT:        Self = Self("mob.c04.window_root");
    pub const TOOLTIP:            Self = Self("mob.c04.tooltip");
    pub const TEXT_IME:           Self = Self("mob.c05.text_ime");
    pub const CHOICE:             Self = Self("mob.c06.choice");
    pub const TABS:               Self = Self("mob.c06.tabs");
    pub const VIRTUAL_LIST:       Self = Self("mob.c06.virtual_list");
    pub const DATA_GRID:          Self = Self("mob.c06.data_grid");
    pub const SPLIT_PANE:         Self = Self("mob.c06.split_pane");
    pub const DOCUMENT_PICKER:    Self = Self("mob.c07.document_picker");
    pub const RESOURCE_HANDLE:    Self = Self("mob.c07.resource_handle");
    pub const ALERT_CONFIRM:      Self = Self("mob.c07.alert_confirm");
    pub const DATE_PICKER:        Self = Self("mob.c07.date_picker");
    pub const MENU_ACTIONS:       Self = Self("mob.c08.menu_actions");
    pub const CONTEXT_MENU:       Self = Self("mob.c08.context_menu");
    pub const BACK_NAVIGATION:    Self = Self("mob.c08.back_navigation");
    pub const DEEP_LINK:          Self = Self("mob.c08.deep_link");
    pub const UI_PROXY:           Self = Self("mob.c09.ui_proxy");
    pub const ACCESSIBLE_NAMES:   Self = Self("mob.c10.accessible_names");
    pub const SCREEN_READER:      Self = Self("mob.c10.screen_reader");
    pub const DYNAMIC_TEXT:       Self = Self("mob.c10.dynamic_text");
    pub const TOUCH_INPUT:        Self = Self("mob.c11.touch_input");
    pub const CANVAS:             Self = Self("mob.c11.canvas");
    pub const GRAPHICS_SURFACE:   Self = Self("mob.c11.graphics_surface");
    pub const VULKAN_ANDROID:     Self = Self("mob.c11.vulkan_android");
    pub const DRAG_DROP:          Self = Self("mob.c11.drag_drop");
    pub const PACKAGING:          Self = Self("mob.c12.packaging");

    /// Every id above, in registry order (D3).
    pub const ALL: &'static [CapabilityId] = &[ /* … */ ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnsupportedReason {
    /// The provider is not present in this build or process: feature not
    /// compiled in, wrong target, no native host, or the Mock profile.
    BackendAbsent,
    /// The provider exists, but this device/window/session cannot do it
    /// (runtime probe result, e.g. no on-device graphics surface).
    DeviceProfileUnavailable,
    /// The backend will not implement it by design (platform convention or an
    /// explicit refusal such as Vulkan semantics on iOS).
    OperationNotSupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SupportTier {
    Portable,
    Adapted { summary: &'static str },
    Unsupported { reason: UnsupportedReason },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformCapabilities {
    schema_version: u16,                              // == CAPABILITY_SCHEMA_VERSION
    entries: BTreeMap<CapabilityId, SupportTier>,
    profile: DeviceProfile,                           // §6
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceProfile {
    pub form_factor: FormFactor,          // Phone | Tablet | Desktop | Unknown
    pub size_classes: SizeClasses,        // B-135 / 004
    pub orientation: Orientation,
    pub touch: bool,                      // touch input present (primary)
    pub multi_touch: bool,
    pub hardware_keyboard: bool,
    pub screen_reader_active: bool,
    pub reduced_motion: bool,
}

impl PlatformCapabilities {
    /// Construction used by backends: every `CapabilityId::ALL` entry must be
    /// supplied; incomplete maps are rejected (Err) — no silent gaps (D3).
    pub fn new(schema_version: u16, entries: BTreeMap<CapabilityId, SupportTier>, profile: DeviceProfile)
        -> GuiResult<Self>;

    /// Every id unsupported with the given reason (the `Backend::capabilities`
    /// default and the natural value for desktop backends / no host).
    pub fn all_unsupported(reason: UnsupportedReason, profile: DeviceProfile) -> Self;

    pub fn schema_version(&self) -> u16;
    pub fn support(&self, id: CapabilityId) -> SupportTier;   // absent ⇒ BackendAbsent (D3)
    pub fn is_portable(&self, id: CapabilityId) -> bool;
    pub fn iter(&self) -> impl Iterator<Item = (CapabilityId, SupportTier)> + '_;
    pub fn profile(&self) -> &DeviceProfile;
}
```

`Ui` and `UiHost` facades:

```rust
impl<B: Backend> Ui<B>  { pub fn capabilities(&self) -> PlatformCapabilities { self.backend().capabilities() } }
impl<B: MobileHostBackend> UiHost<B> { pub fn capabilities(&self) -> PlatformCapabilities; }  // refresh profile facts at call time
```

`Backend` gets exactly one new method (defaulted, by-value, D4):

```rust
fn capabilities(&self) -> PlatformCapabilities {
    PlatformCapabilities::all_unsupported(UnsupportedReason::BackendAbsent, DeviceProfile::unknown())
}
```

`Serialization`: `PlatformCapabilities` derives serde `Serialize` (snapshot
fixture, D9); `CapabilityId` serializes as its string; `SupportTier` serializes as
a tagged object (`{"tier":"portable"}` / `{"tier":"adapted","summary":...}` /
`{"tier":"unsupported","reason":"device_profile_unavailable"}`). No custom
string grammar beyond that.

## 4. Compile-time vs runtime support

| Layer | Mechanism | Reported | App-visible effect |
|---|---|---|---|
| Provider compiled out (feature off, wrong target, no native host) | `android-backend`/`ios-backend` features + target cfgs (001) | `Unsupported { BackendAbsent }` | Shared code gets a refusal if it reaches the op; host-specific entry points simply do not exist for that target |
| Provider present, device/session cannot | Runtime probe at `host_attach` / `set_viewport` / profile refresh | `Unsupported { DeviceProfileUnavailable }` | Refusal; docs list the fallback the app should use |
| Backend refuses by design | Static table in the backend's capability map | `Unsupported { OperationNotSupported }` | Refusal; documented on the operation's docs row |

Rule (**feature-gated vs runtime-gated**, normative):

1. Compile-time gates decide **which backend exists**, never how an operation
   behaves inside a compiled backend.
2. Inside a compiled backend, support is expressed **only** through the
   capability map; no `cfg`-conditional behavior reaches shared application code.
3. An operation that is compile-gated away and still reachable through shared
   code must report `BackendAbsent` — apps see one uniform contract whether the
   provider is missing at build time or runtime.
4. Mobile backends are **not allowed** to answer `Ok` from a stub; the compiler
   cannot enforce this, so the Mock consistency suite (§8) pins it for Mock and
   the B-143 scenarios pin it per platform.

## 5. `GuiError::UnsupportedCapability` payload contract

- Payload grammar: exactly one `CapabilityId` string (`mob.cNN.name`), e.g.
  `GuiError::UnsupportedCapability("mob.c11.vulkan_android".into())`.
- The payload is **logging/labelling only**. Callers must not parse it; the
  supported query path is `capabilities()`. Both the constant and the payload
  string are pinned by the snapshot fixture, so accidental edits fail CI.
- Refusal semantics (D6): refusal happens **before** any state or native
  mutation, is transactional, and is never a panic (consistent with 002 §5).
- Operations that are simply *not in the mobile profile* (for example
  `mob.c01.desktop_runner`) are still present in the map with
  `Unsupported { OperationNotSupported }` — absence of an entry is reserved for
  forward-compatibility (D3), not for "we forgot".

## 6. Device-profile queries

`DeviceProfile` (D7) is the semantic-facts companion of the tier map; it carries
no OS identity, no SDK versions, and no native handles. Backends refresh it at
`host_attach`, at `set_viewport`, and on explicit `UiHost::capabilities()` calls
(snapshot semantics; change events are deferred — OQ-2). The Mock profile is
constructed by B-140 from fixtures (form factor, size classes, input, a11y
flags); the default `DeviceProfile::unknown()` reports `FormFactor::Unknown`,
`Compact`-free conservative values, and `touch: false` — never a claim.

## 7. Initial registry and per-operation documentation format

The registry (§3) maps the plan's semantic-profile rows one-to-one:

| Plan row (section 2) | Capability ID(s) | Default tier before implementation |
|---|---|---|
| Window | `mob.c04.window_root` (root; extra windows gated) | Unsupported |
| show/hide | `mob.c02.show_hide` | Unsupported |
| `run_until_closed` | `mob.c01.desktop_runner` | Unsupported { OperationNotSupported } |
| Container/Taffy size/position | `mob.c03.viewport_relayout` | Unsupported |
| Menus and shortcuts | `mob.c08.menu_actions` | Unsupported |
| Context menu | `mob.c08.context_menu` | Unsupported |
| `FileChooserDialog` | `mob.c07.document_picker` (+ `mob.c07.resource_handle`) | Unsupported |
| Tooltip | `mob.c04.tooltip` | Unsupported { DeviceProfileUnavailable } |
| Tabs | `mob.c06.tabs` | Unsupported |
| TreeView/DataGrid/SplitPane | `mob.c06.virtual_list`, `mob.c06.data_grid`, `mob.c06.split_pane` | Unsupported (expansion profiles) |
| Row drag and drop | `mob.c11.drag_drop` | Unsupported { DeviceProfileUnavailable } |
| `VulkanCanvas` | `mob.c11.vulkan_android`, `mob.c11.graphics_surface` | Unsupported { OperationNotSupported } on iOS |

**Documentation format (normative)** — every operation in the mobile semantic
table gets exactly one row in `docs/mobile-conformance.md` (B-143) with these
columns, and no support claim may be published without it (plan Recommendation
3):

| Column | Content |
|---|---|
| Capability ID | one id from §3 |
| Group / MOB-C | c01…c12 |
| Tier per backend | Mock / Android / iOS, in `SupportTier` terms |
| Adapted summary | required iff tier is `Adapted` (what the native convention is) |
| Refusal | exact `UnsupportedCapability` payload + `UnsupportedReason` if unsupported |
| Scenario ID | the B-143 versioned scenario this row is verified by |
| Evidence | link to the recorded test run/screenshot/device matrix entry |

A row missing an ID, tier, or scenario **blocks release** (the plan's stated
gate). Operation docs in `docs/reference/widget-reference.md` may add mobile notes but the
conformance table remains the single support claim.

## 8. Mock snapshot fixture and consistency suite (expectations frozen here)

1. **Snapshot** (`tests/mobile_capabilities.rs`, default features, serde_json):
   serialize the Mock profile's `PlatformCapabilities` and compare against the
   checked-in snapshot literal. The snapshot pins `schema_version: 1`, the full
   id list, tier + reason per id, and the `Adapted` summaries. Verbatim shape
   example (excerpt):

   ```json
   {
     "schema_version": 1,
     "entries": {
       "mob.c06.tabs": { "tier": "unsupported", "reason": "backend_absent" },
       "mob.c07.document_picker": { "tier": "adapted", "summary": "system document picker returns an opaque resource handle" },
       "mob.c07.resource_handle": { "tier": "portable" }
     }
   }
   ```

   (Illustrative — the committed snapshot is produced by the implementation once
   ops land; changing any entry requires the backlog row that implements it.)

2. **Consistency suite** (same file): a probe table maps each capability id with
   an implemented probe to a call; the test asserts `Portable/Adapted` ⇒ `Ok`,
   `Unsupported` ⇒ `Err(UnsupportedCapability(id))` with the exact payload
   (D6). Ids without a probe must be `Unsupported` — a tier may not claim more
   than its probe proves.

3. **Schema rule:** additive ids or tier changes keep version 1; renaming,
   removing, or re-tiering an id with published claims bumps the major version
   and requires a migration note. B-140 updates the snapshot; B-143 mirrors it
   into the manifest.

## 9. Tier-movement rule (no overclaiming)

A tier moves toward `Portable`/`Adapted` only when: (a) the implementing backlog
row is done, (b) the B-143 scenario passes on every platform covered by the
claim, and (c) the snapshot and conformance table change in the same commit.
Design documents (this set) always describe tiers as `Unsupported` until then —
including on Mock.

## 10. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Registry completeness: is `CapabilityId::ALL` finalized at implementation or extended per row? (Chosen: extend additively; snapshot diffs review each addition.) | B-140 |
| OQ-2 | Capability/profile **change events** (screen-reader toggled, rotation changed classes) — defer to a later RFC or piggyback on existing events? | B-117 |
| OQ-3 | Should `DeviceProfile` carry locale/text-scale now or wait for MOB-C10 work? | B-143 |
| OQ-4 | Payload prefix for non-mobile refusals (existing desktop payloads like `"toolbar_vertical"`): retrofit to `desktop.*` grammar or leave as-is? | B-543 |
| OQ-5 | Mock profile variants (phone vs tablet fixtures) — one snapshot per variant? | B-140 |

## 11. Cross-dependencies

- **002/003:** refusals here use the transactional, non-panicking rejection
  policy; `host_attach`/`host_detach` remain required `MobileHostBackend`
  methods (their support is expressed by the backend's capability answer, e.g.
  `mob.c01.host_attach`).
- **004:** `DeviceProfile` embeds `SizeClasses`/`Orientation` from the viewport
  contract; profile refreshes coincide with `set_viewport`.
- **006:** resource ops (`mob.c07.*`) carry their refusal semantics from this
  contract; permission denial is a `ResourceError` case, distinct from
  unsupported capability.
- **B-140:** owns Mock tiers, the snapshot, and the consistency probes.
- **B-143:** owns the conformance table, scenario IDs, and the release gate that
  consumes §7's format.
- **B-543:** unrelated error-shape work (resource exhaustion) must not collide
  with the `UnsupportedCapability` payload freeze (D5).
- **Desktop:** no desktop behavior change; desktop backends inherit the
  all-unsupported default and their existing capability facades stay untouched.
