# PG-004 Decision Contract: PropertyGrid Selection, Columns, Sort/Filter, and Batch Operations (P6–P8)

- **Backlog row:** B-075 (PG-004), lane L1 (adv-propertygrid-selection-batch) of the 2026-09-30 wave.
- **Status:** **Design contract landed 2026-09-30 — implementation NOT started.** This document is the normative specification and acceptance contract that the P6–P8 implementation rows must satisfy.
- **Scope:** Capability groups P6 ("Selection and Focus"), P7 ("Columns and Splitters"), and P8 ("Sort, Filter, and Batch Operations") of the PropertyGrid advanced control family (`docs/roadmaps/advanced-controls-five-year-plan.md`). Builds directly upon the shared model in `crates/native-gui-core/src/properties.rs` (PG-001/PG-002, B-072/B-073), the native editor design contract (PG-003, B-074, `docs/decisions/pg-003-native-property-grid-editors.md`), and the advanced control architecture RFC (ADV-002, B-358/B-359).
- **Sources read:** `docs/roadmaps/advanced-controls-five-year-plan.md` (Section 2, Bet 2, P1–P10 manifest), `crates/native-gui-core/src/properties.rs` (`PropertyId`, `PropertyValue`, `PropertyEditor`, `PropertyModel`, `PropertyEvent`, `ProjectionMode`, `PropertyRow`, `ChangeToken`, `DenialReason`), `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/focus.rs`, `docs/quality/advanced-controls-test-plan.md` (§7 cases PG-P6-001..005, PG-P7-001..005, PG-P8-001..007), `docs/spikes/advanced-control-architecture-rfc.md` (`PropertyGridBackend`, `DecisionToken`, `host_advanced_control`), `docs/decisions/pg-003-native-property-grid-editors.md`.

---

## 1. Problem Statement

The PropertyGrid control must scale from an isolated single-property inspector into an industrial desktop configuration and data-editing engine. While capability groups P1/P2 established the typed hierarchical property tree (`crates/native-gui-core/src/properties.rs`, B-072), P4/P5 established two-phase validation and mutation events (B-073), and P3 established the 9 native inline editors (`docs/decisions/pg-003-native-property-grid-editors.md`, B-074), real-world CAD, game-engine, and developer tools impose three critical operational requirements:

1. **P6 Selection and Focus:** Inspecting and operating on multiple properties simultaneously (bulk changes, copy/paste, multi-row reset) requires flexible selection models (single, contiguous range, disjoint sets) that decouple keyboard focus traversal from selection anchors and preserve selections through dynamic tree sorting and filtering.
2. **P7 Columns and Splitters:** Property presentation requires multi-column metadata (e.g. Property Name, Value, Units, Description, Status), user-draggable splitters with persistent width storage across application sessions, in-place label renaming for user-defined schemas, flat alphabetic versus grouped categorized projection modes, and real-time filtering that dynamically prunes rows while maintaining ancestral context.
3. **P8 Batch Operations and Virtualization:** Populating or mutating thousands of properties cannot trigger thousands of discrete UI redraws, layout reflows, or intermediate events. The control must provide atomic `freeze()`/`thaw()` transaction brackets with event coalescing and rollback capability, alongside a virtualization architecture capable of smoothly rendering and navigating 10,000+ properties at a guaranteed <= 1,000 ms load budget and <= 50 ms commit budget.

---

## 2. Source Audit: Existing Foundations vs. Gaps Closed

### Existing Foundations in `src/`

| Symbol / Concept | Location | Status & Role in PG-004 |
|---|---|---|
| `PropertyId` | `crates/native-gui-core/src/properties.rs` | Stable 64-bit identifier. Never reused. Remains invariant across sort/filter projections. |
| Single `selected` | `crates/native-gui-core/src/properties.rs` | Currently stores `Option<PropertyId>`. Restricted to single selection. |
| `ProjectionMode` | `crates/native-gui-core/src/properties.rs` | Currently supports `Categorized` and `CategoryFree`. Needs extension for sorting/filtering. |
| `PropertyRow<'a>` | `crates/native-gui-core/src/properties.rs` | Projected row containing `id`, `depth`, `category`, `label`, `value`, `editor`, `expanded`, `selected`. Needs column support and multi-select markers. |
| `PropertyEvent` | `crates/native-gui-core/src/properties.rs` | `SelectionChanged { previous, current }` only handles single `Option<PropertyId>`. |
| Subtree removals | `crates/native-gui-core/src/properties.rs` | `remove(id)` cleans single selection; needs extension for multi-select pruning. |
| Flyweight editors | `docs/decisions/pg-003-native-property-grid-editors.md` | Active inline editor activation state machine. Requires integration with selection focus and virtualization boundaries. |

