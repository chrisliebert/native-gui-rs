# Native GUI Five-Year Outlook (2026–2031)

> **Status:** Planning baseline (2026-10-05) · **Consolidates:**
> [`five-year-concurrent-execution-plan.md`](../../../docs/roadmaps/five-year-concurrent-execution-plan.md),
> [`advanced-controls-five-year-plan.md`](../../../docs/roadmaps/advanced-controls-five-year-plan.md),
> [`wysiwyg-builder-five-year-plan.md`](../../../docs/roadmaps/wysiwyg-builder-five-year-plan.md)
>
> This is the **go-live-rebaselined** view of the 2026–2031 horizon. The three source
> plans remain the detailed sources of truth for their domains; this document adds the
> strategic frame that go-live introduces: **the public launch is the Year 1 Q1 event
> that starts the adoption flywheel which funds the rest of the horizon.**

---

## 1. The strategic frame: go-live is the flywheel's first turn

The five-year plans were written for a **private** project: one engineer, part-time
reviewer, internal examples as the only "adopters," no public distribution channel.
That frame caps the achievable scope at the **reduced plan** (PropertyGrid + a
StyledText core; WebView deferred) because there is no external adoption loop to fund
or validate the work.

Go-live changes the frame in four ways:

1. **Discoverability.** 1.0.0 on crates.io + a public GitHub org makes `native-gui`
   searchable, installable in one line, and citable. This is the precondition for the
   "≥3 real production adopters" metric (PRD 7.2) that the private repo could never
   meet.
2. **Contribution surface.** Option A (public `native-gui` is canonical, external PRs land
   there) converts the project from single-maintainer to community-maintainable. This
   is the structural answer to the bus-factor risk (R-04) and the capacity gap.
3. **Funding channel.** A public repo with `FUNDING.yml`, GitHub Sponsors, and the
   Native GUI Assurance commercial offering turns sponsorship from hypothetical into
   transactable. The 5-year plans' "secure 4 FTE-equivalents" gate becomes fundable.
4. **Validation loop.** Public issues, external PRs, and real adopter feedback replace
   the internal defense-archive as the primary quality signal. The Mock-first,
   evidence-ledger discipline already in the repo becomes a public trust asset.

**Consequence:** the 5-year outlook is no longer "what one engineer can do in 5 years"
but "what a public project with a growing contributor base and a funding channel can do
in 5 years, gated on the adoption flywheel actually turning." The gates below are
therefore **adoption-gated**, not just capacity-gated.

---

## 2. Capacity reality (unchanged from the source plans)

| Program | Required | Available (1 eng + PT reviewer) | Gap | Funding gate |
|---|---|---|---|---|
| Advanced controls (PropertyGrid + StyledText + WebView) | 14.0 eng-yr | 3.5 eng-yr | **10.5 eng-yr** | 4 FTE-equivalents, else reduced plan |
| WYSIWYG builder (M16 core + ingestion + quality + export) | 6.5 eng-yr | 3.5 eng-yr (shared) | **3.0 eng-yr** | 2.0 FTE + PT design, else reduced plan |

The go-live flywheel is the mechanism that closes these gaps: external contributors
absorb maintenance and parity work; sponsors/consortium funding pays for the advanced
control bets; real adopters prioritize the roadmap. **If the flywheel does not turn
within two quarters of launch, the reduced plan is the honest commitment** (PropertyGrid
+ StyledText core; WebView and builder code-export deferred).

---

## 3. Year-by-year outlook (rebaselined)

### Year 1 (2026 Q4 – 2027 Q3): Launch, prove, and start the flywheel

**Go-live is the Year 1 Q1 event.** The rest of Year 1 is about converting the launch
into a working adoption loop.

| Quarter | Theme | Key outcomes | Gate |
|---|---|---|---|
| Y1 Q1 (2026 Q4) | **Go-live** | 8 phases complete; 1.0.0 on crates.io; 4 public repos + private lab; announcement out | All 8 phases green; no Critical/High risk open |
| Y1 Q2 (2027 Q1) | **Stabilize + first adopters** | Fix launch defects; onboard first 1–2 external adopters; first external PR merged; `SECURITY.md` process exercised | ≥1 external adopter; ≥1 external PR |
| Y1 Q3 (2027 Q2) | **Disconfirm the architecture** | Public stress-test of the `Backend` trait seam; parity gaps surfaced by real apps; reduced-plan decision if flywheel weak | Architecture confirmed or reduced plan activated |
| Y1 Q4 (2027 Q3) | **First funded quarter** | Sponsor/consortium funding secured (or reduced plan locked); PropertyGrid substrate work begins | 4 FTE-equivalent gate decision |

**Year 1 falsification test:** if by Y1 Q4 there are zero external adopters, zero
external contributions, and no funding, the project reverts to the private reduced
plan and the 5-year horizon is not credible.

### Year 2 (2027 Q4 – 2028 Q3): Productize the first proven slices

- **Advanced controls:** PropertyGrid P1–P10 on four backends; first external apps use
  it. StyledText provider gate (Scintilla/Lexilla packaging) passes.
- **WYSIWYG:** M16 core hardened; feature-ingestion pipeline running (builder within one
  quarter of every portable library capability).
