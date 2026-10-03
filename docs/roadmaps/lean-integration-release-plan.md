# Lean Integration Release Plan

**Status:** Plan (2026-10-03). No code changes yet; tracked by the backlog rows listed in section 7.
**Goal:** An application that embeds nrg gets the widget library and one native backend, and nothing else. No tooling, apps, examples, test harnesses, or unused layout engines go into its binary, and the published crate download stays small.

## 1. What actually reaches an embedding app today

Measured on Linux on 2026-10-03 with a minimal consumer: one `Window`, a `Container`, a `Button`, `gtk-backend`, and a path dependency on nrg.

| Profile | Binary size |
|---|---|
| `release` + `strip = true` | **1.41 MB** |
| `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true` | **0.90 MB** |

GTK4 itself is dynamically linked and excluded from both numbers. These figures are the baseline that every later step is measured against.

Cargo never builds a dependency's `examples/`, `src/bin/`, `tests/`, `benches/`, or `[dev-dependencies]`. Workspace members are separate packages. So the following **already stay out of an embedding app's binary** and only cost download size, build time, or confusion:

| Item | Where | Effect on a consumer today |
|---|---|---|
| 135 examples + `examples/common/` apps (paint, MarkPad, CSV editor, download manager, …) | `examples/` | Shipped in the crate tarball (201 of 275 packaged files); never compiled |
| Example-only dependencies: `image`, `ureq`, `pulldown-cmark`, `trash`, `open`, `dirs`, `csv` | `[dev-dependencies]` | Never resolved for consumers |
| WYSIWYG builder | `src/bin/gui_builder_app.rs` | Shipped; built by `cargo install nrg` (the binary is not linked into apps) |
| MCP server, compatibility shims | `tools/mcp`, `crates/nrg_shim`, `crates/native-gui-rs` | Separate workspace packages; not part of the `nrg` crate |
| Criterion benches | `benches/`, `bench` feature | Opt-in only |
| E2E automation surface | `src/e2e.rs` | Already behind the opt-in `e2e` feature |
| Docs, book, screenshots | `docs/` (18 MB), `book/` (8.6 MB) | Excluded by `include`, except one file |

The **published crate** is about 7.2 MB across 275 files.

The following **does reach the binary**, and the rest of this plan targets it:

1. **Always-compiled library modules.** These include `i18n` (1.1k lines), `artprov` (1.5k), `async_ui`, `routes`, `bindings`, `declarative` (1.5k), `window_state`, `pickers`, `toolbar`, `advanced`, and the Mock backend (2.1k lines). Linker dead-code elimination removes some unused code, but trait-object vtables, `Ui` methods reached through generic dispatch, and serde derive impls tend to survive.
2. **Required dependencies.** `serde`, `serde_json`, and `taffy` with **all default features**: grid, block, float, calc, content_size, `detailed_layout_info`, and smallvec. nrg only uses `Display::Flex`.
3. **Orphan source.** [`src/theme_listener.rs`](../../src/theme_listener.rs) (1.7k lines) has no `mod` declaration, so it is never compiled. It still ships in the crate because of the `/src/**` include rule.

## 2. Targets for the release

| Metric | Baseline | Target |
|---|---|---|
| Hello-button app, `release` + strip | 1.41 MB | ≤ 1.0 MB with `default-features = false` |
| Hello-button app, size profile | 0.90 MB | ≤ 0.65 MB with `default-features = false` |
| Published `nrg` crate files | 275 | < 80, with no app examples |
| Dependencies a consumer must take besides the backend crate | serde, serde_json, taffy (full) | taffy (flexbox only); serde/serde_json opt-in |

These targets are estimates and must be re-baselined after step P2. The CI size lane (P5) enforces whatever numbers we commit to, not these guesses.

## 3. Phased plan

### P1 — Package hygiene: the crate holds only the library

