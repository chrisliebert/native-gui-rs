# MOB-003 — Mobile semantic profile and portable types

> **Status:** design only, provisional classification. No mobile code exists and
> **no entry in this document is a support claim**: every tier stands above
> `Unsupported` only after the B-143 scenario passes per platform
> ([005](005-capability-contract.md) §9). Widget work stays frozen until B-105
> passes ([013](013-mobile-application-rfc.md) D7).
>
> **Backlog row:** `B-104` — MOB-003 mobile semantic profile and portable types.
>
> **Implements:** `docs/platforms/mobile-platform-five-year-plan.md` section 2 ("What
> 'portable mobile' means", the mobile semantic profile table, the MOB-C01-C12
> capability manifest), section 4 (five-year outcome map), section 6 item 2
> (no promise of all desktop widget kinds), section 10 (Recommendation 3).
>
> **Depends on:** [013](013-mobile-application-rfc.md) (the ratified boundary —
> portable widget operations vs host-owned event sources). **Type-level detail
> lives in the sibling designs and is cited, not redefined:**
> [004](004-viewport-and-units.md) (`ViewportMetrics`, units, insets),
> [005](005-capability-contract.md) (`PlatformCapabilities`, `CapabilityId`,
> tiers, refusals), [006](006-resource-handles.md) (`ResourceHandle`),
> [007](007-ui-thread-proxy.md) (async scope), [012](012-conformance-manifest.md)
> (scenario registry and versioning).
>
> **Related rows:** B-105 (disconfirming spike), B-106 (conformance substrate),
> B-107-B-111 (Android), B-112-B-116 (iOS), B-110/B-115 (platform services),
> B-131 (Canvas migration evidence).

---

## 1. Scope

This document is the profile layer of the mobile contract: it (1) versions the
MOB-C01-C12 capability groups, (2) classifies every current `WidgetKind` and
named `Ui`/`Backend` service as **portable**, **adapted**, or
**capability-gated**, and (3) fixes the profile semantics that the plan names
but the sibling designs do not own: compact/tablet profiles, navigation and
actions, the graphics-surface direction, and the path/resource policy that
preserves desktop conveniences while keeping document access safe.

Non-goals: defining the capability types ([005](005-capability-contract.md)),
view axes and units ([004](004-viewport-and-units.md)), resource mechanics
([006](006-resource-handles.md)), async semantics
([007](007-ui-thread-proxy.md)), or publishing support tiers for anything —
[012](012-conformance-manifest.md) owns the evidence that earns a tier.

Classification vocabulary (identical to [005](005-capability-contract.md) D2 and
[012](012-conformance-manifest.md) §3):

| Label | `SupportTier` | Meaning |
|---|---|---|
| **Portable** | `Portable` | Same intent, state transition, and observable event contract on Mock, Android, iOS. |
| **Adapted** | `Adapted { summary }` | Intent portable; presentation follows the platform convention named in the summary. |
| **Capability-gated** | `Unsupported { reason }` until its profile passes | Not part of the first-GA core; refused with a typed error, never a silent no-op. Reasons: `BackendAbsent`, `DeviceProfileUnavailable`, `OperationNotSupported`. |

---

## 2. MOB-C01-C12, versioned

Schema version: `CAPABILITY_SCHEMA_VERSION = 1` ([005](005-capability-contract.md)
§3); manifest version: `MANIFEST_VERSION = 1` ([012](012-conformance-manifest.md)
§2). This profile matches the plan text of 2026-09-12 as amended by the
2026-09-15 B-102 research-only decision; any change to group membership follows
[012](012-conformance-manifest.md) §2 versioning.

