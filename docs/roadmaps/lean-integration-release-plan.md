# Lean Integration Release Plan

**Status:** Plan, revised 2026-10-03 with maintainer decisions. No code changes yet. The work is tracked as backlog rows B-823 to B-827 and B-829 to B-831 (section 9).

**Goal:** An application that embeds nrg gets the widget library and one native backend, and nothing else. No tooling, apps, examples, or test harnesses go into its binary or its download. Contributors who want everything get it with a single `git clone --recursive`.

## 1. Two feature sets

| | **Minimal set** | **Developer set** |
|---|---|---|
| Who | Apps embedding nrg | nrg contributors, people learning from examples, tool and builder users |
| Cargo | `nrg = { version = "1", default-features = false, features = ["gtk-backend"] }` | `nrg = { version = "1", features = ["developer", "gtk-backend"] }` |
| Git | `git clone https://github.com/chrisliebert/nrg` | `git clone --recursive https://github.com/chrisliebert/nrg` |
| Gets | Core widget API, layout, accessibility/focus, the chosen backend | Everything: full library, Mock, E2E automation, advanced controls, visual builder, app examples, MCP tooling, book, screenshots |

Cargo features can only add things, never take them away. So the three layers stack like this:

```toml
[features]
# Plain `nrg = "1"`: the full library API (decision D1).
default = ["full"]
# Full library surface; minimal users can re-enable pieces individually.
full = ["serde", "window-state", "i18n", "async", "routes", "declarative", "art-provider", "mock"]
# Everything a contributor or test author wants, in one switch.
developer = ["full", "e2e", "advanced-controls"]
# Minimal = default-features = false + one backend feature. No `minimal` feature exists,
# because a feature that removes code is not expressible in Cargo.
```

The two sets are mirrored at the repository level. A plain clone is the minimal set: the core crate builds, tests, and runs its widget examples. `--recursive` adds the developer set (section 3).

## 2. What reaches an embedding app today

Baseline measured on Linux on 2026-10-03. The test app is one `Window` holding a `Container` with one `Button`, built with `gtk-backend` against a path dependency on nrg. GTK4 is dynamically linked and is not counted.

| Profile | Binary size |
|---|---|
| `release` + `strip = true` | **1.41 MB** |
| `opt-level = "z"`, `lto`, `codegen-units = 1`, `panic = "abort"`, `strip` | **0.90 MB** |

Cargo already keeps a dependency's `examples/`, `src/bin/`, `tests/`, `benches/`, and `[dev-dependencies]` out of consumer builds. These items only cost download size and build time today:

- The published crate is about **7.2 MB across 275 files**, and 201 of those files are examples.
- `src/bin/gui_builder_app.rs` is installed by `cargo install nrg`.

What does reach the binary:

- **Library modules that are always compiled:** `i18n`, `artprov`, `async_ui`, `routes`, `bindings`, `declarative`, `window_state`, and the Mock backend.
- **`serde` and `serde_json`**, which are required today.
- **`taffy` with all of its default features.** nrg only uses `Display::Flex`, yet taffy's grid, block, float, and calc layouts and smallvec are all compiled in.

## 3. Repository layout with git submodules

The folder layout stays exactly as contributors know it. A few directories become submodules, each backed by its own repository.

```
nrg/                              core repo (chrisliebert/nrg) - always present
├── src/  tests/  benches/        core crate and Mock-backend tests
├── examples/                     gui_widget_* / mock_widget_* twins + common/platform_backend.rs
├── docs/                         core docs, backlog, decisions, quality
├── scripts/  .github/            core checks, CI, skills
├── apps/
│   ├── builder/        ⇢ submodule chrisliebert/nrg-builder    (published crate `nrg-builder`)
│   └── examples/       ⇢ submodule chrisliebert/nrg-examples   (publish = false; app-scale gui_/mock_ pairs + their common/ cores)
├── tools/
│   └── mcp/            ⇢ submodule chrisliebert/nrg-mcp        (publish = false)
├── book/               ⇢ submodule chrisliebert/nrg-book       (The Native Contract, 8.6 MB)
└── docs/screenshots/   ⇢ submodule chrisliebert/nrg-screenshots (binary capture assets)
```

What moves out of the core repository:

| Submodule | Contents today | Why |
|---|---|---|
| `apps/builder` | `src/bin/gui_builder_app.rs`, `examples/common/wysiwyg_editor/`, `examples/common/design_export/`, `docs/design/wysiwyg-coverage.md` | Becomes its own crate (decision D5) |
| `apps/examples` | App-scale examples (paint, MarkPad, CSV editor, spreadsheet, download manager, photo gallery, file manager, todo board, socket chat, …) with their `examples/common/*` cores. Also the `image`, `ureq`, `pulldown-cmark`, `trash`, `open`, `dirs`, and `csv` dev-dependencies | Removes most of the example tree and every heavy dev-dependency from the core |
| `tools/mcp` | `ngrs-mcp` server | Development tooling only |
| `book/` | The book | Large; prose cadence differs from code |
| `docs/screenshots/` | Captured PNGs and per-platform manifests | Binary weight; recaptures churn history |

What stays in the core repository: per-widget `gui_widget_*` and `mock_widget_*` twins, `common/platform_backend.rs`, and Mock tests. Together these are the per-capability contract that the widget-coverage checker and CI enforce.

### 3.1 Rules that keep a plain clone working

1. **No submodule path in the root `[workspace] members`.** A submodule that has not been initialized is an empty directory, and Cargo fails on any workspace member without a `Cargo.toml`. Each submodule is therefore its own workspace root (an empty `[workspace]` table in its `Cargo.toml`). The root adds `exclude = ["apps", "tools", "book"]`.
2. **Submodules depend on the core by path plus version:** `nrg = { path = "../..", version = "1", features = [...] }`. Inside the superproject the path wins. When `nrg-builder` is published, the version requirement is used. Submodules are developed inside the superproject; a standalone clone of a submodule repository is not a supported setup.
3. **One shared build cache.** A root `.cargo/config.toml` with `[build] target-dir = "target"` applies to every nested workspace, so GTK4/windows-rs compile once instead of once per submodule.
4. **Every script, skill, and editor config degrades gracefully when a submodule is absent.** They print `skipped: <path> not checked out (git submodule update --init <path>)` and exit 0; they never fail the run. This covers:
   - `check_example_coverage.py`, `check_book.py`, `generate_audiobook.py`, `update_screenshot_gallery.py`, and the capture and verify scripts;
   - the `gallery-review`, `book-update`, and `dispatch-wave` skills;
   - `.vscode/mcp.json`, which switches to `--manifest-path tools/mcp/Cargo.toml` instead of `-p ngrs-mcp`.
5. **Relative links from core docs into submodules are allowed** but are checked only when the target is present. Links from the book back into `src/` keep working because the folder layout is unchanged.

### 3.2 Change flow across repositories

- The superproject pins an exact commit of each submodule. Pointer bumps are ordinary commits in the core repository (`git submodule update --remote apps/examples && git commit`). Dependabot's `gitsubmodule` ecosystem can propose them on a schedule.
- **Additive API change:** land it in core first, then the submodule commit that uses it, then the pointer bump.
- **Breaking API change:** use a paired pull request. The core PR carries the pointer bump to the submodule PR's head, and both merge together.
- **Backlog and claiming stay in core** (`docs/backlog.md`, `ngrs-mcp`). Dispatch lane briefs gain a scope line naming the submodule. Lanes still never commit; the coordinator commits inside the submodule first, then bumps the pointer in core. The lane-brief template must state this.

### 3.3 Continuous integration

| Lane | Checkout | Proves |
|---|---|---|
| **core** (new) | `submodules: false` | A plain clone builds, tests, runs `cargo check --examples`, and passes every script in skip mode. This is the guarantee that `--recursive` is optional |
| **developer** | `submodules: recursive` | Today's full matrix: app examples, builder, MCP, book, gallery |
| **submodule CI** (in each submodule repo) | Superproject `main` plus the submodule's own PR head | A submodule change works against current core before its pointer is bumped |
| **pointer gate** | `recursive` | Every pinned submodule commit exists on that submodule's default branch |

### 3.4 Migration (one serialized change, preserving history)

1. Create the five repositories. **This step needs the maintainer.**
2. For each path, split out its history: `git filter-repo --path <paths…>` into the new repository, or `git subtree split --prefix` when there is a single prefix. Scattered sources (builder, app examples) are first moved into `apps/builder/` and `apps/examples/` in the core repository, so the split is clean.
3. In core: `git rm -r <path>`, then `git submodule add <url> <path>` at the **same path**, then update `.gitmodules`, the root `exclude`, and `.cargo/config.toml`.
4. Fix the scripts, skills, CI, `AGENTS.md`, and `CONTRIBUTING.md` for rules 4 and 5. Add the core CI lane.
5. Verify both clone modes from scratch in a temporary directory (`git clone` and `git clone --recursive`) before announcing the change.