- Narrow `include` to `/src/**`, `/build.rs`, `Cargo.toml`, `README.md`, `LICENSE*`, `CHANGELOG.md`, and **3–5 minimal examples**. Candidates are a hello window, a form, one declarative/`ui!` sample, and one Mock-backend test sample. Drop `tests/`, `benches/`, `examples/common/`, shaders, image assets, and `docs/design/wysiwyg-coverage.md`. That file is `include_str!`-ed only by `examples/common/wysiwyg_editor/coverage.rs`, so it leaves the crate together with the WYSIWYG example.
- Move `src/bin/gui_builder_app.rs` into its own workspace package, for example `apps/nrg-builder`, depending on `nrg` by path, and set `autobins = false` on the root. The builder then ships and versions independently and `cargo install nrg` installs nothing.
- Move app-scale examples (paint, MarkPad, CSV editor, download manager, photo gallery, todo board, …) and their dev-dependencies into an unpublished `apps/nrg-examples` package with `publish = false`. Keep `gui_widget_*` and `mock_widget_*` twins in the root `examples/` for the coverage checker, but leave them out of the published crate.
- Set `publish = false` on `tools/mcp` and on the shim crates, unless the shim is meant to be published as the rename bridge (decision D3).
- Delete or wire up `src/theme_listener.rs` (decision D4).
- Gate: `cargo package --list` matches an allowlist. `cargo publish --dry-run` builds the packaged crate.

### P2 — Trim required dependencies

- `taffy = { version = "0.14", default-features = false, features = ["std", "flexbox", "taffy_tree"] }`. Add `content_size` or `calc` only if the compiler or a layout test requires them. Run the layout invariant tests and `layout_computation` benches before and after.
- Make serde optional behind a `serde` feature (default on). Use `#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]` on `widgets.rs` types. `window_state` persistence and the JSON paths in `properties.rs` and `pickers.rs` move behind `serde`, or behind a `window-state` feature that implies `serde`.
- Gate: `cargo tree -e normal --no-default-features` lists only `taffy` for the Mock-only build. Each backend build adds only its platform crate.

### P3 — Feature-slice the library

Introduce a **`default`-on convenience set** so existing users and the default CI lanes see no change. `default-features = false` then gives the lean core.

```toml
[features]
default = ["serde", "window-state", "i18n", "async", "routes", "declarative", "art-provider", "mock"]
serde = ["dep:serde", "dep:serde_json"]
window-state = ["serde"]
i18n = []
async = []          # src/async_ui.rs
routes = []
declarative = []    # Node/ui!/Bindings
art-provider = []   # src/artprov.rs stock icons
mock = []           # MockBackend outside cfg(test)
# Existing, unchanged: gtk-backend, windows-backend, cocoa-backend, e2e, property-grid,
# styled-text, webview, advanced-controls, vulkan-demo, bench
```

Order the work by coupling, which was measured by grepping for inbound `crate::<module>` references:

| Ease | Modules | Notes |
|---|---|---|
| Free | `i18n`, `bindings`, `window_state` | No inbound references from core or backends |
| Small | `routes`, `async_ui`, `displays` | Referenced only from `ui.rs`/`events.rs`/`prelude.rs`; gate the referencing methods and `UiEvent` variants |
| Medium | `declarative` | `ui.rs` plus GTK/Win32 backends call into it |
| Hard, likely stay core | `artprov`, `toolbar`, `pickers`, `focus`, `access`, `properties`, `advanced` | Wired into `widgets.rs`, `ui.rs`, and every backend. `access`/`focus` are accessibility contracts and must **never** be optional |
| Special | `mock` | Every `#[cfg(test)]` module and doctest uses `MockBackend`. Gate as `#[cfg(any(test, feature = "mock"))]` and keep `mock` in `default`. Downstream crates that test on Mock enable it in `[dev-dependencies]` |

Rules:
- A feature may remove API but **must not change behavior** of what remains. Accessibility, focus, and the `Backend` contract are not gated.
- Gated `UiEvent` variants are a semver hazard. Prefer keeping the variant and gating only the producers, or mark `UiEvent` `#[non_exhaustive]` before 1.x tags the enum as stable (decision D2).
- Gate: `cargo hack check --each-feature --no-dev-deps` plus `--no-default-features --features <backend>` on each host lane.

