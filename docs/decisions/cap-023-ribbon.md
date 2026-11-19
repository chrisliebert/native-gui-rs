# CAP-023 decision: ribbon navigation model

- **Backlog row:** B-176 (CAP-023), lane L12 of the 2026-09-25 wave
- **Status:** decision recorded 2026-09-25 - **keep menus plus toolbar; no ribbon model.** The
  evaluation gate in the row ("after B-099 ships and adopter demand is documented") is **not
  met** on either count today, and is stated explicitly in section 6. If demand ever arrives,
  the first admissible answer is a *composed* pattern (Tabs pages + grouped Toolbars + one
  command enum), not new shell; a first-class model requires the full gate.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`ribbon` row and register entry),
  an internal research catalog of the upstream wxWidgets samples (2026-09-12; no longer kept in the repo),
  `docs/roadmaps/widget-expansion-roadmap.md` section 14 (Toolbar), `docs/backlog.md` (B-098, B-099,
  B-390-B-394), `crates/native-gui-core/src/toolbar.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/menus.rs`, `crates/native-gui-core/src/routes.rs`, `ADOPTERS.md`.

## 1. Problem statement

The wxWidgets `ribbon` class covers ribbon pages/panels, button bars, galleries, dropdown/
hybrid/check tools, art providers, dynamic page/panel changes, layout orientation, DPI, and
keyboard key tips - rendered by wxWidgets' *generic* renderers ("may differ from native
conventions"). The audit parks it as **API first** with the condition: *"Consider only after
Toolbar ships and adopter demand justifies the larger navigation model."*

The row asks for a gated evaluation: whether a ribbon (pages, groups, stateful tools,
contextual tabs) should exist *on top of the Toolbar primitives* once B-099 ships and demand is
documented - otherwise recommend keeping menus plus toolbar. It must state the adopter gate
explicitly, and any answer must *"reuse Toolbar state/events and menu command interoperability
with no bespoke rendering."*

## 2. Evidence from the current codebase

**The Toolbar program is mid-flight; the gate's first condition is not met.**

- Shared model shipped: `crates/native-gui-core/src/toolbar.rs` (B-098, done 2026-09-16) with `ToolId`
  (application-owned, never reused), `ToolSpec` (label, tooltip, `IconRole` icon, display mode,
  enabled/visible, checkable/checked, radio group, dropdown), `ToolbarItem`/`Separator`,
  `ToolbarOrientation`, and the full event vocabulary in `crates/native-gui-core/src/events.rs`:
  `ToolActivated`, `ToolToggled` (one event per changed radio peer; programmatic
  `set_tool_state` never echoes), `ToolDropdown`, `ToolHovered`, `ToolContext`.
- Backend lanes: Win32 done (B-390), GTK done + Linux evidence (B-391), **Cocoa composition
  still open (B-392)**; the example pair landed (B-393). Adoption of `gui_file_manager`, the
  DataGrid demo, and `gui_wysiwyg_editor` (**B-394**) and the parent **B-099 are still open**.
  "After B-099 ships" therefore means: B-392 + B-394 + B-099 closed, plus no new toolbar
  regressions.
- The Toolbar roadmap section already excludes this work from v1: *"Non-goals. Docking/ribbon
  (B-168/B-176), per-tool custom popup rendering beyond menus, drag-to-rearrange, toolbar
  persistence"* (`docs/roadmaps/widget-expansion-roadmap.md` section 14).

**Command interoperability exists and is the right substrate.**

- Menus: `MenuItemId` + `Ui::add_menu_item` / `on_menu_item_selected` (`crates/native-gui-core/src/menus.rs`,
  `crates/native-gui-core/src/ui.rs`); examples map menu ids to one application command enum (the file manager's
  `Action`-style pattern).
- Toolbar: the same shape - `ToolId` in, `ToolEvent*` out.
- `Routes<M>` (`crates/native-gui-core/src/routes.rs`) already maps **both** widget events and **menu ids** to typed
  application messages (`menu: HashMap<MenuItemId, Mapper<M>>`), so "one command, two
  surfaces" is a shipped pattern, not a design problem.