## 4. Package hygiene (crates.io)

- Narrow `include` to `/src/**`, `/build.rs`, `Cargo.toml`, `README.md`, `LICENSE*`, `CHANGELOG.md`, and 3–5 minimal examples: a hello window, a form, a `ui!` sample, and a Mock test sample. With the builder moved out, set `autobins = false`.
- **Delete the shim crates** (`crates/nrg_shim`, `crates/native-gui-rs`) and their workspace member entry (decision D3). Before deleting:
  - migrate `tests/csv_interaction.rs` and the in-flight B-705 CSV editor off the `native_gui_rs` alias;
  - remove `tests/compatibility_shim.rs` and the `native_gui_rs` mention in `src/backend/linux_gtk.rs`;
  - point the migration note in `README.md` and `CHANGELOG.md` at "rename your dependency to `nrg`".
- Gate: `cargo package --list` matches a checked-in allowlist (target: fewer than 80 files), and `cargo publish --dry-run` passes.

## 5. Dependency trim

- `taffy = { version = "0.14", default-features = false, features = ["std", "taffy_tree", "flexbox"] }`. Add `content_size` or `calc` only if compilation or a layout test requires them. Gate on the layout invariant tests and an unchanged `layout_computation` bench.
- Make `serde` and `serde_json` optional behind the `serde` feature, which `full` enables. Change the derives to `#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]`. The JSON paths in `window_state`, `properties.rs`, and `pickers.rs` move behind `serde` or `window-state`.
- Gate: `cargo tree -e normal --no-default-features` lists only `taffy`.

## 6. Feature slicing and `#[non_exhaustive]`

**Prerequisite (decision D2):** mark `UiEvent`, `WidgetKind`, and `GuiError` `#[non_exhaustive]` before the first publish. This means:

- Downstream `match` statements need a `_` arm, so in-repo examples and tests gain wildcard arms.
- Gated variants become safe to add or remove behind features without a semver break.
- `tests/functional_flow.rs::functional_all_widget_kinds_create_attach_show` must keep enumerating every variant explicitly, because it lives inside the crate.

Slicing order, by measured coupling (count of inbound `crate::<module>` references):

| Ease | Modules | Notes |
|---|---|---|
| Free | `i18n`, `bindings`, `window_state` | No inbound references from core or backends |
| Small | `routes`, `async_ui`, `displays` | Gate the referencing `Ui` methods and event producers |
| Medium | `declarative` | `ui.rs` and the GTK/Win32 backends call into it |
| Stay core | `artprov`, `toolbar`, `pickers`, `focus`, `access`, `properties`, `advanced` | Wired into `widgets.rs`, `ui.rs`, and every backend. `access`/`focus` are never optional |
| Special | `mock` | Gated as `#[cfg(any(test, feature = "mock"))]`. Downstream crates testing on Mock add `features = ["mock"]` in `[dev-dependencies]` |

**Rule:** a feature may remove API but must not change the behavior of what remains. Gate: `cargo hack check --each-feature --no-dev-deps`, plus `--no-default-features --features <backend>` on each host lane.

## 7. Guidance and guardrails

- `docs/guides/embedding-nrg.md` should cover:
  - the minimal `Cargo.toml` with per-OS `[target.'cfg(...)'.dependencies]`;
  - the recommended size profile;
  - Mock in dev-dependencies;
  - a feature cost table;
  - the two clone modes.

  Also add a README section "Minimal vs developer", a book update in the packaging chapter, and a claim-ledger row backed by the CI size lane.
- CI size lane: `tools/size-probe` builds the hello-button app with `--no-default-features --features <backend>` in the size profile on Linux and Windows, and on macOS once that lane is live. It fails if the size is more than 5% over the committed budget.
- The size-probe crate stays in **core** (not a submodule) so the core lane can enforce the budget.
- Package-list allowlist diff, and a normal-dependency snapshot from `cargo tree`.
- Targets, to be re-baselined after section 5:

  | Measure | Today | Target |
  |---|---|---|
  | Release + strip | 1.41 MB | ≤ 1.0 MB |
  | Size profile | 0.90 MB | ≤ 0.65 MB |

## 8. Decisions

