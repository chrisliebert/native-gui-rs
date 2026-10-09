# Native GUI Independent Layout Geometry Corpus (B-1087 / B-1080)

This directory contains the frozen, independent geometry test corpus and oracle validation contract for the Native GUI original layout engine migration (Epic `B-1080`, Item `B-1087`).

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
- **Floating-point Oracle Tolerance**: **0.01 logical pixels**. Computed results must match expected hand-derived geometry and Taffy 0.14 oracle output within this threshold.
- **Physical Pixel Rasterization**: `(logical * scale).round() as i32`, with native boundary tolerance of **1 physical pixel**.
- **Numerical Invariants**:
  - Every computed layout dimension and coordinate must be finite (`f32::is_finite()`).
  - Dimensions must be non-negative (`width >= 0.0`, `height >= 0.0`).
  - Idempotency: repeated passes over an unchanged tree must produce identical results with zero additional measurements.

## Pinned Taffy Oracle Comparison

During the migration phases (B-1087 through B-1100), Taffy 0.14 serves as a temporary differential validation oracle.
Test execution compares owned solver layouts against Taffy 0.14 outputs. Where Taffy has documented upstream quirks (e.g. historical `seed_branch` forcing `Display::Flex` over `Display::Grid`), hand-derived independent expectations are authoritative.

## Baseline Benchmarks

Recorded same-host release-mode timings for Taffy 0.14 on 100, 1,000, and 10,000-node trees (5 warmups, 30 measured samples):
- **100 Nodes**: Cold `median = 0.99 ms` (`p95 = 1.08 ms`); Resize `median = 0.46 ms` (`p95 = 0.50 ms`); Leaf `median = 0.50 ms` (`p95 = 0.60 ms`).
- **1,000 Nodes**: Cold `median = 23.61 ms` (`p95 = 25.09 ms`); Resize `median = 10.77 ms` (`p95 = 11.72 ms`); Leaf `median = 12.47 ms` (`p95 = 13.31 ms`).
- **10,000 Nodes**: Cold `median = 584.84 ms` (`p95 = 613.72 ms`); Resize `median = 270.87 ms` (`p95 = 281.19 ms`); Leaf `median = 334.80 ms` (`p95 = 357.54 ms`).

Per Acceptance Criterion AC-7, the owned layout engine solver times and memory allocations must not exceed **1.20x** of these baseline numbers.
