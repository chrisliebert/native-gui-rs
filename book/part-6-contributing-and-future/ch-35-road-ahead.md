# Chapter 35 — The Road Ahead

Every technical book ends with a forecast, and most forecasts rot. This one is built
differently: it reports the project's roadmap stack, its capacity reality, and a
maturity assessment you can check against the same evidence this book has used
throughout — and it says which parts are shipped, which are promised, and which are
merely imagined. Read it as an adoption brief.

**In this chapter:**

- The roadmap stack: PRD, product milestones, and the four five-year plans.
- Mobile: a v2+ program with different semantics, not a checkbox.
- The advanced-controls and builder programs, in maturity order.
- Capacity: the honest constraint, in engineer-years.
- Risks, named.
- An adoption checklist grounded in evidence.

## The roadmap stack

Five documents, each owning a different horizon:

| Document | Owns | Horizon |
|---|---|---|
| `prd.md` | v1.0 user stories, scope decisions | Current release |
| `docs/roadmaps/product-improvements-roadmap.md` | Milestone sequencing, story mapping | Near term |
| `docs/roadmaps/five-year-concurrent-execution-plan.md` | Quarterly horizons, workstreams, file ownership, capacity gates | 2026–2031 |
| `docs/roadmaps/advanced-controls-five-year-plan.md` | PropertyGrid / StyledText / WebView program (Chapter 28) | 2026–2031 |
| `docs/roadmaps/wysiwyg-builder-five-year-plan.md` | Builder ingestion pipeline, UX program, code export (Chapter 32) | 2026–2031 |
| `docs/platforms/mobile-platform-five-year-plan.md` | Android/iOS host architecture and lifecycle | v2+ |

The plans share a discipline worth noting even if you never read them: each has
**gates** (quarterly continue/pivot/defer decisions), **kill criteria**, and
**capacity models** — strategy with exit conditions, not wish lists. When this book
says "planned," it means "has a row, a design, and a gate in one of these."

Laid on one axis, the five-year horizon reads like this (durations are the plan's
own quarters; the WebView band is deliberately split because its entry gate must
pass before its build phase starts):

```mermaid
gantt
    title Five-year horizon (2026 Q4 - 2031 Q3) from docs/roadmaps/five-year-concurrent-execution-plan.md
    dateFormat YYYY-MM-DD
    axisFormat %Y
    section Desktop
    Cocoa baseline to parity        :d1, 2026-10-01, 2027-09-30
    Release hardening to v1 RC      :d2, 2027-10-01, 2028-09-30
    Maintenance to LTS              :d3, 2028-10-01, 2031-09-30
    section Canvas
    Audit, RFC, renderer, core      :c1, 2026-10-01, 2027-09-30
    Images, text, damage, export    :c2, 2027-10-01, 2028-09-30
    Extensions and migration        :c3, 2028-04-01, 2028-12-31
    section Advanced controls
    PropertyGrid model to GA        :a1, 2026-10-01, 2029-06-30
    StyledText provider to GA       :a2, 2027-04-01, 2029-09-30
    WebView entry gate              :a3, 2027-04-01, 2027-09-30
    WebView build to GA candidate   :a4, 2029-07-01, 2031-03-31
    section Mobile
    Android host to GA gate         :m1, 2027-10-01, 2029-06-30
    iOS foundation to GA candidate  :m2, 2029-04-01, 2031-03-31
```