| Group | Capability ids | First-GA core? | Classification scope |
|---|---|---|---|
| MOB-C01 Host lifecycle | `mob.c01.*` (host_attach, host_detach, memory_warning, desktop_runner) | Yes | §3 services |
| MOB-C02 Widget graph restoration | `mob.c02.*` (graph_rebuild, show_hide) | Yes | §3 services |
| MOB-C03 Viewport and layout | `mob.c03.*` (viewport_relayout, keyboard_insets) | Yes | §4 Container/Window, §5 profiles |
| MOB-C04 Core controls | `mob.c04.*` (window_root, tooltip) | Yes | §4 controls |
| MOB-C05 Text and IME | `mob.c05.*` (text_ime) | Yes | §4 text widgets |
| MOB-C06 Choice and collections | `mob.c06.*` (choice, tabs, virtual_list, data_grid, split_pane) | Virtual list yes; data grid, split pane, tree expansion | §4 collections |
| MOB-C07 Dialogs and resources | `mob.c07.*` (alert_confirm, date_picker, document_picker, resource_handle) | Yes | §4 dialogs, §6 path policy |
| MOB-C08 Commands and navigation | `mob.c08.*` (menu_actions, context_menu, back_navigation, deep_link) | Yes | §5 navigation/actions |
| MOB-C09 Threading and async | `mob.c09.*` (ui_proxy) | Yes | §3 services |
| MOB-C10 Accessibility and adaptation | `mob.c10.*` (accessible_names, screen_reader, dynamic_text) | Yes | §4/§5 adaptation notes |
| MOB-C11 Input and graphics | `mob.c11.*` (touch_input, canvas, graphics_surface, vulkan_android, drag_drop) | Portable Canvas yes; surface/Vulkan/drag-drop expansion | §7 graphics direction |
| MOB-C12 Distribution and operations | `mob.c12.*` (packaging) | Yes (host plans own it) | Not widget-classified here |

**Core profile = MOB-C01-C10 plus portable Canvas behavior from MOB-C11.** The
classification tables below mark core rows; everything else is an expansion
profile that must earn its own gate (plan section 2, B-111/B-116 close
conditions). Additional refusal ids for newly classifiable operations are
**additive** and keep schema version 1 ([005](005-capability-contract.md) §8).

---

## 3. Classification of current widgets and services

Rules applied throughout (normative):

1. A row may not move toward Portable/Adapted until its [012](012-conformance-manifest.md)
   scenario passes on every platform the claim covers, and the tier change,
   snapshot, and conformance table change together ([005](005-capability-contract.md)
   D8/D9).
2. Adapted rows must name the adaptation; the adaptation is part of the pass
   criterion.
3. Capability-gated rows must route through their capability id and return a
   typed `UnsupportedCapability` refusal — never emulate a desktop behavior
   silently ([005](005-capability-contract.md) D6).
4. No raw platform handles (JNI objects, `UIView`/`Activity`, Objective-C
   pointers, URIs as strings) appear in the portable prelude; escape hatches are
   backend-tier only (plan section 6 item 6, [013](013-mobile-application-rfc.md) §10).

### 3.1 Widget kinds (all 30 variants of `WidgetKind`, 2026-09-25)

Context: the plan's "not doing" item 2 says 27 desktop widget kinds; the enum
has since grown to 30 with `ColorDialog`, `FontDialog`, and `Toolbar` (NPC
additions). The first-GA promise is the core profile below — **not** every kind.