### Gaps Closed by this PG-004 Contract

1. **Multi-Selection Models:** Formalizes `SelectionMode` (`Single`, `Multiple`, `Extended`) and decoupled navigation focus (`focus_id`) from selection ranges (`selected_ids: BTreeSet<PropertyId>`).
2. **Projection-Preserved Selection:** Specifies exact rules for retaining selections when nodes are filtered out or collapsed, preventing accidental deselection.
3. **Multi-Column Specification & Splitters:** Defines column schemas (`PropertyColumnSpec`), layout constraints, interactive splitter dragging, and persistent serialization in `Ui`.
4. **In-Place Label Editing:** Introduces two-phase label renaming for custom property keys with collision validation.
5. **Sorting & Filtering Projections:** Defines alphabetic vs categorized ordering and text/regex filtering with automatic ancestor reveal.
6. **Batch Transaction Brackets:** Specifies nested `freeze()`/`thaw()` brackets, event coalescing, and atomic rollback on validation failure.
7. **Virtualization Foundation:** Defines the viewport windowing engine, row height estimation, O(1) hit testing, and Mock oracle for 10,000-property datasets.
8. **Normative Test Cases:** Provides 17 detailed behavioral specifications (PG-P6-001..PG-P8-017).

---

## 3. P6: Selection and Focus Contract

```
+------------------------------------------------------------------------------------+
| [Cat] Transform                                                                    |
|   ├── Position.X            | 12.0 mm   | [ Units: mm ] (Focused, Selected)        |
|   ├── Position.Y            | 48.0 mm   | [ Units: mm ] (Selected)                 |
|   └── Position.Z            |  0.0 mm   | [ Units: mm ] (Selected, Disjoint Range) |
| [Cat] Material                                                                     |
|   └── Diffuse Color         | #FFFFFF   | [ Swatch    ]                            |
+------------------------------------------------------------------------------------+
```

### 3.1 Selection Modes

The PropertyGrid supports three distinct selection modes configured via `set_selection_mode`:

```rust
/// Selection behavior for the PropertyGrid control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertySelectionMode {
    /// No selection permitted. Read-only inspection views.
    None,
    /// Exactly zero or one property or category may be selected at a time.
    Single,
    /// Standard desktop multi-selection: click replaces selection, Shift+click extends
    /// contiguous range from anchor, Ctrl+click toggles individual disjoint items.
    Extended,
    /// Simple multi-selection: click toggles item selection state without modifier keys.
    Multiple,
}
```

### 3.2 Focus vs. Selection Decoupling

In desktop GUI paradigms, **Keyboard Focus** (the active cell or caret receiving input events) is conceptually distinct from the **Selection Set** (the set of rows subject to bulk actions):

- **Focus ID (`focus_id: Option<PropertyId>`):** Identifies the single node in the grid that currently has the visual focus rectangle and keyboard navigation focus.
- **Anchor ID (`anchor_id: Option<PropertyId>`):** Identifies the starting point of an active range selection gesture (initiated via Shift+Click or Shift+Down).
- **Selection Set (`selected: BTreeSet<PropertyId>`):** The set of all currently selected node IDs.

### 3.3 Keyboard and Mouse Selection Interaction Matrix

| Action / Gesture | Mode = Single | Mode = Extended | Mode = Multiple |
|---|---|---|---|
| **Click Row** | Selects row, sets focus, clears previous. | Selects row, sets anchor and focus, clears previous. | Toggles row selection, sets focus. Previous selection retained. |
| **Ctrl + Click** | Equivalent to plain click. | Toggles clicked row in `selected`. Sets focus. Anchor remains unchanged. | Toggles clicked row in `selected`. Sets focus. |
| **Shift + Click** | Equivalent to plain click. | Selects contiguous range in visible projection from `anchor_id` to clicked row. Retains disjoint items selected prior to range start. Sets focus. | Toggles clicked row. |
| **Up / Down** | Moves focus and selection to previous/next visible row. | Moves focus and selection to previous/next visible row; clears multi-selection. | Moves focus only; selection set unchanged. |
| **Shift + Up / Down** | Moves focus and selection. | Keeps `anchor_id`, extends or contracts selection range to new focus row. | Moves focus only. |
| **Ctrl + Up / Down** | Moves focus and selection. | Moves focus rectangle without modifying the selection set. | Moves focus rectangle without modifying selection. |
| **Space** | Activates or toggles row. | In combination with Ctrl+Arrow: toggles focused row in/out of selection. | Toggles focused row in/out of selection. |
| **Ctrl + A** | Selects current focused row. | Selects all visible, selectable property rows in current projection. | Selects all visible rows. |
| **Escape** | Closes editor or clears selection. | If editor active: cancels editor. If no editor: clears selection set. | Clears selection set. |

