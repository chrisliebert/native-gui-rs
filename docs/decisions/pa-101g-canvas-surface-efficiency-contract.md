# PA-101g Contract: Canvas Surface Update Efficiency

See the canonical decision and measurement record:
- [`docs/decisions/pa-101g-canvas-coalescing.md`](./pa-101g-canvas-coalescing.md)

This contract defines:
1. The 12 MP document buffer copy cost analysis and memory bandwidth limits at 60 Hz to 1,000 Hz.
2. The event-loop tick coalescing policy (`CanvasDamageAccumulator`).
3. The blocking `ui.wait_event()` idle model vs paced animation loops.
4. The `CanvasDamage` partial invalidation model and B-127 dependency alignment.
