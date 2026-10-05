# The Backend Trait Seam (Updated 2026)

Architectural deep-dive into how `nrg-core` stays backend-agnostic while Win32, GTK, Cocoa, and Mock each implement the `Backend` trait.

This design enables the strong Mock testing story that is now prominently featured in the refreshed README, why-nrg.md, and marketing materials.

The project continues to prove that a shared model with native backends is both feasible and superior for Rust desktop work.