- **Community:** contributor base established; triage process mature; release cadence
  predictable (the public trust asset).
- **Gate:** PropertyGrid has ≥2 external adopters; StyledText provider builds
  reproducibly on all four backends.

### Year 3 (2028 Q4 – 2029 Q3): Advanced-control releases

- **Advanced controls:** **PropertyGrid GA**; StyledText S1–S16 + performance gates
  pass (beta).
- **WYSIWYG:** PropertyGrid inspector migration complete; accessibility audit #1 clean
  (WCAG 2.2 AA, zero severity-1/2); code-export alpha.
- **Community:** the project is maintainable without the original maintainer being the
  sole blocker (bus-factor risk structurally reduced).
- **Gate:** each control family releases independently; no bundled failure.

### Year 4 (2029 Q4 – 2030 Q3): WebView decision + integration

- **Advanced controls:** **StyledText GA**; WebView W1–W5 with threat model and
  capability matrix (alpha) — **only if** the Year 4 Q1 entry gate passes (three written
  adopter use cases, "no webview shell" positioning approved, threat model proven).
- **WYSIWYG:** code-export beta + templates; components decision; StyledText code-pane
  evaluation; editor UI localization.
- **Gate:** WebView secure local fixtures pass; no GA if policy defaults are ambiguous.

### Year 5 (2030 Q4 – 2031 Q3): Stabilization, pilots, independent GA

- **Advanced controls:** **WebView GA** (if the bet was funded and gated green);
  all-family accessibility/performance; migration docs; long-duration tests.
- **WYSIWYG:** GA-quality evidence; all quality metrics green for two consecutive
  quarters; ledger contains zero unexplained gaps.
- **Community:** native-gui is a stable, independently-maintained public project with a
  sustainable funding model.
- **Gate (2031-09-30):** each family can release independently; no bundled failure;
  green manifests, adopters, ownership, support docs, and annual SDK update drill.

---

## 4. The 2031-09-30 falsification test (consolidated)

The vision is **false** if, on 2031-09-30, **any** of the following holds:

1. Any control family (PropertyGrid, StyledText, WebView) lacks a stable portable tier
   on one of the four backends.
2. Any required behavior forces application code to branch on the operating system.
3. Any core workflow cannot run headlessly through the Mock backend.
4. (WYSIWYG) Any portable capability is absent from the builder for more than one
   quarter after its library landing.
5. (WYSIWYG) Any core editing task cannot be completed keyboard-only, or an
   accessibility review finds an open severity-1/2 defect.
6. The project still depends on a single maintainer with no contributor base or
   funding channel (the flywheel never turned).

If the test is false, the honest statement is the **reduced plan**: a stable,
well-maintained native GUI library with PropertyGrid and a StyledText core, no WebView,
and a hardened WYSIWYG builder — which is still a credible, valuable product.

---

## 5. What go-live changes in the 5-year plan (delta summary)

| Dimension | Private frame (source plans) | Go-live frame (this outlook) |
|---|---|---|
| Adoption metric | Internal examples only | ≥3 real external production adopters (PRD 7.2) |
| Contribution | Single maintainer | Community-maintainable (Option A) |
| Funding | Hypothetical sponsorship | Transactable (Sponsors + Assurance + consortium) |
| Quality signal | Internal defense archive | Public issues + external PRs + evidence ledger |
| Capacity gate | 4 FTE or reduced plan | 4 FTE **funded by the flywheel**, or reduced plan |
| WebView bet | Deferred (no funding) | Fundable if adopter use cases materialize publicly |
| Risk profile | Bus-factor dominant | Bus-factor reduced by community; leak/legal risks added (managed) |

---

## 6. Decision points the go-live enables

1. **Y1 Q4 capacity gate** — with public adoption data, the "secure 4 FTE or activate
   reduced plan" decision is evidence-based, not speculative.
2. **Y4 Q1 WebView entry gate** — public adopter use cases are collectable; the
   "no webview shell" positioning is testable against real demand.
3. **Y2 Q2 WYSIWYG code-export gate** — two in-repo adopters using an exported artifact
   is achievable with a public contributor base.
4. **Annual SDK update drill (Y5)** — a public release cadence makes the provider
   upgrade process a real, exercised capability.

---

## 7. Sources

- [`five-year-concurrent-execution-plan.md`](../../../docs/roadmaps/five-year-concurrent-execution-plan.md) — execution model, workstreams, quarterly gates, capacity slots.
- [`advanced-controls-five-year-plan.md`](../../../docs/roadmaps/advanced-controls-five-year-plan.md) — PropertyGrid/StyledText/WebView bets, manifests, capacity gate, kill criteria.
- [`wysiwyg-builder-five-year-plan.md`](../../../docs/roadmaps/wysiwyg-builder-five-year-plan.md) — builder vision, ingestion pipeline, quality program, code-export gates.
- [`prd.md`](../../../prd.md) — business goals (2.1 crates.io publish), metrics (7.2 adopters), release criteria (7.4).
- [`risk-assessment.md`](risk-assessment.md) — R-04 (bus factor), R-05 (overstated claims) as the risks the flywheel mitigates.