**Adopter demand: none documented - the gate's second condition is not met either.**

- `ADOPTERS.md`: "None yet". No backlog row, audit, or research note cites an adopter asking
  for ribbon-style navigation. The only adjacency is the `mediaplayer`-style "someday" parking.
- The upstream catalog research recommends **Defer** for `aui`/`ribbon` workspaces:
  *"native conventions, persistence, accessibility, and custom rendering are too large for the
  current small core"* (research note, item 21).

**The native-controls constraint decides the shape.**

- Windows has the Ribbon Framework, but GTK4 and AppKit have no ribbon control. wxWidgets can
  offer a cross-platform ribbon only because it draws its own generic shell - exactly the
  "bespoke rendering" the row forbids and the project positions against.
- The composition primitives that *do* exist are real: `Tabs` (pages, dynamic
  `set_tab_items` for contextual appearance), `Toolbar` groups (stateful tools, radio groups,
  dropdowns per T3/T4), `Container`/`GroupBox` shell, `SplitPane`, tooltips, and the
  accessibility work (per-tool names are required by T4; icons are never the only name).

## 3. Options and trade-offs

| Option | What it means | Trade-offs |
|---|---|---|
| **A. Composed pages + grouped toolbars (admissible fallback)** | A documented pattern, not a widget: `Tabs` for pages, a `Toolbar` (or `GroupBox` bar) per group, contextual pages by adding/removing tab items, one app command enum driven through `Routes<M>` from both `ToolId` and `MenuItemId`. | Uses only shipped primitives; no bespoke shell; keyboard/accessibility inherit from `Tabs`/`Toolbar`. Costs: it *is* a ribbon visually only where tabs+toolbars read as one; no galleries; grouping is layout work in the app. This is the right first response when demand appears - and likely sufficient. |
| **B. First-class portable ribbon model** | New model: pages, groups, contextual tabs, galleries, key tips, dynamic panels. | Requires native reality checks per platform (only Windows has a framework; GTK/macOS must compose or draw), accessibility and keyboard key-tip parity, art-provider integration, DPI, and a large manifest - while violating "no bespoke rendering" if any target needs drawn shell. No demand, no capacity; wx itself only matches the surface via generic renderers. Rejected now. |
| **C. Windows-only native Ribbon Framework capability** | A Windows-gated capability hosting `uiribbon`. | Introduces a second navigation paradigm and a divergent API for one platform; accessibility/keyboard contracts diverge; contradicts the shared-model-first convention. Not recommended; record as a rejected option, revisitable only under the same gate with Windows-specific adopters accepting platform-only scope. |
| **D. Keep menus plus toolbar (recommended)** | Status quo; menus for command surfaces, Toolbar for stateful tools; composition recipe available if needed. | Honest and free; the `ribbon` sample family remains unported and must be stated as such. World-class desktop apps overwhelmingly ship menu+toolbar/menu+command surfaces on these platforms, so the gap is real but low-severity. |

## 4. Recommendation

**Option D - keep menus plus toolbar; do not build a ribbon model.** Concretely:

1. No new `WidgetKind`, no ribbon vocabulary, no galleries, no key tips; the audit's `ribbon`
   row stays "consider only after" - now with the explicit gate below.
2. The admissible future path is **Option A as a documented composition recipe** (a docs/example
   artifact, not a widget): pages as `Tabs`, groups as toolbars/group boxes, contextual pages
   by dynamic tab items, command interop through one app enum mapped to both `ToolId` events
   and `MenuItemId` events via `Routes<M>`.
3. **Option B is only reachable through the gate in section 6**, and even then must reuse
   `Toolbar` state/events (`ToolId`, `ToolToggled`, radio groups, `ToolDropdown`) and menu
   command ids without parallel state, and must not introduce drawn shell on any target.
4. **Option C is declined** for this wave; it remains visible as a rejected option with its
   platform-divergence cost recorded.

## 5. Consequences

- The wx `ribbon` sample class remains **API first / gated**; nothing is scheduled or implied.
  Any example must not fake a ribbon with images or custom-drawn bands.
