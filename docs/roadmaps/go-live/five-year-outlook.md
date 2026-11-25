# Native GUI Five-Year Outlook (2026–2031)

> **Status:** Single-repo open-source baseline (updated 2026-11-24) · **Consolidates:**
> [`five-year-concurrent-execution-plan.md`](../five-year-concurrent-execution-plan.md),
> [`advanced-controls-five-year-plan.md`](../advanced-controls-five-year-plan.md),
> [`wysiwyg-builder-five-year-plan.md`](../wysiwyg-builder-five-year-plan.md)
>
> This is the **go-live-rebaselined** view of the 2026–2031 horizon. The three source
> plans remain the detailed sources of truth for their domains; this document adds the
> strategic frame that the single-repo public launch introduces: *The Native Contract*
> book already lives in its own repository (`../the-native-contract`), and **the public
> launch of `chrisliebert/native-gui-rs` + `1.0.0` on crates.io is the Year 1 Q1 event
> that starts the adoption flywheel.**

---

## 1. The strategic frame: go-live is the flywheel's first turn

The original five-year plans were written for a **private** project: one engineer,
part-time reviewer, internal examples as the only consumers, and no public crate registry
distribution. That private frame caps achievable scope at the **reduced plan**
(PropertyGrid + a StyledText core; WebView deferred) because there is no external adoption
loop to fund or validate larger investments.

Launching `chrisliebert/native-gui-rs` as a **single unified public monorepo** paired
with `1.0.0` on crates.io changes the frame in four ways:

1. **Discoverability.** `1.0.0` across all 10 workspace crates on crates.io plus a public
   GitHub repository makes `native-gui` searchable, installable via `cargo add native-gui`,
   and immediately runnable with [`starter-template/`](../../../starter-template/Cargo.toml).
   This is the precondition for external production adoption rather than internal-only examples.
2. **Unified Contribution Surface.** Keeping core crates (`crates/`), flagship examples
   (`apps/native-gui-examples/`), the WYSIWYG builder (`apps/native-gui-builder/`),
   developer tools (`tools/`), and visual verification scripts (`scripts/`) together in
   one repository lets contributors fix a widget bug and verify its layout, Mock E2E tests,
   and platform rendering inside a single pull request without cross-repo submodule coordination.
3. **Sustainable Governance & Sponsorship Channel.** Public governance docs
   ([`GOVERNANCE.md`](../../../GOVERNANCE.md), [`CONTRIBUTING.md`](../../../CONTRIBUTING.md),
   [`SECURITY.md`](../../../SECURITY.md), [`CODE_OF_CONDUCT.md`](../../../CODE_OF_CONDUCT.md))
   and verified sponsorship channels turn individual maintenance into a transparent project
   where optional future commercial support remains cleanly separated from the MIT core.
4. **Public Validation Loop.** Public GitHub issues, external pull requests with automated
   CI (`push` and `pull_request` triggers in `.github/workflows/ci.yml`), headless Mock E2E
   testing, and evidence-backed capability matrices turn internal engineering rigor into a
   public trust asset.

**Consequence:** the 5-year outlook is not "what one maintainer can build in private" but
"what a single public repository with real adopter feedback, deterministic testing, and
eventual contributor/sponsor capacity can responsibly sustain." Multi-year bets below
remain **adoption-gated**, not fixed calendar promises.

---

## 2. Capacity reality & reduced-plan discipline

| Program | Required Scope Effort | Baseline Single-Maintainer Capacity | Funding / Contributor Gate | Fallback Scope (Reduced Plan) |
|---|---|---|---|---|
| **Advanced controls** (`PropertyGrid`, `StyledText`, optional `WebView`) | ~14.0 eng-yr | ~3.5 eng-yr | Funded contributor capacity (~4 FTE-eq), else reduced plan | Lean `PropertyGrid` + `StyledText` core; defer `WebView` |
| **WYSIWYG builder** (`apps/native-gui-builder`: M16 core + ingestion + quality + code-export) | ~6.5 eng-yr | ~3.5 eng-yr (shared) | Dedicated maintainer/design capacity (~2.0 FTE), else reduced plan | Harden core visual inspector & builder parity; defer code-export |

