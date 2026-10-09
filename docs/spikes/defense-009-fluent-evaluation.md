# DEFENSE-009 Phase 2: Fluent Catalog Evaluation

**Status:** keep the dependency-free Rust catalog for v1
**Date:** 2026-09-15
**Backlog:** B-398

## Decision

Do not add `fluent-rs` or `.ftl` loading to the v1 core. Keep `MessageCatalog` in
`crates/native-gui-core/src/i18n.rs` as the portable catalog API and treat external resource loading as a
future adapter. This preserves the current zero-dependency runtime, deterministic
Mock behavior, and the existing MSRV/build matrix.

This is a scope decision, not a claim that Fluent is inadequate. Fluent remains a
credible v2 resource format if adopters need translator-owned files, selectors,
term references, or richer gender/plural expressions.

## Comparison

| Concern | Current `MessageCatalog` | Fluent adapter |
|---|---|---|
| Resource loading | Rust code, no I/O or parser | `.ftl` parser, file/resource loader, parse diagnostics |
| Locale switching | `Localizer::set_locale` changes the active lookup locale | Adapter must reload or retain locale-specific bundles and preserve the same fallback contract |
| Plurals | Deterministic CLDR-lite categories selected by `plural_category` | Fluent selectors support richer expressions and provider-specific rules |
| Missing keys | Recorded by `Localizer`, then falls back to the key | Adapter must map missing messages and parse failures to the same observable policy |
| Dependencies | Standard library only | Additional parser/runtime dependency and transitive MSRV/SBOM review |
| Mock/CI | Fully deterministic in default-feature tests | Requires parser fixtures, malformed-resource tests, and a pinned dependency version |
| API stability | Existing `tr`/`trn` calls remain unchanged | A loader must be additive; no native backend should depend on Fluent types |

The important compatibility boundary is `Localizer`, not the file format. A future
adapter should compile `.ftl` resources into `MessageCatalog`-equivalent messages or
implement an internal provider behind the same lookup/fallback behavior. It must not
expose Fluent's AST or platform/resource handles through the shared UI API.

## Cost and MSRV gate

No dependency was added in this evaluation, so the current MSRV and default build
remain unchanged. Before adoption, a follow-up spike must pin a specific
`fluent-bundle`/parser release and record:

- minimum supported Rust version and supported target matrix;
- dependency tree, license/SBOM impact, and compile-time/binary-size delta;
- parser behavior for malformed UTF-8, duplicate messages, selectors, and terms;
- deterministic Mock fixtures for loading, locale switching, fallback, and missing keys;
- an explicit migration path from Rust-defined catalogs.

The repository cannot honestly claim those values without adding and building the
candidate dependency. This document therefore records the decision and the gate,
not invented benchmark numbers.

## Adoption trigger

Reopen the decision when an adopter requires translator-managed `.ftl` files,
Fluent selectors that the current plural model cannot represent, or a localization
workflow that cannot be served by generated Rust catalogs. The follow-up should
start with an optional adapter feature; the default crate must remain dependency-free
until the dependency and MSRV gates pass.

## Verification

The decision was checked against `crates/native-gui-core/src/i18n.rs`, `book/part-2-building-applications/ch-12-themes-styling-artprov.md`, and the B-398 backlog contract. No code or dependency changes are required for this phase.
