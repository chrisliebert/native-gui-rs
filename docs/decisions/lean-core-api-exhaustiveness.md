# Lean Core API Exhaustiveness Decision

**Status:** Accepted  
**Date:** 2026-10-07  
**Decision:** Keep `#[non_exhaustive]` on `UiEvent`, `WidgetKind`, and `GuiError`.

The Lean Integration Release Plan's D2 is resolved **Yes**, before the first
publish. These enums are public extension points; downstream exhaustive
matches would otherwise make additive events, widget kinds, and errors a
breaking change. The attributes are already present on all three types.

Downstream matches must include a wildcard arm. This intentional pre-publish
compatibility boundary is independent of the feature-slicing work: the
`full` default continues to expose the complete current API, while optional
module features only remove APIs when explicitly disabled.

See [Lean Integration Release Plan](../roadmaps/lean-integration-release-plan.md),
section 7, D2.