| # | Question | Decision (2026-10-03) |
|---|---|---|
| D1 | `default` = full library or lean core? | **Full library** (`default = ["full"]`). Minimal = `default-features = false` |
| D2 | `#[non_exhaustive]` on `UiEvent`, `WidgetKind`, `GuiError`? | **Yes**, before first publish |
| D3 | Publish the `native-gui-rs` shim? | **No.** Delete both shim crates; the project is `nrg` |
| D4 | `src/theme_listener.rs`: wire in or delete? | **Recommended: delete, then salvage the presets into the shipped theme contract** (section 8.1). Awaiting maintainer confirmation |
| D5 | Builder as its own crate? | **Yes**, `nrg-builder`, in the `apps/builder` submodule |
| D6 | How to separate developer material? | **Git submodules at the existing paths**; `--recursive` is optional (section 3) |

### 8.1 Background on `src/theme_listener.rs` (D4)

**What it is.** A 1.7k-line module written on 2026-10-01 for B-609 and B-621. It contains:

- `SystemTheme` (Light/Dark/HighContrast) and `HighContrastMode`;
- four high-contrast palette presets (BlackOnWhite, WhiteOnBlack, Desert, NightSky) with WCAG AAA 7:1 checks;
- a `ThemeHookRegistry`;
- a `ThemeListener` trait with a `MockThemeListener`.

**Why it is a problem as it stands.**

- **It has never been compiled.** No `mod theme_listener;` exists, so Cargo never builds it and CI has never run its 19 tests. The "tests passing" in the B-609/B-621 closure notes came from standalone runs. Those `done` rows overstate what ships.
- **It duplicates shipped types.** It defines its own `ThemeMode` and `Color`, which collide with [`theme::ThemeMode`](../../src/theme.rs) and `widgets::Color`.
- **It duplicates a shipped contract.** System theme observation already ships under CAP-004c:
  - `Backend::system_theme_mode` and `Ui::system_theme_mode`;
  - `ThemeCapabilities`;
  - `UiEvent::ThemeChanged`.

  Wiring the module in would give apps two parallel ways to observe theme changes, plus a hook registry that bypasses the `UiEvent` loop.
- **No backend implements it.** It is Mock-only, which violates "Mock first, then parity".
- **Its contrast math already exists.** `FocusRingMetrics::relative_luminance` and `contrast_ratio` live in [`focus.rs`](../../src/focus.rs).

**What is worth keeping.** High-contrast support is a real accessibility gap. The OS signals exist on every platform: Windows `SPI_GETHIGHCONTRAST`, the GTK high-contrast setting, and macOS `accessibilityDisplayShouldIncreaseContrast`. The four palette presets are useful theme data.

**Recommendation.**

- Delete the file.
- Move the presets into `theme.rs` as `Theme::high_contrast(preset)` constructors, reusing the `focus.rs` contrast math.
- Extend the existing contract additively:
  - `ThemeCapabilities::high_contrast_detection`;
  - a `high_contrast: bool` on `ThemeChanged`, which is safe once D2 lands;
  - `Ui::system_high_contrast()`.
- Ship this with Mock + GTK + Win32 parity.
- Annotate B-609/B-621 so the record matches reality.

## 9. Backlog rows (`LEAN-REL`)

| Row | Pri | Scope |
|---|---|---|
| B-824 | P1 | Crate packaging allowlist, `autobins = false`, delete shim crates (D3) |
| B-825 | P1 | Trim taffy features; make serde optional |
| B-831 | P1 | `#[non_exhaustive]` on `UiEvent`/`WidgetKind`/`GuiError` (D2), the prerequisite for B-823 |
| B-830 | P1 | Submodule migration (section 3): create five repos, split history, re-add at the same paths, graceful-skip scripts and skills, core and developer CI lanes |
| B-823 | P2 | `full`/`developer` feature sets and module slicing |
| B-827 | P2 | Embedding guide, README "Minimal vs developer", book, claim-ledger row |
| B-826 | P2 | CI size, package, dependency, and feature-matrix lanes |
| B-829 | P2 | `theme_listener.rs` removal and salvage of high-contrast presets and detection into the CAP-004c contract (D4, pending confirmation) |

**Release order:**

1. Before the first crates.io publish: B-831, B-824, B-825, B-823, and the core CI lane.
2. Then B-830: the submodule move is one serialized change while no dispatch wave is running.
3. Then B-826 and B-827, with budgets committed from the post-B-825 re-baseline.
4. B-829 is independent and can land at any time.