Keeping core, builder, examples, and tools in one repository avoids wasting baseline
engineering capacity on multi-repo cutover, export maps, and submodule synchronization. If
the adoption flywheel does not turn within two quarters of the `1.0.0` launch, the
**reduced plan** stays the honest commitment: rock-solid core controls across Win32,
GTK4, Cocoa, Web, TUI, and Mock, a lean PropertyGrid + StyledText foundation, and a
dependable visual builder — without promising unfunded multi-year features.

---

## 3. Year-by-year outlook (rebaselined for single-repo launch)

### Year 1 (2026 Q4 – 2027 Q3): Launch, prove, and start the flywheel

**Go-live is the Year 1 Q1 event.** Year 1 converts the clean single-repo workspace into a
working public open-source project.

| Quarter | Theme | Key outcomes | Gate |
|---|---|---|---|
| **Y1 Q1 (2026 Q4)** | **Single-repo Go-Live** | 3-phase go-live complete (`readiness`, `public`, `publish`); all 10 workspace crates `1.0.0` on crates.io; PR CI active; launch announcement out | All 3 phases green in `scripts/go_live_status.py`; zero Critical/High risks open |
| **Y1 Q2 (2027 Q1)** | **Stabilize + first adopters** | Triage first public issue reports; run live macOS verification/screenshots on macOS CI or hardware; onboard first external adopters and PRs | ≥1 external adopter feedback loop; ≥1 external PR landed cleanly |
| **Y1 Q3 (2027 Q2)** | **Stress-test the `Backend` seam** | Real downstream apps stress-test layout, dialogs, data grids, IME, and minimal-feature profiles; parity gaps tracked openly | Architecture holds or reduced plan locked honestly |
| **Y1 Q4 (2027 Q3)** | **Capacity review gate** | Evaluate contributor velocity and sponsorship traction before committing multi-year investments in advanced controls | Capacity / adoption gate review |

**Year 1 falsification test:** if by Y1 Q4 there is zero external adoption and zero
outside contribution, the project stays scoped to the **reduced plan** and focuses strictly
on core backend reliability rather than expanding into heavy control families.

### Year 2 (2027 Q4 – 2028 Q3): Productize the first proven slices

- **Core & Parity:** Keep Win32, GTK4, Cocoa, Web, TUI, and Mock behavior synchronized
  with automated cross-platform screenshot comparisons and visual glitch audits.
- **Advanced Controls:** Mature `PropertyGrid` contracts behind opt-in feature flags
  (preserving minimal `--no-default-features` binary size budgets enforced by `tools/size-probe`);
  validate any `StyledText` native provider packaging reproducibly across desktop OS targets.
- **WYSIWYG Builder:** Keep `apps/native-gui-builder` continuously synchronized with every
  portable widget and layout capability without duplicating core layout semantics.
- **Community:** Clear contributor workflows via `CONTRIBUTING.md`, predictable minor
  releases under `1.x` semver stability, and responsive security disclosure under `SECURITY.md`.
- **Gate:** External apps use `PropertyGrid` cleanly without feature bloat regressions.

### Year 3 (2028 Q4 – 2029 Q3): Independent control maturity

- **Advanced Controls:** Graduate `PropertyGrid` to GA and advance `StyledText` performance
  and accessibility contracts only when feature-gated cleanly.
- **WYSIWYG Builder:** Keyboard-only accessibility audit clean (WCAG 2.2 AA expectations),
  layout diagnostics integrated, and code-export prototype evaluated only if funded/needed.
- **Community:** Multiple active reviewers/maintainers reduce single-maintainer bus factor
  risk (R-04).