### 3.4 Selection Invariants & Hidden/Filtered State

1. **Stable ID Retention:** The selection set is persisted as a `BTreeSet<PropertyId>`. Node indices are never used as canonical selection keys.
2. **Hidden / Collapsed Nodes:** When a category is collapsed or a property is hidden via `set_hidden(id, true)`:
   - Selected nodes inside the collapsed/hidden subtree **remain in `PropertyModel.selected`**.
   - They do **not** visually render or respond to direct keyboard shortcuts.
   - Bulk operations (e.g. bulk value mutation or deletion) query `selected_visible()` vs `selected_all()` explicitly.
3. **Filtered Nodes:** When dynamic text filtering hides a selected node:
   - The node remains in `PropertyModel.selected`.
   - If the filter is subsequently cleared, the node reappears in its selected state.
4. **Permanent Removal:** When `PropertyModel::remove(id)` is executed:
   - The removed node and all its descendants are pruned from `PropertyModel.selected`.
   - If `focus_id` or `anchor_id` was among the doomed nodes, they are reset to the nearest surviving sibling or parent.
   - Emits `PropertyEvent::MultiSelectionChanged`.
5. **Active Editor Teardown:** If an inline editor is active on node `A`, and the user initiates a multi-selection gesture that excludes `A` (e.g. clicking node `B`), the active editor on `A` is automatically committed (`request_change` is invoked). If validation fails and the change is vetoed, selection transition is cancelled and focus remains on `A`.

---

## 4. P7: Columns, Splitters, Sort, and Filter Contract

```
+----------------------------------------------------------------------------------------------+
| Property Label             | Value                         | Units | Description     | Status |
| [<-- Splitter 0 -->]       | [<-- Splitter 1 -->]          |       |                 |        |
+----------------------------------------------------------------------------------------------+
| Core Properties            |                               |       | Core specs      |        |
|   ├── Operating Voltage    | 3.3                           | V     | Nominal bus V   | Custom |
|   ├── Clock Frequency      | 120.0                         | MHz   | Internal PLL    | Default|
|   └── Max Current          | 450                           | mA    | Peak draw       | Override
+----------------------------------------------------------------------------------------------+
```

### 4.1 Multi-Column Architecture

The PropertyGrid defaults to a standard 2-column layout (Label, Value), but supports arbitrary multi-column configurations:

```rust
/// Column identifier within a PropertyGrid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PropertyColumnId(pub u16);

/// Alignment of text and editors within a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertyColumnAlignment {
    Left,
    Center,
    Right,
}

/// Specification for a PropertyGrid column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyColumnSpec {
    pub id: PropertyColumnId,
    pub title: String,
    pub width: u32,
    pub min_width: u32,
    pub max_width: Option<u32>,
    pub resizable: bool,
    pub visible: bool,
    pub alignment: PropertyColumnAlignment,
}
```

- **Column 0 (Canonical Label):** Displays property labels and hierarchy indentation (tree expansion chevrons). Always resizable unless explicitly locked.
- **Column 1 (Canonical Value):** Displays formatted value text and hosts active inline editors.
- **Auxiliary Columns (2+):** Display supplementary metadata:
  - *Units:* Dimension labels (e.g., `px`, `ms`, `kg`, `V`).
  - *Description:* Tooltip / documentation summary.
  - *Status:* State badges (e.g., "Default", "Modified", "Locked", "Inherited").
  - *Custom Attributes:* Read-only or editable custom strings.

### 4.2 Splitter Interaction & Persistent Storage

