# ADR: WidgetSpec Typing — Flat Struct vs. Per-Kind Specs

- **Status:** Accepted — refactor deferred to the v2 breaking-change window; incremental hardening adopted now
- **Date:** 2026-09-14
- **Finding:** DEFENSE-006 (Type Systems & Architecture Reviewer Q1.3), backlog `B-331`
- **Deciders:** backlog-dev lane (autonomous), from the evidence below

## Context

The defense examination scored the shared widget model 3/5 and recorded the tension
directly:

> "Nothing in the type system prevents `set_range` on a `Label` — a per-kind typed
> spec would make this a compile-time error."
> — Type Systems & Architecture Reviewer defense examination (Q1.3)

Today `WidgetSpec` is a single flat struct shared by `Ui` and every backend. Invalid
per-kind property access is rejected at runtime: each `Ui::set_*` method looks up the
spec, checks the widget kind, and returns `GuiError::UnsupportedWidget` on a mismatch,
and each backend repeats the same guard when the call is forwarded. This ADR evaluates
whether to refactor the flat struct into a per-kind typed spec enum, and records the
decision.

## Evidence

### The type today

| Property | Value (measured 2026-09-14) |
|---|---|
| `WidgetSpec` public fields | **37** (the "40+" figure in the finding is an over-count; 56 was the count of *all* public fields in `crates/native-gui-core/src/widgets.rs`) |
| `WidgetKind` variants | **27** |
| Derives on `WidgetSpec` | `Debug, Clone, PartialEq` — **no serde** (only the small enums in `widgets.rs` derive `Serialize/Deserialize`; the WYSIWYG document model serializes separately) |
| Constructors/builders | `WidgetSpec::new` + **36** `with_*` builders |
| Runtime guard sites (`UnsupportedWidget`) | **177**: `ui.rs` 53, Cocoa 38, Win32 33, GTK 28, Mock 25 |
| Public accessor | `Ui::widget(id) -> Option<&WidgetSpec>` (read-only reference) |

### Migration surface

| Consumer | Direct `spec.` field accesses | Notes |
|---|---|---|
| `crates/native-gui-win32/src/lib.rs` | 167 | Win32 consumes every field it supports directly at create/update sites |
| `crates/native-gui-core/src/ui.rs` | 130 | setters validate and write fields before forwarding |
| `crates/native-gui-gtk/src/lib.rs` | 95 | same pattern |
| `crates/native-gui-cocoa/src/lib.rs` | 80 | same pattern |
| `crates/native-gui-mock/src/lib.rs` | 59 | recording mirrors the fields 1:1 for tests |
| `apps/native-gui-examples/examples/**` | 0 `WidgetSpec` mentions, **70** `.widget(...)` queries | apps read specs through the shared API, not by construction |
| `docs/**` | 74 `WidgetSpec` mentions | reference, roadmap, and audits document the flat shape |

### Field applicability is genuinely kind-specific

Field groups and the kinds that consume them (representative, from the in-code guards
and field docs):

| Group | Fields | Applicable kinds (representative) |
|---|---|---|
| Identity | `id`, `kind` | all |
| Display text | `text` | all text-bearing kinds |
| Hierarchy/layout | `parent`, `size`, `position` | all; `split_ratio` only `SplitPane` |
| Container | `container_direction`, `container_scroll_*` | `Container` |
| Collections | `data_list_items`, `data_grid_rows`, `tree_items`, `tab_items` | `DataList`, `DataGrid`, `TreeView`, `Tabs` |
| Selection/drag | `selected_index`, `selected_indices`, `row_drag_source`, `row_drop_target`, `file_drop_target` | list/tree/grid family |
| Numeric | `range`, `step`, `value` | `Slider`, `SpinBox`, `ProgressBar` |
| Toggle/group | `checked`, `group_name` | `Checkbox`, `RadioButton` |
| Appearance | `background_color` | most kinds (paint path differs per backend) |
| Media/meta widgets | `image_source`, `image_fit`, `date_value`, `link_url` | `Image`, `DatePicker`, `LinkLabel` |
| Dialogs | `alert_level`, `file_chooser_mode` | `AlertDialog`, `FileChooserDialog` |
| Accessibility/meta | `tooltip`, `accessibility`, `focusable`, `enabled` | all |
| Canvas | `canvas_scene`, `canvas_surface` | `Canvas` |

Roughly **40% of the fields are meaningful for one or two kinds only**, so the typed
enum would move a real class of mistakes from runtime to compile time.

### What a per-kind enum would and would not buy

**Would buy:** compile-time rejection of impossible property/kind combinations for Rust
callers constructing or mutating specs directly; a self-documenting model; fewer guard
sites.

**Would not buy:** (a) backend capability errors — GTK lacking a native control for a
valid kind still needs the typed-error path, which is the same machinery one layer
down; (b) cross-language/serde consumers care about the serialized *document* model,
which is separate; (c) any new capability.