| `WidgetKind` | Tier | Capability id | Profile | Notes |
|---|---|---|---|---|
| `Window` | Adapted | `mob.c04.window_root` | Core (C04) | Root content of the Activity/scene; one root window per host generation. Additional windows depend on device capability and stay gated. |
| `Container` | Portable | `mob.c03.viewport_relayout` | Core (C03) | Taffy layout in logical units inside safe-area + keyboard insets ([004](004-viewport-and-units.md) §6). |
| `Label` | Portable | MOB-C04 group | Core | Static text; Dynamic Type handling is a presentation concern of the host (C10). |
| `Button` | Portable | MOB-C04 group | Core | Minimum touch target is an authoring guideline ([004](004-viewport-and-units.md) D9). |
| `Checkbox` | Portable | MOB-C04 group | Core | Native toggle presentation; the checked state contract is unchanged. |
| `RadioButton` | Portable | MOB-C04 group | Core | Exclusivity semantics unchanged. |
| `Slider` | Portable | MOB-C04 group | Core | Continuous value contract unchanged. |
| `SpinBox` | Portable | MOB-C04 group | Core | Stepper presentation is host-private. |
| `Separator` | Portable | MOB-C04 group | Core | — |
| `GroupBox` | Adapted | MOB-C04 group | Core | Intent (grouped controls) portable; presentation becomes a platform section/group convention. |
| `ProgressBar` | Portable | MOB-C04 group | Core | Determinate value contract unchanged; indeterminate animation is presentation. |
| `Image` | Portable | MOB-C04 group | Core | Image bytes/streams portably render. **Path-based loading remains a desktop convenience**; sandboxed hosts resolve content through the app's resource strategy (§6) — a bare filesystem path is not a portable document reference. |
| `LinkLabel` | Portable | MOB-C04 group | Core | Activation is delivered as the existing click/activation event; opening a URL is host policy (C08), not a library guarantee. |
| `TextInput` | Portable | `mob.c05.text_ime` | Core (C05) | Editing, focus, Unicode, composition, submit/change events; keyboard inset comes from metrics ([004](004-viewport-and-units.md) §7). |
| `TextArea` | Portable | `mob.c05.text_ime` | Core (C05) | Same contract as `TextInput`. |
| `Tabs` | Adapted | `mob.c06.tabs` | Core (C06) | In-content tabs, Android tab navigation, or iOS tab/navigation presentation by declared intent (plan semantic table). |
| `ComboBox` | Adapted | `mob.c06.choice` | Core (C06) | Chooser/picker presentation per platform; selection events unchanged. |
| `ListView` | Portable | `mob.c06.virtual_list` | Core (C06) | Virtualized rows, selection/activation, bounded keyed updates. Columned mode is an **expansion**: the shared model landed (B-528) but native mappings per lane (B-562-B-565) do not gate core. |
| `DataList` | Portable | `mob.c06.virtual_list` | Core (C06) | Virtualized; same event vocabulary as desktop. |
| `TreeView` | Capability-gated | `mob.c06.virtual_list` (tree expansion) | Expansion | Expandable hierarchical collection; separate profile per plan. |
| `DataGrid` | Capability-gated | `mob.c06.data_grid` | Expansion | Data-heavy grid semantics are not phone-first; must pass its own profile. |
| `SplitPane` | Capability-gated | `mob.c06.split_pane` | Expansion | Primarily a tablet presentation; compact phones use single-pane navigation. |
| `FileChooserDialog` | Adapted | `mob.c07.document_picker` + `mob.c07.resource_handle` | Core (C07) | Android document provider / iOS document picker returning an opaque `ResourceHandle` (§6). |
| `AlertDialog` | Adapted | `mob.c07.alert_confirm` | Core (C07) | Native alert/confirm; response delivery via the existing dialog-response event. |
| `DatePicker` | Adapted | `mob.c07.date_picker` | Core (C07) | Platform date selection. |
| `Canvas` | Portable | `mob.c11.canvas` | Core after the Canvas scenarios (C11 clause) | Scene/rect semantics in logical units; pointer events stay logical, widget-local, top-left ([004](004-viewport-and-units.md) §9). |
| `VulkanCanvas` | Capability-gated | `mob.c11.vulkan_android` | Expansion (Android only) | iOS refuses by design with `OperationNotSupported`; see §7. |
| `ColorDialog` | Capability-gated | new additive id when implemented | Deferred | Desktop native mappings are still landing (NPC-004); mobile direction is a system colour UI **if** a platform convention exists, otherwise refusal. |
| `FontDialog` | Capability-gated | refused via C10 vocabulary | Out of first GA | No phone-native font picker convention; apps rely on system text settings (C10 `dynamic_text`). |
| `Toolbar` | Adapted | `mob.c08.menu_actions` | Core (C08) | Presentation adapts to Android app bar/overflow and iOS navigation/toolbar actions (§5). |

### 3.2 Services (non-widget `Ui`/`Backend` surface)