- **Gate:** Each opt-in control family releases modularly without breaking core compile times
  or binary size budgets.

### Year 4 (2029 Q4 – 2030 Q3): Optional `WebView` entry gate + ecosystem tooling

- **Advanced Controls:** Evaluate an opt-in `WebView` widget **only** if written adopter
  demand proves necessary AND security/threat-model boundaries preserve `"no webview shell"`
  as the default core architecture.
- **WYSIWYG Builder:** Localization support, reusable component palettes, and optional
  templated project generation inside `starter-template/` / builder workflows.
- **Gate:** Security sandbox defaults verified prior to any opt-in `WebView` release.

### Year 5 (2030 Q4 – 2031 Q3): Long-term stability & sustainable maintenance

- **Cross-Platform Parity:** Consistent accessibility, HiDPI/fractional scaling, IME, and
  retained `CanvasScene` / `VulkanCanvas` / `MetalCanvas` maturity across supported platforms.
- **Supply Chain & Safety:** Clean Miri/UBSan/fuzzing hygiene, zero undocumented `unsafe`
  blocks (`safety_comments` checks green), and deterministic CI visual regression suites
  running cleanly across Windows, Linux, and macOS runners.
- **Sustainable Stewardship:** Predictable LTS cadence under `GOVERNANCE.md`.

---

## 4. The 2031-09-30 falsification test (consolidated)

The long-term vision is **falsified** if, on 2031-09-30, **any** of the following holds:

1. Any core portable control lacks honest, documented native behavior on desktop OS backends.
2. Application business logic is forced to branch on `#[cfg(target_os = ...)]` for portable widgets.
3. Core widget layouts, menus, dialogs, or event flows cannot be tested headlessly via the Mock backend.
4. Opt-in feature flags fail minimal-binary-size discipline when applications disable unused widgets/backends.
5. Accessibility or keyboard-navigation regressions block core desktop workflows.
6. The repository remains solely single-maintainer without any external contributors or sustainable support model.

If falsified on capacity, the **reduced plan** remains an authoritative, high-value outcome:
a focused, MIT-licensed, rock-solid native Rust GUI core backed by genuine Win32, GTK4, and
Cocoa controls with deterministic Mock testing.

---

## 5. What launching as a single public repo changes (delta summary)

| Dimension | Prior Multi-Repo Plan (Retired) | Single-Repo Public Launch (Current) |
|---|---|---|
| **Book separation** | Planned submodule/overlay scrub | Already completed cleanly in sibling repo `../the-native-contract` |
| **Repo topology** | 4 split public repos + private lab | 1 public monorepo (`chrisliebert/native-gui-rs`) + 10 crates.io packages |
| **Contributor DX** | Cross-repo PRs & submodule pointer bumps | Single-PR edits spanning core crate, showcase examples, builder, and docs |
| **CI feedback loop** | Fragmented per-repo CI + sync scripts | Unified `.github/workflows/ci.yml` across crates, examples, docs, and hygiene |
| **Maintenance overhead** | High (export maps, overlays, sync bots) | Low (zero split plumbing; full baseline engineering focus on quality & adoption) |
| **License clarity** | Pending split scrubs | Clear MIT license on repo root & 10 crates; book explicitly separate |

---

## 6. Sources

- [`five-year-concurrent-execution-plan.md`](../five-year-concurrent-execution-plan.md) — concurrent workstreams and capacity gating.
- [`advanced-controls-five-year-plan.md`](../advanced-controls-five-year-plan.md) — `PropertyGrid`, `StyledText`, and `WebView` entry/kill criteria.
- [`wysiwyg-builder-five-year-plan.md`](../wysiwyg-builder-five-year-plan.md) — builder ingestion pipeline and quality bar.
- [`prd.md`](../../../prd.md) — product requirements and adoption goals.
- [`risk-assessment.md`](risk-assessment.md) — launch risks, bus-factor mitigations, and rollback criteria.