1. **Splitter Interaction:** Resizing occurs by dragging the vertical divider between column headers.
   - During active drag, splitters provide live visual updates.
   - Columns are clamped to `min_width` (minimum 40 px default) and `max_width`.
   - Proportional remaining width is allocated to the Value column when the container window resizes.
2. **Persistent Storage in `Ui`:** Column configurations are saved in the `Ui` manager state or application settings:

```rust
/// Persistent geometry and layout state for PropertyGrid columns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PropertyGridColumnLayout {
    pub columns: Vec<(PropertyColumnId, u32)>, // ID and explicit pixel width
}
```

The application can retrieve and restore layout state:
- `Ui::property_grid_get_column_layout(widget_id) -> PropertyGridColumnLayout`
- `Ui::property_grid_set_column_layout(widget_id, layout) -> GuiResult<()>`

### 4.3 In-Place Label Renaming

Custom properties in dynamic schemas (e.g. JSON inspectors, user-defined entity components) support in-place renaming:

1. **Preconditions:** Node must have `allow_rename: true` and `read_only: false`.
2. **Trigger:** `F2` key pressed while row label cell is focused, or slow double-click on label text.
3. **Lifecycle:**
   - Label switches from static rendering to an inline `TextInput` control.
   - Committing via `Enter` or blur initiates label validation.
   - Validation checks: non-empty string, no illegal syntax characters, unique among siblings.
   - Emits `PropertyEvent::LabelChanged { id, old_label, new_label }`.
   - `Escape` cancels editing and restores `old_label`.

### 4.4 Sorting Modes

The PropertyGrid provides three distinct sorting projections:

```rust
/// Sorting mode applied to PropertyGrid row projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PropertySortMode {
    /// Categorized: Root categories maintain insertion order; child properties
    /// within categories maintain insertion order.
    CategorizedInsertion,
    /// Categorized Alphabetical: Root categories maintain insertion order;
    /// child properties within each category are sorted alphabetically A-Z by label.
    CategorizedAlphabetical,
    /// Flat Alphabetical: Category grouping rows are completely eliminated;
    /// all leaf properties across the entire model are sorted alphabetically A-Z.
    FlatAlphabetical,
}
```

- **Invariant:** Sorting alters only the visual projection index (`PropertyRow`); it never modifies underlying parent-child relationships, `PropertyId`s, or insertion arena order.

### 4.5 Dynamic Filtering & Ancestor Reveal

Filtering allows users to instantly search large property catalogs via case-insensitive text or regular expressions:

```rust
/// Filter specification for dynamic property visibility.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PropertyFilter {
    /// Substring match against property label or value string.
    Substring {
        query: String,
        case_sensitive: bool,
    },
    /// Regular expression match against property label.
    Regex(String),
}
```

#### The Ancestor Reveal Rule
If a leaf property node matches the active filter:
1. The leaf node itself is marked visible in the projection.
2. **All ancestor categories and parent properties are automatically revealed**, even if their own labels do not match the filter text.
3. Ancestor categories are forced into an expanded state in the projection so the matched leaf is immediately visible without user interaction.
4. If a category node itself directly matches the filter, all of its immediate children are retained in the projection.

---

## 5. P8: Batch Operations and Virtualization Foundation

```
+------------------------------------------------------------------------------------+
| Visible Viewport Window (Height: 600px, Row Height: 24px => 25 Visible Rows)       |
|                                                                                    |
| [Buffer Above: 5 rows] (Allocated, offscreen)                                      |
| ---------------------------------------------------------------------------------- |
| Row 410: Property_00410      | "Value A"                                          |
| Row 411: Property_00411      | 142.50                                             |
| Row 412: Property_00412      | [ Active Inline Editor ]                           |
| ...                          | ...                                                |
| Row 435: Property_00435      | true                                               |
| ---------------------------------------------------------------------------------- |
| [Buffer Below: 5 rows] (Allocated, offscreen)                                      |
|                                                                                    |
| Total Virtualized Rows: 10,000 | Total Virtual Scroll Extent: 240,000 px           |
+------------------------------------------------------------------------------------+
```

### 5.1 Batch Transaction Brackets: `freeze()` and `thaw()`

Bulk operations (loading a complex file, importing a scene, resetting 500 properties) must execute atomically without visual flicker, layout thrashing, or O(N) event spam:

```rust
impl PropertyModel {
    /// Increments freeze depth. While freeze depth > 0:
    /// - Native layout calculations and window redraws are completely suppressed.
    /// - Individual mutation events are collected into a pending batch queue.
    pub fn freeze(&mut self);

    /// Decrements freeze depth. When depth reaches 0:
    /// - Synthesizes pending changes into coalesced batch events.
    /// - Emits exactly one `PropertyEvent::BatchCompleted`.
    /// - Triggers a single native redraw and layout update.
    pub fn thaw(&mut self) -> PropertyResult<BatchSummary>;
}
```

#### RAII Batch Guard
To ensure safety across early returns and error conditions, the API provides an RAII transaction guard:

```rust
let mut guard = ui.property_grid_batch(grid_id)?;
for prop in bulk_properties {
    guard.set_value(prop.id, prop.new_value)?;
}
guard.commit()?; // Decrements freeze; drops cleanly if commit is omitted
```

### 5.2 Event Coalescing and Atomic Rollbacks

1. **Event Coalescing:** During a batch bracket:
   - Multiple `set_value` calls on the *same* property emit only one net `Changed` event reflecting the transition from initial value to final value. If a property is modified and then returned to its initial value, zero `Changed` events are emitted.
   - Structural updates (insertions, removals) are coalesced into a single `BatchCompleted { modified_count, structural_change: bool }`.
2. **Atomic Rollback:** If an error (e.g. invariant violation, deserialization failure, or user veto) occurs during a batch transaction:
   - `PropertyModel::rollback_batch()` restores the exact arena snapshot captured at the entry of the outermost `freeze()`.
   - All staged intermediate values are discarded.
   - No partial state is exposed to the application.

### 5.3 10,000-Property Virtualization Mechanics

Desktop tools frequently handle models with 10,000 to 50,000 properties (e.g., full engine component dumps or system registries). Rendering native controls for all 10,000 rows causes unacceptable allocation overhead and exhausts OS window handles.

1. **Viewport Windowing:**
   - The PropertyGrid measures visible client height $H_{client}$ and fixed row height $H_{row}$ (typically 24–28 px).
   - Number of visible rows: $N_{vis} = \lceil H_{client} / H_{row} \rceil + 1$.
   - Overscan buffer: $B = 5$ rows above and $B = 5$ rows below.
   - Total instantiated visual row cells = $N_{vis} + 2B \approx 35\text{ to }40$ rows maximum, regardless of whether the model has 100 or 50,000 rows.
2. **Scroll Offset & Hit-Testing:**
   - Total virtual height = $N_{total\_projected\_rows} \times H_{row}$.
   - Given scroll position $Y_{scroll}$, the first visible row index is computed in $O(1)$ time: $I_{first} = \lfloor Y_{scroll} / H_{row} \rfloor$.
3. **Flyweight Editor Integration:**
   - In accordance with PG-003, at most **one** native inline editor is active at any time.
   - The active editor is positioned dynamically over the visible cell corresponding to `focus_id`.
   - If the user scrolls the viewport such that `focus_id` exits the visible overscan buffer, the active editor is committed and deactivated to avoid floating detached native controls.
4. **Performance Targets:**
   - Ingestion / population of 10,000 simple properties: $\le 1,000\text{ ms}$.
   - Frame rendering / scroll dispatch: $\le 16.6\text{ ms}$ (60 fps locked).
   - Single visible row edit commit: p95 $\le 50\text{ ms}$.

---

## 6. Per-Backend Platform Mappings & Architecture

```
+------------------------------------------------------------------------------------+
|                                Backend Mappings                                    |
+------------------+------------------+-----------------------+----------------------+
| Feature / Layer  | Windows (Win32)  | Linux (GTK4)          | macOS (Cocoa)        |
+------------------+------------------+-----------------------+----------------------+
| Hosting Widget   | Custom Class     | GtkColumnView +       | NSOutlineView +      |
|                  | "NATIVE_GUI_PROPGRID"* | GtkTreeListModel      | NSTableColumn        |
+------------------+------------------+-----------------------+----------------------+
| Header/Splitters | SysHeader32      | GtkColumnViewColumn   | NSTableHeaderView    |
|                  | (HDS_DRAGDROP)   | resizable = TRUE      | UserResizingMask     |
+------------------+------------------+-----------------------+----------------------+
| Multi-Selection  | SetPropW Bitset  | GtkMultiSelection     | allowsMultiple       |
|                  | + Custom Draw    | model wrapper         | Selection = YES      |
+------------------+------------------+-----------------------+----------------------+
| Virtualization   | Viewport WM_PAINT| Native GTK4           | Native AppKit cell   |
|                  | + ScrollWindowEx | List item recycling   | reuse identifier     |
+------------------+------------------+-----------------------+----------------------+
```

