# DX-007 decision: no `native-gui-macros` crate for v1

**Status:** decided 2026-09-25 — **not pursuing** the optional proc-macro
crate. The declarative authoring stack (`ui!`, `Node`, `Bindings`, `Routes`,
`app::run`) stays the only authoring surface; the DX-007 budget moves to
DX-009 (design: B-263; implementation: B-396).

**Row:** B-261 (DX-007 typed-handle and proc-macro decision RFC), from
`docs/spikes/app-authoring-dx-research.md` section 7. **Kill criterion
applied:** "if `view!` cannot beat `ui!` on the migrated apps, close as
not-pursuing and invest in DX-009."

**Evidence base:** a disconfirmation prototype (a scratch, uncommitted
workspace under `target/dx-007-prototype/`) implementing a `view!` proc macro
with compile-time attribute checking, plus three side-by-side ports of the
shipped `starter-template/` counter (imperative baseline, declarative
typed-handle pattern, `view!`). All commands and outputs below were captured
on 2026-09-25 on the Windows development host.

## 1. The question

Should the project add an optional `native-gui-macros` crate (a
`native-gui-macros` proc-macro companion shipping a `view!` macro with
typed `WidgetId` handles and compile-time attribute checking), accepting the
workspace, dependency, MSRV, and CI cost — or keep authoring declarative?

The gate for this decision was DX-002 through DX-006 landing (done: B-256,
B-257, B-258, B-259, B-260), because `view!` would have to beat the surfaces
those items shipped.

## 2. What already ships (the baseline `view!` must beat)

| Surface | Backlog | What it gives an app author |
| --- | --- | --- |
| `app::run` + `App` trait | B-256 (DX-002) | One `main`, no `#[cfg]`; the root window + event loop are owned by the runtime |
| `Ui::run_until_closed_with` | B-257 (DX-003) | Handlers receive `&mut Ui` with documented reentrancy rules |
| `Routes<M>` | B-258 (DX-004) | Typed message routing instead of event matching |
| `Bindings` | B-259 (DX-005) | Change-only text/checked/value/enabled/rows writers |
| `ui!` + `menu!` | B-260 (DX-006) | Static trees with a parenthesized attribute group (`size`, `tooltip`, `enabled`, `checked`, `value`, `direction`, `gap`, `padding`, `bg`) that becomes ordinary `WidgetId` bindings |
| `Node` + `DeclarativeUi::render` | earlier DXF work | Dynamic trees with taffy flexbox style |
| `prelude`, tutorial, starter template, cookbook | B-262 (DX-008) | The documented entry story, measured by `scripts/check_dx_metrics.py` |
| `ui_snippet` (MCP tool) | B-284 (MCP-004) | Generates `ui!`/`Node`/`Bindings` code and **validates attributes against the `WidgetProperty` table before you paste** |

The last row matters for this decision: the MCP server already closes most of
the "wrong attribute" gap with zero compiler cost, because it refuses to
generate `checked` on a `Label` at all.

## 3. The prototype

Location (never committed; rebuildable):

```text
target/dx-007-prototype/
  Cargo.toml            standalone workspace (not a member of the repository)
  macros/               341 lines: view! proc macro
  app/src/lib.rs        96 lines: three ports of starter-template's counter
  app/examples/         error-quality probes (wrong attribute, unknown
                        attribute, handle mix-up)
```

`view!` grammar (deliberately a near-superset of `ui!`):

```rust
dx007_macros::view! {
    window root: "Counter" => {
        button go: "+1",
        label counter_label (tooltip: "Current count"): "Count: 0",
    }
}
```

Expansion: a `pub struct ViewIds { pub root: WidgetId, pub button: WidgetId, ...
}` plus `pub fn build_view<B: Backend>(ui: &mut Ui<B>) -> GuiResult<ViewIds>`
that creates, attaches, and applies attributes in declaration order.

Two design points made the prototype genuinely comparable to a shippable
crate:

1. **Compile-time attribute checking can reuse the library's own metadata.**
   The macro crate depends on `native-gui` for the host build and calls
   `WidgetProperty::supports(kind)` while expanding, so the check can never
   drift from the runtime guards.
2. **The generated handles are real id values**, so the three ports drive the
   same `Ui` API and the same `MockBackend` assertions.

Reproduce:

```console
cd target/dx-007-prototype
cargo run -p dx007-app                                  # three ports build and run
cargo run -p dx007-app --example ui_wrong_attr          # ui!: runtime panic
cargo build -p dx007-app --example view_wrong_attr      # view!: compile error
cargo build -p dx007-app --example view_unknown_attr    # view!: spanned compile error
cargo run -p dx007-app --example handle_mixup           # typed-handle disconfirmation
```

## 4. Evidence

### 4.1 Functional result (positive)

```text
dx007 prototype: three ports built (3, 3, 3 widgets)
```

The `view!` port of the starter-template counter compiles and runs against
`MockBackend` with the same widget graph as the imperative and declarative
ports (asserted in `dx007-app`'s test). The macro itself is implementable:
341 lines including the custom grammar parser and validation.

### 4.2 Error quality (the crate's strongest case)

`ui!` with `checked` on a `Label` — **compiles**; the rejection is a build-time
panic:

```text
thread 'main' panicked at app\examples\ui_wrong_attr.rs:6:5:
ui!: checked: UnsupportedWidget("set_checked")
```

`view!` with the same input — **compile error**, spanned on the offending
attribute:

```text
error: `checked` is not supported by Label (supported: Checkbox, RadioButton)
 --> app\examples\view_wrong_attr.rs:6:24
  |
6 |         label caption (checked: true): "not checkable",
  |                        ^^^^^^^
```

`view!` with an unknown attribute:

```text
error: unknown attribute `wobble` (known: checked, value, direction, gap,
padding, tooltip, size, enabled, bg)
 --> app\examples\view_unknown_attr.rs:6:24
```

So the compile-time-checking claim is **confirmed**: the error is earlier and
better-spanned than `ui!`'s panic. Two mitigations shrink its value:

- `ui!`'s panic happens on the first build of the tree, i.e. in the first
  test or run — the DX-006 design records this explicitly ("a wrong attribute
  is a programming error, not a runtime condition"), and every example test
  executes the tree.
- `ui_snippet` (B-284) validates the same attribute/kind pairs through the
  same `WidgetProperty` table *before* generating code, so the wrong attribute
  is normally never written in the first place.

### 4.3 "Typed handles" does not survive prototype contact (decisive)

The row's headline benefit is typed `WidgetId` handles. With the shipped
library, `WidgetId` is not generic — every handle has the same type — so a
generated `ViewIds` struct can only give *named fields*, not *distinct types*.
Demonstrated by `app/examples/handle_mixup.rs` (intentionally passes the
button handle where the label was meant):

```text
handle mix-up compiled and ran: typed handles are named, not distinct types
```

The misuse compiles and only the assertion in the probe notices. Named fields
do catch a *misspelled* handle (`ids.lable`), but the imperative and `ui!`
forms already catch that through ordinary name resolution — the error is
slightly worse-spanned, not absent.

Making handles genuinely typed is a **library-level** change (`WidgetId<Kind>`
threaded through `Ui`, `Backend`, events, and every backend), not a macro
crate: it would be a large breaking redesign of the public API for v1, and a
proc macro cannot supply it from outside. That is the decisive disconfirmation
of the row's central premise.

### 4.4 Cost (measured)

| Cost item | Measured / required |
| --- | --- |
| New workspace member(s) | 1 proc-macro crate (341 prototype lines) + a version-sync policy with `native-gui` |
| New dependencies in an adopter's graph | `proc-macro2` 1.0.107, `quote` 1.0.47, `syn` 2.0.119 — and note the graph already contains `syn` 3.0.6 via `serde_derive`, so the macro crate adds a **second syn major** unless it moves to syn 3 |
| Host-side build of the library | `native-gui-macros` must depend on `native-gui` at host build time to read `WidgetProperty`; with host == target cargo shares artifacts, but cross-compilation (the Cocoa lane) pays a second host-side build |
| Cold build (scratch workspace) | macros crate 11 s; app crate 8.1 s; warm rebuilds < 0.2 s |
| MSRV | repository MSRV is 1.88 (`Cargo.toml`); syn 2 needs 1.61+, so MSRV is *not* a blocker today (unlike the `rmcp` case in MCP-001) |
| CI | new member needs fmt/clippy/test on the 3-OS matrix plus the MSRV job; the existing `cargo test` lanes do not cover members automatically |
| Docs and book | DX chapters, tutorial, starter template, book ch-07/ch-08 all describe `ui!`; a second authoring style multiplies every future DX edit |
| Churn | the attribute vocabulary grew in B-260 (attrs) and B-389 (`gap`/`padding`); a proc macro duplicates that grammar and must be updated in lockstep |

### 4.5 Side-by-side ports

| Port | Authoring lines for the counter | Attribute mistakes caught at compile time | Typed cross-widget misuse caught |
| --- | --- | --- | --- |
| Imperative baseline (starter template shape) | ~9 | no | no |
| `ui!` + declarative `view_ids!` pattern | ~12 | no | no |
| `view!` proc macro | ~6 in the app (plus 341 owned macro lines) | yes | no |

So on the migrated app, `view!` saves about 3–6 lines while adding a crate,
three dependencies, a second syn major, a CI member, and a grammar to
maintain. By the row's own kill criterion, it does not beat `ui!`.

## 5. Disconfirming evidence (required by the row)

The prototype was built to *falsify* the case against the crate. What would
have changed the decision:

1. **Handles that are actually typed** — if `ViewIds` fields could be
   distinct types so that `set_text(ids.go, ...)` failed to compile, the crate
   would carry a real safety win. Experiment: `handle_mixup.rs`. Result:
   compiles; the benefit needs a library-level `WidgetId<Kind>` redesign, not
   a macro.
2. **A cost so small it is invisible** — if the macro crate could avoid the
   syn family or reuse the graph's existing proc-macro dependencies, the
   cost column would shrink. Experiment: `cargo tree -i syn@2.0.119` /
   `-i syn@3.0.6`. Result: the new crate adds syn 2 alongside the serde
   `syn` 3 already in the graph; a second syn major is compiled.
3. **`ui!` panics being a real-world problem** — if wrong attributes
   repeatedly reached native lanes (where a panic is expensive), compile-time
   checking would pay for itself. Evidence available: none filed; the
   `ui!`-related defects in the backlog are grammar/scope questions
   (B-389 gap/padding), not attribute-kind panics, and B-284's `ui_snippet`
   now pre-validates attributes.
4. **A cheap declarative alternative failing** — if `ui!` could not give
   named handles, the crate would be the only path. Experiment:
   `view_ids!` (8 lines of `macro_rules!`, zero dependencies) gives named
   handles over the same trees (`app/src/lib.rs`). Result: it works; the
   remaining delta is compile-time attribute checking only.

None of the four experiments favoured the crate.

## 6. Decision

**Do not add `native-gui-macros` for v1.** Concretely:

1. `ui!`, `Node`, `Bindings`, `Routes`, and `app::run` remain the only
   authoring surfaces; no workspace member, dependency, CI lane, or book
   chapter is added.
2. The compile-time attribute-checking gap is closed by the MCP-004
   `ui_snippet` tool (validates against `WidgetProperty` before code is
   written) and by `ui!`'s documented fail-fast panic; no further work is
   required for v1.
3. The DX-007 budget moves to DX-009: `RowSet`/`set_rows_keyed` (design B-263
   landed; implementation B-396 is the open row). Keyed collection updates
   were the research spike's next-highest-leverage item and are unaffected by
   this decision.
4. If an adopter later wants named handles, the declarative `view_ids!`
   pattern (8 lines in the adopter's own crate, zero dependencies) is the
   recommended answer and can be documented in the cookbook without a new
   crate.

## 7. Revisit triggers

Reopen this decision only if at least one of these is demonstrated with
evidence:

- a filed defect where a wrong `ui!` attribute escaped every test and
  reached a native lane or a release, with compile-time checking named as the
  fix;
- an adopter request for named handles plus a second independent request for
  compile-time attribute checking;
- a library-side move to typed widget ids (which would make a macros crate
  optional rather than necessary, and would justify re-running this
  prototype);
- syn 3 adoption in the workspace making the dependency cost marginal and a
  demonstrated maintenance budget for the duplicated grammar.

## 8. Sources

- B-261 row and its kill criterion (`docs/backlog.md`).
- `docs/spikes/app-authoring-dx-research.md` section 7 (DX-007) and the
  DX-002-DX-006 shipped items (B-256-B-260).
- Prototype: `target/dx-007-prototype/` (scratch, uncommitted; commands in
  section 3 reproduce every output quoted above).
- `starter-template/src/main.rs` (the ported real example).
- `crates/native-gui-core/src/declarative.rs` (`ui!` grammar and attribute vocabulary) and
  `crates/native-gui-core/src/widgets.rs` (`WidgetProperty` table used by the macro's checks).
- `tools/mcp/README.md` (`ui_snippet`, the no-cost mitigation).