*Figure 35.1: The five-year execution plan's tracks at a glance (desktop, Canvas,
the three advanced-control families, and the two mobile hosts), placed on their
quarters — every band carries quarterly gates and kill criteria in the source
document, and the mobile bands run on the v2+ reduced plan until ownership is
funded (Chapter 35's capacity section).*

## Mobile: different semantics, not a checkbox

The mobile plan is explicit that Android and iOS are **not** "the desktop library
with smaller windows." The documented architecture is host-driven: the platform owns
the application lifecycle and event loop, and Rust participates as a hosted library;
resources are opaque handles rather than filesystem paths; release gates and
semantic profiles differ. That is why the answer to "does native-gui-rs support
mobile?" is a document reference, not a yes — and why desktop application code
should not be shaped around mobile hopes today. The mobile-program rows in
`docs/backlog.md` are the work program.

## Maturity by program

An honest three-tier ledger at the tracked version:

**Shipped and evidenced (desktop core).** The shared model; Mock/GTK4/Win32 lanes
with the test matrix and screenshots; the example suite including the app-scale
applications the Part V case studies cover; accessibility metadata with the Win32
bridge; focus, theming, and art capability models; async proxy; the file-manager,
paint, gallery, and builder example programs at their documented scopes.

**In progress, with named gaps.** Cocoa (skeleton + design + verification workflow);
advanced-controls families (property model landed; hosting spike proven Mock+Win32;
GTK hosting pending); DataGrid richness across lanes; tree expansion models;
accessibility bridges beyond Win32.

**Planned, not built.** Mobile hosts; StyledText and WebView engines; UIA adoption;
the builder's code-export tiers; anything a reader cannot find a row for in
`docs/backlog.md`. If it is not in the backlog with a source, it is imagination —
treat it accordingly.

## The capacity constraint

The advanced-controls plan's first capacity gate states the arithmetic plainly: the
program's committed scope needs a multi-engineer-year investment, while the current
documented capacity is a small fraction of that — on the order of one engineer plus
a reviewer. The plan's response is the right one, and worth copying: *publish the
reduced plan* — sequence families instead of parallelizing them, defer WebView first
if the gate fails, and let quarterly gates re-decide with evidence.

For adopters this is not a sales problem; it is a planning input. A library whose
own roadmap shows the capacity math lets you calibrate your dependence on unshipped
features exactly as well as on shipped ones. Prefer committing to what the matrix
shows; treat roadmap features as options with schedules, not entitlements.

## Risks, named

- **Capacity** (above): the dominant risk. Long horizons with small teams slip;
  the gate structure exists to make slips visible early.
- **Cocoa parity.** The macOS lane's completion is gated on lane work with explicit
  steps (binding migration, per-widget application, runtime evidence). Until
  the platform matrix's macOS cell shows otherwise, plan macOS as "verifiable but not equal."
- **Toolkit drift.** GTK5, Windows UI evolution, and macOS redesigns will land
  eventually; the architecture's answer (one seam, per-lane adapters) contains the
  cost, but migration work is real.
- **Advanced-control substrate.** StyledText's provider and WebView's engine
  integration carry the program's largest technical unknowns; both have kill
  criteria and sanctioned fallbacks (external adapters), which is the difference
  between a risk and a gamble.
- **Adoption feedback loops.** Examples and audits are proxies; real adopters'
  workloads will surface gaps the samples miss. The backlog protocol is the intake
  mechanism — use it.

## An adoption checklist

Grounded in everything this book has shown, the pre-commitment list:

1. **Run the examples on your lane.** The gallery and example index are the fastest
   fidelity check; if your screens resemble Part V's case studies, the risk is low.
2. **Read the matrix rows for the widgets and capabilities you need.** Note the
   evidence tier per lane; anything `L0` is a compile-check, not a behavior.
3. **Prototype the hardest screen first** (the one with the most exotic controls),
   using the core + twin pattern. Its cost is the honest measure of migration.
4. **Budget for the platform differences you are choosing.** Native fidelity is the
   product; per-lane visual review (Chapter 25) is the price.
5. **Pin to the tracked version and re-read the matrix at upgrade time** — this
   book is versioned against exactly that practice.
6. **Engage the backlog.** Gaps you find with evidence are the project's preferred
   currency; the improvement loop is not decoration, it is how the library grew.

## Closing

The native path has always been the longer road: three toolkits, three sets of
conventions, three owners of the pixels. This project's contribution is not the
claim that the road is short — it is the machinery that makes the road walkable and
the progress checkable: one explicit contract, a headless reference lane, a
capability system that refuses loudly, an evidence matrix, and a backlog that
records every promise with its source.

*The Native Contract* documents that machinery and the applications built on it. It
is maintained with the code, versioned against the library, and honest by policy. If
you adopt the library, you inherit the contract — and if you have read this far, you
know exactly what that contract is, what it covers, and what it does not.

## Summary

- The roadmap stack: PRD (current scope), product roadmap (near term), the five-year
  execution and program plans (horizons) — each with gates, and the programs with
  kill criteria.
- Mobile is a v2+ host-driven program with different semantics — not desktop-with-
  smaller-windows.
- Maturity ledger: shipped (desktop core), in progress (Cocoa, advanced families),
  planned (mobile, engines, UIA) — anything not in the backlog with a source is
  imagination.
- Capacity is the dominant constraint and is published; the reduced plan sequences
  families instead of over-promising.
- Five named risks, each paired with the structure that contains it.
- Adoption checklist: run examples, read matrix tiers, prototype the hardest screen,
  budget platform differences, pin versions, engage the backlog.

## Try it

1. Open `docs/roadmaps/five-year-concurrent-execution-plan.md` and find the current quarter's
   gates. List the three most relevant to features you depend on.
2. Take one roadmap feature you care about (say, StyledText) and gather its full
   trail: plan section, backlog rows, kill criteria, and current evidence tier.
   Decide whether your product can schedule on it — then write the sentence you
   would give a stakeholder.
3. Re-read this chapter in six months and check the maturity ledger against the
   matrix. Anything that moved tiers without evidence is a finding worth filing.

*Sources:* `docs/roadmaps/product-improvements-roadmap.md`,
`docs/platforms/mobile-platform-five-year-plan.md`, `docs/roadmaps/five-year-concurrent-execution-plan.md`,
`docs/roadmaps/advanced-controls-five-year-plan.md`, `docs/roadmaps/wysiwyg-builder-five-year-plan.md`,
`prd.md`, `CHANGELOG.md`, `docs/backlog.md`. Tracker rows behind this chapter:
`GH-001`…`GH-019+` (the `prd.md` story set), `B-068` (the advanced-controls
capacity gate), `B-101`…`B-117` (the mobile program), `MATRIX-007` (the macOS
evidence cell; Appendix C maps the cell set).

**Next:** [Appendix A — Widget Quick Reference](../appendices/ap-a-widget-quick-reference.md) →
