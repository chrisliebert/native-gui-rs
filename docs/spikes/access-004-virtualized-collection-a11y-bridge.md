# Virtualized collection accessibility bridge evaluation (ACCESS-004)

Status: **evaluation and roadmap landed** (B-507, 2026-09-25). This document records the
viewport-only exposure of virtualized collections, surveys the native virtual accessibility
APIs per platform, defines the target contract, and recommends a staged implementation
roadmap. It changes no code.
Source: PhD defence critical review 2026-09-24 (Accessibility & HCI Reviewer, Vulnerability 4) —
"screen readers cannot inspect un-realized rows in virtualized data grids … outline the
planned `IAccessibleTable2` / AT-SPI Collection roadmap"
([`native-gui-docs/defense/defense-book-critical-review-2026-09-24.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/defense/defense-book-critical-review-2026-09-24.md)).
Related rows: **B-332** (Win32 UIA upgrade — landed provider root), **B-554** (Win32 UIA
provider completion — fragment/selection/pattern work in flight, same file), **B-333**
(empirical screen-reader audit, open), **B-206/B-207** (GTK/Cocoa accessibility bridges per
`crates/native-gui-core/src/access.rs` header), and the CAP-001 portable model (`crates/native-gui-core/src/access.rs`).
Evidence tiers: **T1** = repository code read 2026-09-25; **T3** = platform documentation
consulted 2026-09-25 (§8); **T6** = needs empirical verification (screen-reader transcripts,
GTK internals) before an implementation claim.

## 1. The gap, stated precisely

`AccessibleRole` maps every kind exhaustively (`DataGrid` → `Table`, `TreeView` → `Tree`,
`ListView`/`DataList` → `List`), and the model is deliberately metadata-only: "nothing here
claims that a native accessibility tree exists yet" (`crates/native-gui-core/src/access.rs`, CAP-001; T1). Per lane,
the reality for virtualized collections is:

| Lane | Control construction (T1) | What assistive technology can reach today |
|---|---|---|
| Win32 | `DataGrid` is a backend-owned custom window class: state in `GWLP_USERDATA`, custom `WM_PAINT` that computes `r_start..r_end`/`c_start..c_end` from the paint rect and scroll offsets and paints only viewport cells (frozen bands included) | One HWND with a UIA provider root (B-332; `uia_control_type` maps `Table` → `UIA_DataGridControlTypeId`). No row/cell elements, no grid/table patterns, no way to address an off-screen cell. Pattern/fragment/selection completion is the in-flight B-554 work |
| GTK4 | `DataGrid` is a single `gtk::DrawingArea` with a custom draw function rendering from clip extents; frozen rows/columns and selection live in `Rc<Cell>`/`Rc<RefCell>` state | One generic drawing widget in the AT-SPI tree. No table structure, no cells, no off-screen items |
| Cocoa | `DataGrid`/`TreeView` are native `NSTableView`/`NSOutlineView` in an `NSScrollView` with a delegate-backed row model | AppKit's built-in `NSAccessibilityTable`/`NSAccessibilityOutline` conformance (T3) — row/column/selected-row API present; off-screen row enumeration behavior needs empirical VoiceOver verification (T6, B-333) |

The user-visible consequence (the critique's point): with 100,000 rows, a screen-reader user
can inspect only the ~30 realized rows; the collection cannot be navigated, searched, or
verified non-visually beyond the viewport.

## 2. Native API survey

### 2.1 Windows

Two generations of APIs matter, and one naming correction matters for the roadmap:

- **MSAA (oleacc.h)**: the base `IAccessible` interface (name/role/state/location, child
  enumeration) is what `NativeGuiAccessible` implements (T1). The `Oleacc.h` interface index lists
  only `IAccessible`, `IAccessibleHandler`, `IAccessibleWindowlessSite`, `IAccIdentity`,
  `IAccPropServer`, `IAccPropServices` (T3) — **there is no `IAccessibleTable`/`IAccessibleTable2`
  in oleacc.h**. Those table interfaces belong to the **IAccessible2** specification family:
  a provider exposes them by answering `QueryInterface` on the object returned for
  `WM_GETOBJECT`/`OBJID_CLIENT`. `windows-rs` ships no IA2 bindings, so implementing them
  means declaring the interfaces manually (`windows::core::interface!`) or hand-rolling
  vtables — a real, avoidable cost, since the modern consumers no longer need IA2:
- **UI Automation (uiautomationcore.h)** — the provider-side family, verified against the
  documented interfaces (T3):
  - `IGridProvider` — `get_RowCount`, `get_ColumnCount`, `GetItem(row, column)`; "the
    children of this element must implement `IGridItemProvider` and be organized in a
    two-dimensional logical coordinate system" (T3). This is the pattern a custom-drawn grid
    is expected to serve as `IUIAutomationGridPattern` to clients.
  - `ITableProvider` / `ITableItemProvider` — row/column headers and header items for the
    table flavour (named from the same family; validate exact method set at implementation).
  - `IItemContainerProvider::FindItemByProperty` — container lookup by item property for
    virtualized containers (T3).
  - `IVirtualizedItemProvider::Realize` — "makes the virtual item fully accessible as a UI
    Automation element"; the provider may return a placeholder element that is realized on
    demand, which is precisely the virtualized-grid requirement (T3).
- Client reality: NVDA and Narrator are UIA-first; Narrator is UIA-only. That makes the UIA
  provider family the correct investment, with IA2 as a compatibility footnote rather than
  the target (T3/T6 — the audit below is desk-level; empirical transcripts are B-333).

### 2.2 Linux (GTK4 + AT-SPI2)

- AT-SPI2 defines a `Table` interface (cell access by row/column, headers) and a `Collection`
  interface (bulk queries such as GetMatches/GetMatchesIn/GetMatchesFrom) that Orca uses to
  enumerate and navigate collections; these are served by the toolkit's accessibility bridge,
  not by application widgets directly.
- GTK4's accessibility tree mirrors the **widget** tree: `GtkAccessible` exposes role,
  properties, and relations for existing widgets but provides no public API to graft virtual
  children onto a single widget. A `GtkDrawingArea` therefore cannot be transformed into a
  virtualized table in place. The credible routes are (a) reimplement the grid on a GTK4
  collection widget (`GtkColumnView`/`GtkGridView` + `GListModel` + cell factories), where the
  toolkit's own a11y implementation supplies structure and lazy items, or (b) declare the
  viewport-only limitation as a capability. GTK internals behind (a) are T6 and need the
  Xvfb/Orca lane.

### 2.3 macOS

- `NSAccessibilityTable` is a role-based protocol; AppKit's `NSTableView` and `NSOutlineView`
  already conform (T3), and `NSOutlineView` inherits from it via `NSAccessibilityOutline`.
  The required member is `accessibilityRows()` (row elements), with visible/selected
  rows/cells/columns and header element accessors alongside (T3). Because the Cocoa lane
  already uses these two native classes (T1), the structural work is mostly verification:
  whether AppKit generates row elements for off-screen rows on demand for view-based tables,
  and whether our delegate/model wiring preserves cell values, coordinates, and selection
  state for VoiceOver (T6 — Stage 2, feeding B-333).

## 3. Target contract (what "bridged" means for this project)

The portable model stays the source of truth; per-lane bridges project it. For virtualized
collections the contract adds these rules:

1. **Counts always reported**: total row count and column count are available to AT clients
   without realizing rows.
2. **Addressable cells**: any `(row, column)` can be resolved to an element (realized or
   placeholder) exposing role, name/value, grid coordinates, and state (selected, enabled,
   focusable).
3. **Lazy realization**: AT navigation across a 100,000-row grid must not instantiate
   100,000 rows. Per-query cost is O(1) cell lookups; enumeration honours viewport-adjacent
   caching only.
4. **Selection coherence**: the selection exposed to AT is the shared selection model
   (multi-select included), not the paint state.
5. **No event storms**: structural events (row inserted/removed, model replaced) are raised on
   model changes; scrolling does not spam structure-changed events.
6. **Honest absence**: a lane that cannot provide the structure reports the documented
   capability gap (typed error/diagnostic + documentation), never a half-populated tree or a
   silent no-op — the CAP-001/ADV-002 honesty rule applies to accessibility exactly as it
   does to widgets.
7. **Mock-first conformance**: the contract is expressed against the Mock/headless model
   (a row/cell query API over `DataGridModel`), so CI proves the semantics with no screen
   reader; native transcripts are evidence, not the test harness.

## 4. Per-widget / per-lane exposure matrix

| Widget | Win32 today (T1) | GTK today (T1) | Cocoa today (T1) | Target |
|---|---|---|---|---|
| `DataGrid` | single element, role Table→DataGrid control type, no cells | single drawing widget | `NSTableView` + `NSAccessibilityTable` (verification pending) | counts + cell addressing + lazy realization on all lanes (or documented gap) |
| `TreeView` | backend-owned tree control (construction to be re-verified when scheduling; its AT exposure was not part of the B-332 measured set) | `gtk::ListBox` with real row widgets (not virtualized; AT-SPI sees every row) | `NSOutlineView` (`NSAccessibilityOutline`) | hierarchy exposed; large-tree virtualization is a separate concern from a11y |
| `ListView`/`DataList` | native list box / report view (row widgets exist, not virtualized) | `gtk::ListBox` row widgets | `NSTableView` | no change expected; keep counts/selection exposed |

The virtualized-collection gap is therefore **DataGrid on Win32 and GTK4** first, Cocoa
verification second; the `TreeView`/`ListView` gap is the opposite (structure exists, but on
GTK lists are fully realized, so no a11y gap — a scale concern instead).

## 5. Recommended roadmap

Stages are ordered by evidence value per unit of effort. Suggested labels are for the
scheduling owner to file as real rows; this evaluation creates none.

**Stage 0 — documentation honesty (immediate, no code).**
State the current viewport limitation where the book and widget reference describe
accessibility, referencing this document; keep the CAP-001 header text ("no native
accessibility tree claim") as the anchor. This is the critique's minimal ask and costs one
docs pass (book work follows its own skill and source mapping).

**Stage 1 — Win32 provider completion (ACCESS-004a; extends B-332/B-554, same file as B-554).**
Build on the landed provider root and the in-flight fragment/selection work (do not duplicate
B-554's sub-parts): implement `IGridProvider` (+ `ITableProvider` headers where the model has
them), `IGridItemProvider` on row/cell elements addressed by `(row, column)` including items
outside the realized viewport, `IItemContainerProvider`/`IVirtualizedItemProvider` for
lookup-by-property and realize-on-demand, counts from the model, and selection mapped from
`DataGridState.selection`. Verification: the existing Win32 UIA test harness extended with
(a) count assertions for an unrealized 100,000-row model, (b) `GetItem` for an off-screen
coordinate, (c) realize-then-query placeholder behaviour, (d) selection round-trip, (e) a
perf guard proving query cost does not scale with row count or force painting. NVDA/Narrator
transcripts come from B-333.

**Stage 2 — Cocoa verification (ACCESS-004b; feeds B-333).**
VoiceOver walkthrough of `gui_widget_data_grid` / `gui_file_manager` on the existing
`NSTableView`/`NSOutlineView` path; record announcements, off-screen navigation, and cell
value exposure; fix delegate gaps (values, coordinates, selected rows) that the transcripts
surface. Mac-gated; no host-side work is possible.

**Stage 3 — GTK4 decision (ACCESS-004c; requires its own spike + Xvfb/Orca lane).**
Evaluate (a) migrating the DataGrid to a GTK4 collection widget whose toolkit a11y provides
structure and lazy items, versus (b) an explicitly documented capability gap. The spike must
answer: does the GTK4 toolkit expose AT-SPI Table/Collection for `GtkColumnView`/`GtkGridView`
with lazy items (T6), and what would the migration cost do to the existing grid behavior
(frozen panes, variable row heights, custom paint)? Until it lands, GTK's DataGrid keeps the
documented viewport limitation.

**Stage 4 — conformance and closure.**
Extend the advanced-controls test plan's accessibility cases with the §3 semantics on the
Mock contract (headless), plus lane transcripts as evidence; close ACCESS-004 only when the
per-lane matrix in §4 shows no unlabeled gap.

## 6. Screen-reader / client capability matrix (desk audit)

| Client | Primary mechanism | What it needs from us | Status |
|---|---|---|---|
| Narrator (Windows) | UIA only | `IGridProvider`/`IGridItemProvider`/virtualized-item support on the DataGrid element | Not implemented (Stage 1) |
| NVDA (Windows) | UIA first, MSAA/IA2 fallback | Same as Narrator; IA2 tables only matter for legacy paths | Not implemented (Stage 1) |
| Orca (Linux) | AT-SPI2 (Table/Collection) | Toolkit-served structure — either a GTK4 collection widget or a documented gap | Blocked on Stage 3 |
| VoiceOver (macOS) | NSAccessibility | Correct rows/columns/selection from the native table path | Structurally present; verification pending (Stage 2) |

Empirical transcripts for this matrix are B-333's deliverable; nothing here substitutes for
them.

## 7. Open questions

1. Does the DataGrid's model API (`DataGridModel`) need an explicit `cell_accessible_text`
   hook for value formatting (dates, numbers), or is `value_at` sufficient? (Decide in
   Stage 1 against NVDA output.)
2. Should the Mock contract expose virtualized accessibility queries directly on
   `DataGridModel`, or via a dedicated test helper? (Prefer the model, so all lanes share one
   oracle.)
3. Does B-554's fragment work already cover row/cell placeholder semantics enough that Stage 1
   is a bounded extension rather than a second design? (Re-read its landed notes before
   scheduling.)
4. Is the GTK migration acceptable as a Grid-behavior change, or must the drawing-grid keep
   pixel-identical painting with a separate a11y path? (Stage 3 spike input.)

## 8. Sources

Repository (T1, read 2026-09-25): `crates/native-gui-core/src/access.rs` (CAP-001 model and bridge rules);
`crates/native-gui-win32/src/lib.rs` (DataGrid class, `WM_PAINT` realization, `NativeGuiAccessible`,
`NativeGuiUiaProvider`, `uia_control_type`; B-332 doc comment); `crates/native-gui-gtk/src/lib.rs`
(`NativeDataGrid` drawing area, `grid_visible_anchor`, scroll helpers);
`crates/native-gui-cocoa/src/lib.rs` (collection bridge, `NSTableView`/`NSOutlineView` creation);
`docs/backlog.md` (B-332 done, B-554 in flight, B-333 open);
[`native-gui-docs/defense/defense-book-critical-review-2026-09-24.md`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/defense/defense-book-critical-review-2026-09-24.md) (Vulnerability 4).

Platform documentation (T3, consulted 2026-09-25):

- UIA provider interfaces: `IGridProvider` (`get_RowCount`, `get_ColumnCount`, `GetItem`;
  children implement `IGridItemProvider`) —
  <https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nn-uiautomationcore-igridprovider>;
  `IItemContainerProvider::FindItemByProperty` —
  <https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nn-uiautomationcore-iitemcontainerprovider>;
  `IVirtualizedItemProvider::Realize` —
  <https://learn.microsoft.com/en-us/windows/win32/api/uiautomationcore/nn-uiautomationcore-ivirtualizeditemprovider>.
- MSAA surface check: `Oleacc.h` interface index (no table interfaces in oleacc.h) —
  <https://learn.microsoft.com/en-us/windows/win32/api/oleacc/>.
- macOS: `NSAccessibilityTable` (role-based protocol; conforming types `NSTableView`,
  `NSOutlineView`; `accessibilityRows()` required) —
  <https://developer.apple.com/documentation/appkit/nsaccessibilitytable>.
- AT-SPI2 `Table`/`Collection` interface family (GNOME project documentation; page moved at
  consultation — re-verify the exact method set at Stage 3):
  <https://gitlab.gnome.org/GNOME/at-spi2-core>.