| Service | Tier | Capability id | Notes |
|---|---|---|---|
| Menus and shortcuts | Adapted | `mob.c08.menu_actions` | Menu intents become overflow/navigation actions; hardware shortcuts only where `DeviceProfile.hardware_keyboard` reports them. |
| Context menu | Adapted | `mob.c08.context_menu` | Long-press or platform context interaction. |
| Back navigation | Adapted | `mob.c08.back_navigation` | Android system back / iOS navigation affordance; delivered as a normalized event, never a host object. |
| Deep links | Adapted | `mob.c08.deep_link` | Host-private parsing and routing; the app receives a normalized action/event. |
| Tooltip | Capability-gated | `mob.c04.tooltip` | `DeviceProfileUnavailable` on touch-only devices; accessibility description is the C10 path. |
| Row drag and drop | Capability-gated | `mob.c11.drag_drop` | Device- and control-level capability reporting; touch drag where supported. |
| Clipboard | Adapted | C07-family (additive id) | Text payloads in the core profile; platform pasteboard privacy rules apply and are documented per host. |
| `app_data_dir` | Portable | — | The host sandbox directory; desktop keeps its existing per-platform path semantics. |
| Theme / art providers | Adapted | C10-family | System theme and platform art conventions; the portable contract stays paint-by-intent. |
| Accessibility specs (names, roles, values) | Portable (intent) | `mob.c10.accessible_names`, `mob.c10.screen_reader` | The `AccessibilitySpec` vocabulary is portable; TalkBack/VoiceOver behavior is the C10 scenario. |
| Desktop runner (`run_until_closed`, `poll_event`, `wait_event`, `dispatch_events`) | Desktop-only | `mob.c01.desktop_runner` | `Unsupported { OperationNotSupported }` on mobile backends — mobile hosts call `UiHost` entry points ([013](013-mobile-application-rfc.md) §2, §8). |
| Background work / `UiProxy` | Portable | `mob.c09.ui_proxy` | The only `Send + Sync` channel; scope and stale-completion rules in [007](007-ui-thread-proxy.md). |
| Display/DPI queries | Adapted | `mob.c03.viewport_relayout` | Mobile truth is `ViewportMetrics` ([004](004-viewport-and-units.md)); `dpi()` is derived and advisory, never hardware truth. |

---

## 4. Portable types already defined by siblings

This profile references — and does not redefine — the following:

| Type surface | Owning design | Profile-level obligations frozen here |
|---|---|---|
| `PlatformCapabilities`, `CapabilityId`, `SupportTier`, `UnsupportedReason`, `DeviceProfile` | [005](005-capability-contract.md) §3-§6 | Mobile backends override the defaulted `Backend::capabilities()`; snapshots are complete by construction; device facts are semantic only (form factor, size classes, orientation, input, a11y) — no OS identity. |
| `ViewportMetrics`, `Insets`, `Orientation`, `SizeClass(es)`, `KeyboardMetrics` | [004](004-viewport-and-units.md) §4 | Safe-area insets are subtracted unconditionally; keyboard height is subtracted while visible; rotation is a metrics change, not a lifecycle event. |
| `ResourceHandle`, `ResourceId` | [006](006-resource-handles.md) | Handles are pure data, `Clone + Send + Sync`, non-serializable, and replace path-based selection events for document providers (§6). |
| `OperationScope::{HostBound, HostIndependent}`, completion classification | [007](007-ui-thread-proxy.md) §4-§6 | Correlated with the shared `OperationId`; no mobile-only token. |
| Scenario ids `MOB-S-Cnn-nn` | [012](012-conformance-manifest.md) §2 | Every classification above resolves to at least one scenario before a tier can move. |

---

## 5. Profiles: compact, tablet, navigation, actions

### 5.1 Compact and tablet profiles

"Compact" and "tablet" are **profile facts reported by the host**
(`DeviceProfile.form_factor`, `SizeClasses`), never inferred from OS identity
([005](005-capability-contract.md) D7). `SizeClasses::from_logical` with the
600-unit threshold exists only as the Mock/deterministic fallback
([004](004-viewport-and-units.md) D7).