\* Proposed class name: this PG-004 contract is not implemented yet, and the Win32 backend registers no PropertyGrid window class today (the custom classes registered today are `NativeGuiApp` and `NativeGuiDataGrid`).

### 6.1 Windows Win32 Architecture

1. **Window Hierarchy:**
   - Container window is to be registered as a custom window class `"NATIVE_GUI_PROPERTYGRID"` (proposed; not yet implemented).
   - Top-docked child header control: standard Win32 `SysHeader32` (`WS_CHILD | WS_VISIBLE | HDS_HORZ | HDS_BUTTONS`).
   - The grid client area is painted directly in response to `WM_PAINT` using double-buffered GDI / GDI+ or DirectWrite.
2. **Splitter Tracking:**
   - Header notifications `HDN_TRACKW`, `HDN_ITEMCHANGINGW`, and `HDN_ITEMCHANGEDW` intercept splitter adjustments and forward column width updates to the layout manager.
3. **Multi-Selection & Caret Focus:**
   - Handled directly in `window_proc` via `WM_LBUTTONDOWN`, `WM_KEYDOWN`, and `WM_MOUSEMOVE` with `GetKeyState(VK_CONTROL)` and `GetKeyState(VK_SHIFT)`.
   - Draws standard Windows focus rectangles (`DrawFocusRect`) and selection highlights (`COLOR_HIGHLIGHT`).
4. **Virtualization:**
   - Vertical scrolling managed via standard `SetScrollInfo` with `SIF_PAGE | SIF_RANGE | SIF_POS`.
   - In `WM_PAINT`, computes clipped row indices $I_{start}$ to $I_{end}$ using `PAINTSTRUCT.rcPaint` and draws only intersecting visible rows.

### 6.2 Linux GTK4 Architecture

1. **Widget Composition:**
   - Implemented using `GtkColumnView` wrapped in a `GtkScrolledWindow`.
   - Row hierarchy mapped via `GtkTreeListModel` wrapping the underlying `PropertyModel` projection.
2. **Multi-Selection:**
   - Uses `GtkMultiSelection` selection model wrapping the tree list model.
   - Built-in GTK4 selection signals (`selection-changed`) propagate changes directly to the `UiEvent::MultiSelectionChanged` pipeline.
3. **Columns & Splitters:**
   - Each column is represented by a `GtkColumnViewColumn` with `set_resizable(true)` and `set_expand(false)`.
   - Width changes are observed via `notify::width` signals on the column object.
4. **Virtualization:**
   - `GtkColumnView` provides native row recycling via `GtkSignalListItemFactory` (`setup`, `bind`, `unbind`, `teardown`).
   - Off-screen rows consume zero GTK widget handles.

### 6.3 macOS Cocoa Architecture

1. **View Composition:**
   - Backed by an `NSOutlineView` enclosed in an `NSScrollView`.
   - Columns are configured via `NSTableColumn`.
2. **Columns & Splitters:**
   - `NSTableColumn.resizingMask = NSTableColumnUserResizingMask`.
   - Column resize events caught via `NSOutlineViewColumnDidResizeNotification`.
3. **Multi-Selection:**
   - `[outlineView setAllowsMultipleSelection:YES]`.
   - Delegate methods `outlineView:selectionIndexesForProposedSelection:` intercept and validate range selection.
4. **Virtualization:**
   - AppKit's view-based table cell recycling (`makeViewWithIdentifier:owner:`) recycles `NSTableCellView` instances automatically as rows scroll into and out of the viewport.

### 6.4 Headless MockBackend (Deterministic CI Oracle)

- Runs completely headless in CI across all platforms without display servers or GPU drivers.
- Accurately tracks virtual viewport metrics:
  ```rust
  pub struct MockPropertyGridState {
      pub selection_mode: PropertySelectionMode,
      pub selected_ids: BTreeSet<PropertyId>,
      pub focus_id: Option<PropertyId>,
      pub anchor_id: Option<PropertyId>,
      pub columns: Vec<PropertyColumnSpec>,
      pub sort_mode: PropertySortMode,
      pub filter: Option<PropertyFilter>,
      pub freeze_depth: usize,
      pub viewport_height: u32,
      pub row_height: u32,
      pub scroll_pos: u32,
  }
  ```