### P4 — Downstream guidance

- New guide `docs/guides/embedding-nrg.md`, and a book section in the packaging/distribution chapter, covering:
  - The minimal `Cargo.toml` (`default-features = false, features = ["gtk-backend"]`, with `cfg`-targeted dependency tables per OS).
  - A recommended size profile (`opt-level = "z"`/`"s"`, `lto`, `codegen-units = 1`, `panic = "abort"`, `strip`).
  - How to test against Mock using `features = ["mock"]` in dev-dependencies.
  - The feature table and what each feature costs.
- Update `README.md` with a short "Lean embedding" note and the measured numbers. Add a ledger row in `docs/quality/claim-evidence-ledger.md` backed by the CI size lane, never by a hand-run number.

### P5 — Keep it small: CI guardrails

- **Size lane:** a `publish = false` workspace package (for example `tools/size-probe`) that builds the hello-button app under `--no-default-features --features <backend>` in the size profile on Linux and Windows. It also builds it on macOS when that lane is live. Fail if the size exceeds the committed budget by more than 5%. Record the numbers in `docs/benchmarks/`.
- **Package lane:** `cargo package --list` diffed against a checked-in allowlist, so a new example or asset cannot silently enter the published crate.
- **Dependency lane:** `cargo tree -e normal --no-default-features` snapshot. A new required dependency fails the lane until the snapshot is updated deliberately.
- **Feature lane:** `cargo hack --each-feature` (P3 gate).
- Optional: `cargo bloat --crates` output attached as a CI artifact for investigation (not a gate).

## 4. Release sequencing

| Step | Must land before | Breaking for users? |
|---|---|---|
| P1 package hygiene | first crates.io publish | No. It only affects what the tarball contains |
| P2 taffy trim | first publish | No, if layout tests stay green |
| P2 serde optional + P3 features with `default` = today's surface | first publish, ideally | No. `default` keeps the full API |
| P4 guide + README | same release as P3 | — |
| P5 CI lanes | same release; budgets committed from the P2/P3 re-baseline | — |
| Further slicing of "hard" modules | later minor releases, additive only | No, if done as default-on features |

Doing P1–P3 **before the first publish** matters. Once `default-features = false` users exist, moving any API into a new feature becomes a breaking change for them.

## 5. Open decisions

- **D1:** Should `default` be the full surface, which is compatible and friendly for first use, or the lean core, which is smaller for everyone but breaks existing examples and docs? *Recommendation: full surface; document `default-features = false` prominently.*
- **D2:** Mark `UiEvent`, `WidgetKind`, and `GuiError` `#[non_exhaustive]` before publish so features can add or remove variants safely?
- **D3:** Publish `native-gui-rs` as a compatibility shim crate, or `publish = false` everything under `crates/`?
- **D4:** `src/theme_listener.rs`: wire it in behind a `theme-listener` feature or delete it.
- **D5:** Should the WYSIWYG builder publish as a separate `nrg-builder` crate or binary, or ship only from the repository?

## 6. Non-goals

- `no_std` support. nrg needs `std` and the native toolkits.
- Statically linking or shrinking GTK4, user32/comctl32, or AppKit. They are system or dynamic libraries.
- Removing accessibility, focus, or keyboard-navigation support to save bytes.

## 7. Backlog rows

Filed in [`docs/backlog.md`](../backlog.md) under the source tag `LEAN-REL`:

- **B-824 (P1):** crate packaging allowlist, builder and apps moved to workspace packages, orphan cleanup
- **B-825 (P1):** taffy feature trim and optional serde
- **B-823 (P2):** default-on feature slicing of the core modules
- **B-827 (P2):** embedding guide, README note, and book update
- **B-826 (P2):** CI size, package, dependency, and feature-matrix lanes