| Aspect | Compact (phone) | Tablet | Rule source |
|---|---|---|---|
| Layout | Single column; navigation replaces split presentation | May present master/detail **once** `mob.c06.split_pane` passes its profile | Plan semantic table; §4 above |
| Collections | Virtual list in core; no multi-column grid in core | Same core; grid/tree expansions eligible | §3.1 |
| Tabs | Adapted tab/navigation presentation | Same, with room for in-content tabs | §3.1 |
| Touch | 44-logical-unit minimum is an authoring guideline | Same | [004](004-viewport-and-units.md) D9 |
| Keyboard | Insets from `ViewportMetrics.keyboard`; overlay semantics are app-side | Same | [004](004-viewport-and-units.md) §7 |
| Orientation | Portrait and landscape both supported by the same metrics path | Same | [004](004-viewport-and-units.md) §7 |
| Windows/scenes | One root window per generation | One root window; multiple scenes remain gated | §3.1, plan "strategic debt" note |

Both profiles ship the same widget contract; only presentation and the
expansion gates differ. Apps branch on `capabilities()`/`DeviceProfile` values,
never on the platform name.

### 5.2 Navigation and actions (MOB-C08)

Intent-to-presentation mapping (the "adapted" summaries for §3):

| Desktop intent | Android presentation | iOS presentation | Observable contract |
|---|---|---|---|
| Menu bar item | App-bar action or overflow entry | Navigation/toolbar action | The same action event with stable ids |
| Keyboard shortcut | Hardware shortcut where present; otherwise the visible action | Same | Same action event; shortcut presence is a capability fact |
| Toolbar tool | App-bar/overflow tool | Navigation/toolbar item | Existing `Tool*` events (`ToolActivated`, `ToolToggled`, `ToolDropdown`, `ToolHovered`, `ToolContext`) |
| Context menu | Long-press context interaction | Context interaction | The attached menu's existing `MenuItemSelected { menu_id, item_id }` event |
| Window close / quit | Host-owned (Activity finish, back-out) | Host-owned (scene/application lifecycle) | `UiHost::is_exit_requested()` + `Terminating`; no synthetic `WindowClosed` on mobile |
| Back | System back gesture/button | Navigation affordance | Normalized back action; host glue never calls app code directly ([013](013-mobile-application-rfc.md) §2) |

---

## 6. Path-based desktop conveniences vs safe document resources

1. **Desktop keeps its conveniences.** Path-based `FileChooserDialog` results,
   path-based `Image` loading, and `app_data_dir` paths are unchanged on
   Mock/GTK/Win32/Cocoa. Nothing in this profile removes or deprecates them.
2. **Mobile document access is handle-based.** `FileChooserDialog` on mobile is
   Adapted to the system document provider and returns an opaque
   `ResourceHandle` ([006](006-resource-handles.md)); the
   `ResourceSelected` event replaces path-based selection events for document
   providers, and security-scoped grants live and die behind the handle.
3. **No synthetic paths.** Shared code must not stringify a handle or a content
   URI into a path; `ResourceHandle` deliberately exposes no URI/path accessor
   and is non-serializable. Code that needs the desktop path API branches on
   the capability/event contract, not on the platform.
4. **Prelude purity.** No `Activity`, `UIView`, JNI reference, Objective-C
   pointer, content URI, or security-scoped URL type appears in the portable
   prelude; backend-tier escape hatches may exist later but are excluded from
   capability manifests and parity claims (plan section 6 item 6).

---

## 7. Graphics-surface direction (MOB-C11)

Direction, not a design: no surface API is specified here, and nothing is
promised beyond the capability map.

1. **Canvas is the portable drawing core.** The migrated `Canvas` contract
   (B-118-B-131) plus `mob.c11.canvas` is the only graphics capability in the
   first-GA core profile. Pointer/touch coordinates stay logical, widget-local,
   top-left ([004](004-viewport-and-units.md) §9); touch normalization beyond
   portable pointer events is expansion work.