- Toolbar adoption (B-394) proceeds unaffected; its non-goals already reflect this decision.
- Adopters needing page-grouped tool surfaces can compose them today (Tabs + Toolbar) with
  documented keyboard/accessibility behavior; the recipe lives in the docs of the eventual
  follow-up, not in new library code.
- No capacity, dependency, or roadmap change; the advanced-controls plan is untouched.

## 6. The adopter gate (explicit)

A future ribbon proposal may be filed **only if all of the following hold**, and any acceptance
must cite the evidence:

1. **Toolbar baseline:** B-392, B-394, and the B-099 parent are closed (Cocoa composition
   smoke + example adoption landed), and at least one release has shipped with the Toolbar
   model stable.
2. **Demand:** at least three written adopter use cases for ribbon-class navigation
   (pages/groups/contextual tabs), including at least one in-repo or named production
   application whose workflow was *attempted* with the Option A composition and documented as
   insufficient (contextual tab switching under a stable page set is the strongest signal).
3. **No bespoke rendering:** the proposed shape reuses `Toolbar` state/events and menu command
   interop, and on every platform either composes native controls or uses a native ribbon
   framework - no drawn shell, no art-provider-only fake.
4. **Accessibility and keyboard:** a per-platform plan for per-tool names/roles, traversal, and
   the key-tip equivalent (where the platform has one) is accepted before implementation.
5. **Capacity:** a B-068-style rebaseline funds it without displacing committed
   PropertyGrid/StyledText/WebView work.

**Kill criteria (if a spike is ever started):**

- Kill back to Option A if the composition recipe demonstrably serves every documented adopter
  (expected outcome).
- Kill if parity on any target requires drawn shell or an art-provider-only imitation.
- Kill if the model cannot reuse `ToolId`/toolbar events and `MenuItemId` interop without
  parallel state or event echoes.
- Kill galleries and key tips from any bounded tier outright - they are out of scope by
  definition, not "later".
- Kill if accessibility/keyboard parity cannot be planned per platform at gate time.

**Acceptance criteria for this record:** this document exists and is referenced from the B-176
result row; the audit's condition is answered ("keep menus plus toolbar; gate stated"); the
widget-expansion-roadmap non-goal line and B-099/B-394 workstream are unchanged; no widget,
example, or dependency lands from this decision.

## 7. Open questions

1. **Demand detection** - no channel currently collects "ribbon wanted" evidence; the next
   review should treat the Option A attempt (documented by an adopter) as the trigger, not
   informal preference.
2. **Windows-only appetite** - if a Windows-first adopter appears, weigh Option C against
   Option B; Option C's divergence cost must be re-evaluated, never assumed.
3. **Tabs performance** - the composition recipe assumes `Tabs` page switching is cheap at
   ribbon page counts (5-10); confirm during the first adopter attempt.
4. **Key-tip conventions** - there is no portable accelerator-precedence work beyond the
   keyboard/CAP-002 contract; any key-tip claim inherits that dependency.

## 8. References

- `docs/audits/wxwidgets-sample-audit.md` - `ribbon` disposition row and capability register entry
  (B-176 gate wording).
- Internal wxWidgets upstream samples research catalog (2026-09-12; no longer kept in the repo) -
  `ribbon` sample scope (pages/panels/galleries/key tips via generic renderers); Defer
  recommendation for `aui`/`ribbon` workspaces.
- `docs/roadmaps/widget-expansion-roadmap.md` section 14 - Toolbar T1-T4, backend compositions, and the
  v1 non-goals that already exclude ribbon.
- `docs/backlog.md` - B-098/B-099 (Toolbar program), B-390-B-394 (children and adoption),
  B-168 (docking, sibling deferral).
- `crates/native-gui-core/src/toolbar.rs`, `crates/native-gui-core/src/events.rs` (tool events), `crates/native-gui-core/src/menus.rs` + `crates/native-gui-core/src/routes.rs`
  (`MenuItemId` routing), `ADOPTERS.md` (demand evidence).
