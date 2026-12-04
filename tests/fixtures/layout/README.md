# Native GUI Independent Layout Geometry Corpus

This directory contains the frozen, independent geometry test corpus and oracle validation contract for the Native GUI original layout engine migration.

## Purpose

The layout corpus defines hand-derived, independent geometric ground truth across 54 fixture scenarios covering seven fundamental layout subsystems:
1. **Sizing (`FIX-SIZ-001` - `FIX-SIZ-009`)**: Fixed lengths, percentages, intrinsic text measurement, min/max clamping, min-greater-than-max conflict resolution, aspect ratios, indefinite percentages, and negative margins.
2. **Flexbox (`FIX-FLX-001` - `FIX-FLX-012`)**: Gaps, proportional flex grow and shrink, zero-shrink bounds, reverse flow (`RowReverse`, `ColumnReverse`), justification (`SpaceBetween`, `Center`), cross-axis alignment (`Center`, `align_self`), and asymmetric padding insets.
3. **Wrapping (`FIX-WRP-001` - `FIX-WRP-006`)**: Multi-line row and column wrapping, `WrapReverse`, `align_content` cross-axis distribution, fractional breakpoint boundary determinism, and nested independent reflow.
4. **Grid (`FIX-GRD-001` - `FIX-GRD-008`)**: Fixed and fractional (`fr`) tracks, `Auto` track content sizing, `MinMax` track bounds, multi-column spans, explicit cell placement, row/column gaps, and nested flex containers.
5. **Text / Intrinsic Measurement (`FIX-TXT-001` - `FIX-TXT-005`)**: Single-line unconstrained measurement, multi-line wrapping under width constraints, empty string collapse, row vs column parent sizing, and measurement cache invalidation.
6. **Lifecycle (`FIX-LFC-001` - `FIX-LFC-006`)**: `Display::None` collapsed geometry, dynamic show/hide reflow, child reparenting, subtree detaching, window resize root invalidation, and zero viewport `(0.0, 0.0)` tolerance.
7. **Errors & Refusals (`FIX-ERR-001` - `FIX-ERR-008`)**: NaN, Infinity, negative dimensions, cyclic parentage, rejected display modes (`Block`, dense grid, subgrid), and stale `WidgetId` lookups.

## Invariant Rules & Tolerances

- **Coordinate System**: Parent-local logical pixels using `f32`. Origin `(0.0, 0.0)` is the top-left corner of the parent content box.
- **Floating-point Oracle Tolerance**: **0.01 logical pixels**. Computed results must match expected hand-derived geometry within this threshold.
- **Physical Pixel Rasterization**: `(logical * scale).round() as i32`, with native boundary tolerance of **1 physical pixel**.
- **Numerical Invariants**:
  - Every computed layout dimension and coordinate must be finite (`f32::is_finite()`).
  - Dimensions must be non-negative (`width >= 0.0`, `height >= 0.0`).
  - Idempotency: repeated passes over an unchanged tree must produce identical results with zero additional measurements.

## Independent Oracle Ground Truth

During the migration phases, differential validation was performed against frozen oracle baseline outputs. Hand-derived independent expectations in `fixtures.json` remain authoritative for all solver assertions.

## Benchmarks

Before the cutover, same-host release-mode timings were taken for the external layout engine on 100, 1,000 and 10,000-node trees (cold solve, window resize and leaf style update). That raw data is not committed, so the numbers are not reproduced here. `crates/native-gui-core/tests/layout_robustness.rs` runs the same three operations on the owned engine at each size and checks that a clean incremental pass does no recalculation and is faster than a cold solve.
Per Acceptance Criterion AC-7, the owned layout engine solver times and memory allocations must not exceed **1.20x** of these baseline numbers.