2. **Native GPU surfaces are capability-gated.** `VulkanCanvas` maps to an
   Android Vulkan surface (`mob.c11.vulkan_android`) and is refused on iOS with
   `Unsupported { OperationNotSupported }` — iOS is not promised Vulkan
   semantics (plan section 6 item 5).
3. **A provider-neutral surface is the eventual iOS path.** `mob.c11.graphics_surface`
   names the direction: a capability-gated surface backed by the platform's
   native GPU stack (Metal on Apple; Vulkan elsewhere), chosen by a funded
   spike. MoltenVK is one provider candidate among others, never the portable
   contract, and any provider must pass App Store, performance, lifecycle, and
   maintenance gates before a tier moves.
4. **No raw GPU handles in the prelude.** Native device/queue/context pointers
   remain backend-private; apps interact through the portable surface
   capability or use Canvas.

---

## 8. Unsupported-capability behavior (recap of the contract)

- Refusals use exactly `GuiError::UnsupportedCapability("mob.cNN.name")`; the
  payload is logging-only and never parsed ([005](005-capability-contract.md) §5).
- Refusal happens before any state or native mutation, is transactional, and is
  never a panic; "not in the profile" is represented in the capability map as
  `Unsupported { OperationNotSupported }`, not by a missing entry.
- Capability-gated widgets listed in §3 stay `Unsupported` on every platform —
  including Mock — until their [012](012-conformance-manifest.md) scenarios
  pass; Mock reports the same tier map so CI can assert refusals as first-class
  behavior ([005](005-capability-contract.md) §8).

---

## 9. Gates, maintenance, and honesty rules

1. **B-105 holds the freeze.** No mobile widget implementation stabilizes before
   the dual-host counter spike passes ([013](013-mobile-application-rfc.md) D7);
   this classification is the target, not a schedule.
2. **Tier movement** requires the implementing row done + scenario pass +
   snapshot/table update in the same change ([005](005-capability-contract.md)
   §9); re-classification of any row here is a backlog-visible event cited to
   its implementing row.
3. **No overclaiming.** Marketing and docs may describe only core-profile rows
   that are scenario-green; expansions are "experimental" until their gates
   pass (plan section 9 communication views).
4. **Maintenance cadence.** When a `WidgetKind` is added, a corresponding row
   must be added here before the kind can be used in a mobile example; when a
   kind is removed, its row retires with a note (ids are never reused).

---

## 10. Open questions

| # | Question | Owner |
|---|---|---|
| OQ-1 | Additive refusal ids for controls without a dedicated id today (Label, Button, ...): one per widget, or keep group-level (MOB-C04) refusals? Decide with the first implementation row that needs a per-widget refusal. | B-106/B-109 |
| OQ-2 | Is `ColorDialog` ever adapted on mobile, or refused on both platforms? Needs platform-convention evidence. | B-110/B-115 |
| OQ-3 | Clipboard: single adapted tier for text, or a separate id per payload family (text/image/file list)? | B-110/B-115 |
| OQ-4 | Tablet split presentation: expansion profile eligibility threshold (size classes only, or a named device matrix)? | B-109/B-111 |

---

## 11. Cross-dependencies

- **013 (B-103)** is the boundary this profile classifies against; §3 rows
  assume `Backend`/`UiHost` separation and the capability-map query path.
- **004/005/006/007** own every type this document names; a change there
  changes this profile by reference, not by forking text.
- **012 (B-143)** converts §3 classifications into scenarios; until then every
  row is provisional.
- **B-105** is the stabilization gate; **B-106** implements the conformance
  substrate that makes the core profile executable on Mock; **B-107/B-112**
  consume this classification when (and only when) their gates open.
- **B-110/B-115** deliver the platform services behind the adapted rows
  (pickers, navigation, clipboard, graphics) and resolve OQ-2/OQ-3.
- **Mobile plan section 7** (research-only mode) remains in force: this
  document authorizes no implementation work.