### Cost

The refactor changes the crate's central public data type: **531 direct field accesses**
across five files, the public `Ui::widget` return type, 177 runtime guard sites, 36
builders, and 74 documentation references — all without a deprecation path because the
storage type is the transport type. It would land while five concurrent agent sessions
and three in-flight backend programs (Cocoa parity, drawing API, advanced controls) are
actively editing the same files, maximizing merge conflicts for developer-facing polish
rather than capability.

## Decision

**Defer the per-kind enum refactor to the v2 breaking-change window.** Adopt
incremental hardening now, in this priority order:

1. **Single applicability table as the guard source of truth** — one data table in
   `crates/native-gui-core/src/widgets.rs` mapping each kind to the fields/setters it accepts, with every
   `Ui::set_*` guard and backend guard derived from (or tested against) it, so the 177
   guard sites cannot drift apart. Filed as `B-380`.
2. **Guard-matrix test** — a table-driven test asserting every `Ui::set_*` setter
   rejects every kind outside its applicability row with the typed
   `UnsupportedWidget`, making the runtime contract exhaustive instead of sampled.
   Filed with the same row.

**Landed 2026-09-16 (B-380).** `WidgetProperty` (with `ALL_KINDS`) in `crates/native-gui-core/src/widgets.rs`
holds the rows; `Ui::require_property`, `WidgetSpec::ensure_property`, and a
`NativeWidget` helper derive the `Ui`, Mock, and Win32 guards from it (the drift the
survey found — Mock rejected `set_selected_index` on `ListView`, Win32 rejected row
drag on `DataGrid` — is fixed by construction). The table-driven
`functional_setter_guard_matrix_follows_applicability_table` test asserts the
exhaustive contract over every property × kind pair, and the existing all-kinds test
now walks the shared `ALL_KINDS` list. The lane migrations completed the same day:
GTK via `B-388` (the native-variant matches keep only the handle fetch, the kind
check comes from the table) and Cocoa via `B-387` (a local `ensure_property` helper
asks `WidgetProperty::supports`; the lane-scoped `is_control`/`theme_text_kind`
mapping predicates stay documented as capabilities, not model rows).
3. **Typed read views (non-breaking)** — optional per-kind views
   (`Ui::slider(id) -> GuiResult<SliderRef<'_>>`) can be added later without breaking
   `Ui::widget`; they give typed access where apps want it while the flat struct stays
   the storage layer. Filed as `B-381` for design evaluation inside the v2 window.

## Options considered

| Option | Compile-time safety | Migration cost | API breakage | Verdict |
|---|---|---|---|---|
| A. Status quo (flat struct + runtime guards) | none | none | none | Rejected as end-state: guard drift is real (five copies), but acceptable until B-380 lands a single table |
| B. Per-kind enum (`LabelSpec`, `SliderSpec`, shared `CommonSpec`) | full for direct construction | 531 accesses, 177 guards, public accessor rewrite | breaking for all spec readers | **Deferred to v2** — right direction, wrong window |
| C. Typestate builders (`WidgetSpec<Label>`) | full at construction, none after | largest (generic plumbing through `Ui`'s id-based storage) | breaks storage model | Rejected permanently — incompatible with the id-based runtime API and heterogeneous widget maps |
| D. Hybrid: flat storage + kind-checked typed views | boundary-level | small, additive | none | **Adopted incrementally** (B-381 evaluates the view surface) |

## Consequences

- Type Systems & Architecture Reviewer's finding is on record with a dated, evidence-backed decision
  instead of an unexamined score.
- The runtime guard contract becomes single-sourced and exhaustively tested (B-380),
  shrinking the practical distance between flat and typed while the enum waits.
- v2 inherits a concrete migration plan: introduce `CommonSpec` + per-kind payloads,
  migrate backends behind the guard table (which becomes the migration checklist),
  then flip `Ui::widget` to return typed views with a deprecation cycle.
- No user-visible API change today.

## Revisit triggers

- The v2 breaking-change window opens (post-Cocoa-parity, after the drawing and
  advanced-control APIs settle).
- Guard drift is caught by the matrix test, or a fifth backend multiplies the guard
  copies further.
- Adopter feedback requests typed spec access for direct construction.

## References

- Finding: `docs/defense/phd-defense-examination-2026-09-13.md` (Type Systems & Architecture Reviewer, Q1.3)
- Backlog: `docs/backlog.md` — `B-331` (this record), `B-380` (guard table + matrix
  test), `B-381` (typed view evaluation)
- Model: `crates/native-gui-core/src/widgets.rs` (`WidgetSpec`, `WidgetKind`), `crates/native-gui-core/src/ui.rs` (setter guards)
- Product scope: `docs/prds/prd-core.md` (v1.0 stability posture)