- Exposes deterministic inspection methods for unit and integration testing:
  - `mock_select_range(from_id, to_id)`
  - `mock_apply_filter(query)`
  - `mock_set_splitter_width(col_id, width)`
  - `mock_get_visible_projected_rows() -> Vec<PropertyId>`

---

## 7. Accessibility (A11Y) & Keyboard Navigation Contract

The multi-column, multi-select PropertyGrid must fully satisfy platform assistive technology APIs:

1. **Role and State Mapping:**
   - **Win32 UI Automation (UIA):**
     - Container exposes `DataGridPattern` and `SelectionPattern` (`IsSelectionRequired = false`, `CanSelectMultiple = true`).
     - Rows expose `SelectionItemPattern` (`IsSelected = true/false`) and `TableItemPattern`.
   - **Linux AT-SPI2:**
     - Container exposes `ROLE_TREE_TABLE` with `STATE_MANAGE_DESCENDANT` and `STATE_MULTISELECTABLE`.
     - Rows expose `ROLE_TABLE_ROW` and `STATE_SELECTED`.
   - **macOS NSAccessibility:**
     - Exposed as `NSAccessibilityOutlineRole` with `NSAccessibilitySelectedRowsAttribute`.
2. **Accessible Selection Announcements:**
   - Selecting a single row announces: `"<Property Label>, <Property Value>, row X of Y, selected"`.
   - Multi-selecting via range announces count: `"<N> properties selected"`.
   - Toggling an item in disjoint selection announces: `"<Property Label>, added to selection, <N> total selected"`.
3. **Filter Announcements:**
   - When filter text is typed, an accessibility live region (`polite`) announces: `"Filter applied: <M> matching properties shown"`.
4. **Splitter Accessibility:**
   - Splitters are exposed as accessible separator / splitter elements (`ROLE_SPLITTER`).
   - Accessible keyboard control: with focus on column header, `Left` and `Right` arrow keys with `Ctrl` adjust column width in discrete 10 px increments.

---

## 8. Conformance Test Suite (PG-P6-001..PG-P8-017)

The implementation must pass the following 17 normative conformance tests:

### P6: Selection and Focus Scenarios

| Test ID | Name | Scenario & Verification Criteria |
|---|---|---|
| **PG-P6-001** | `test_single_selection_and_focus_traversal` | Set mode `Single`. Click Property A; verify `selected == {A}`, `focus == A`. Press Down Arrow; verify `selected == {B}`, `focus == B`. Emits `SelectionChanged`. |
| **PG-P6-002** | `test_contiguous_range_selection` | Set mode `Extended`. Click Property A (anchor). Hold Shift, click Property D (3 rows down). Verify `selected == {A, B, C, D}`, `anchor == A`, `focus == D`. |
| **PG-P6-003** | `test_disjoint_multi_selection` | Set mode `Extended`. Click Property A. Hold Ctrl, click Property C. Hold Ctrl, click Property E. Verify `selected == {A, C, E}`. Ctrl-click C again; verify `selected == {A, E}`. |
| **PG-P6-004** | `test_selection_preservation_across_filter` | Select Property A and Property B. Apply filter matching only B. Verify visible projection shows only B, but `selected_all()` retains `{A, B}`. Clear filter; both A and B reappear selected. |
| **PG-P6-005** | `test_selection_retention_on_collapse_and_removal` | Select Property X inside Category C. Collapse Category C; verify X remains in `selected`. Call `remove(C)`; verify C and X are deleted and pruned from `selected`. |

### P7: Columns, Splitters, Sort, and Filter Scenarios

| Test ID | Name | Scenario & Verification Criteria |
|---|---|---|
| **PG-P7-001** | `test_multi_column_initialization_and_metadata` | Initialize grid with 4 columns: Label, Value, Units, Status. Verify all 4 columns render with configured titles and widths. Verify `PropertyRow` exposes matching column slices. |
| **PG-P7-002** | `test_splitter_resize_and_persistence_roundtrip` | Drag splitter 0 from 200 px to 320 px. Verify live resize clamps to min width (40 px). Query `Ui::property_grid_get_column_layout`; serialize to JSON, deserialize, and restore. Verify widths match. |
| **PG-P7-003** | `test_inplace_label_renaming_and_validation` | Enable `allow_rename` on Property X. Trigger rename with F2. Enter `"NewName"`; commit. Verify `LabelChanged` event emitted and label updated. Enter duplicate sibling name; verify veto and focus retention. |
| **PG-P7-004** | `test_categorized_vs_flat_alphabetical_sorting` | Populate categories with unsorted properties. Project `CategorizedAlphabetical`; verify properties within each category are sorted A-Z. Switch to `FlatAlphabetical`; verify categories disappear and all items sort globally A-Z. IDs remain unchanged. |
| **PG-P7-005** | `test_dynamic_filter_with_ancestor_reveal` | Given deeply nested Category > SubGroup > Property "Target". Apply filter `"Target"`. Verify Category and SubGroup automatically expand and show in projection. Sibling non-matching properties are excluded. |

### P8: Batch Operations and Virtualization Scenarios

| Test ID | Name | Scenario & Verification Criteria |
|---|---|---|
| **PG-P8-001** | `test_batch_freeze_thaw_suppresses_redraws` | Enter `freeze()`. Mutate 100 properties via `set_value`. Verify 0 native draw calls and 0 intermediate events emitted during freeze. Call `thaw()`; verify exactly 1 redraw and 1 coalesced `BatchCompleted` event emitted. |
| **PG-P8-002** | `test_nested_batch_brackets` | Call `freeze()` (depth 1). Call inner `freeze()` (depth 2). Mutate property. Call inner `thaw()` (depth 1); verify redraw still suppressed. Call outer `thaw()` (depth 0); verify updates flushed. |
| **PG-P8-003** | `test_atomic_batch_rollback_on_failure` | Enter `freeze()`. Mutate 5 properties. Attempt invalid mutation (e.g. invalid enum index). Execute `rollback_batch()`. Verify all 5 properties revert to original values; event log reflects rollback. |
| **PG-P8-004** | `test_10k_virtualized_ingestion_budget` | Ingest 10,000 simple properties within a batch bracket. Measure wall-clock duration. Verify ingestion completes in $\le 1,000\text{ ms}$. Total instantiated native row controls $\le 50$. |
| **PG-P8-005** | `test_virtualized_scrolling_window_calculation` | Set viewport height 500 px, row height 25 px (20 visible rows). Scroll to 5,000 px (row 200). Verify calculated visible row range is $[195, 225]$ (including 5-row overscan buffers). |
| **PG-P8-006** | `test_flyweight_editor_in_virtualized_viewport` | Activate inline text editor on row 200. Scroll viewport so row 200 exits the overscan window. Verify active editor commits automatically and deallocates native control. |
| **PG-P8-007** | `test_performance_visible_edit_commit_budget` | In a 10,000-row virtualized grid, initiate and commit an inline edit on a visible row. Benchmark latency over 100 runs. Verify p95 commit time is $\le 50\text{ ms}$. |

---

## 9. Architectural Boundaries & Non-Goals

### In Scope for PG-004 (This Contract)
- Multi-selection semantics (`Single`, `Multiple`, `Extended`), focus/anchor decoupling, and projection survival rules.
- Multi-column data model (`PropertyColumnSpec`), resizable splitters, and persistent width serialization in `Ui`.
- In-place property label renaming with two-phase validation.
- Flat alphabetical versus categorized sorting projections.
- Substring and regex filtering with automated ancestor reveal.
- Batch mutation transaction brackets (`freeze()` / `thaw()`), event coalescing, and atomic rollback.
- 10,000-property virtualization foundation: viewport windowing, fixed-height scrolling math, flyweight editor deactivation on scroll out-of-bounds, and performance budgets.
- Headless MockBackend test oracle and conformance scenarios PG-P6-001..PG-P8-017.

### Out of Scope (Deferred to B-076 / PG-005)
- **Arbitrary Custom Value Codecs & Editors:** Plugin registration for user-defined third-party widget editors (`PropertyEditor::Custom(u32)`).
- **Theme Tokens & Visual Styling:** Custom color swatches, icon graphics, alternating row backgrounds, and custom theme tokens.
- **Full State Serialization to Disk:** Whole-grid JSON/binary state snapshots including expansion, selection, and scroll positions.
- **WYSIWYG Inspector Migration:** Replacing the hand-built inspector controls in `apps/native-gui-examples/examples/gui_wysiwyg_editor.rs` with the unified `PropertyGrid`.
