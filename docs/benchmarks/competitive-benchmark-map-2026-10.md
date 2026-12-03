# Competitive Benchmark Map: Desktop GUI Benchmark Credibility (October 2026)

> **Date:** 2026-10-17 | **Confidence band:** M (competitor intent is inferred from public artifacts; Native GUI internals are T1) | **Staleness window:** 2027-01-17

---

## Executive Summary

No desktop GUI project publishes a neutral, reproducible, cross-framework benchmark that developers actually trust; the most-cited alternatives are vendor self-benchmarks with stale baselines and single-machine blog tests with single-digit sample sizes. Native GUI already has the strongest measurement *contract* in the category — frozen workloads, paired randomized blocks, bootstrap intervals, Holm correction, provenance hashes, and explicit rejection rules — but it has not produced a single measured six-framework campaign, and one native form adapter still runs on the Mock backend. That gap is both a credibility risk and the largest available opportunity: the first neutral, raw-data-backed Rust GUI task benchmark would become the reference the field currently lacks. The immediate priorities are to fix the Mock/observer integrity defects, run and publish the Linux campaign with raw bundles, and add noise-floor and power calibration so "inconclusive" is defensible. **Publish the first independently reproducible six-framework task benchmark before making any new performance marketing claim.**

---

## How to Read This Document

**What this is:** A structural assessment of the *benchmark evidence market* around desktop GUI frameworks — who owns performance credibility, where trust is eroding, and what Native GUI must build to become the reference. It is not a feature comparison and not a claim that Native GUI is faster.

**Reading by time available:**

| Time | Read | You'll get |
|---|---|---|
| **5 min** | Executive Summary only | The decision and the recommended action |
| **15 min** | Executive Summary + Sections 1–4 | Competitive set, moat ratings, where value is shifting |
| **30 min** | Through Section 10 | Full analysis with recommendations and confidence levels |
| **Deep dive** | Everything including the Appendix | Framework applications, assumptions, self-critique |

**Reading by role:**

| Role | Start with | Then read | Skip unless curious |
|---|---|---|---|
| VP / Exec | Executive Summary | Section 10, Assumption Registry | Framework sections |
| Maintainer / PM | Executive Summary | Sections 2–5, 8–10 | Blue Ocean detail |
| Benchmark contributor | Sections 4–8 | Section 10, Appendix checklist | 7 Powers history |
| Marketing / DevRel | Executive Summary | Sections 6, 8, 10 | Switching-cost decomposition |

---

## Notation Key

**Confidence levels**
- **H (>70% confident)** — strong evidence; act on it.
- **M (40–70%)** — direction probable, evidence mixed; validate before committing resources.
- **L (<40%)** — hypothesis, not finding; do not act without more evidence.

**Evidence tiers** (tagged inline as T1–T6)
- **T1** — direct behavioral/repository evidence: checked-in benchmark code, raw JSON, measured artifacts, CI logs.
- **T2** — primary research: structured interviews, controlled experiments.
- **T3** — expert analysis with disclosed reasoning: engineering blogs, academic papers, synthesis reports.
- **T4** — industry reports and analyst summaries.
- **T5** — executive statements, marketing pages, press releases (strategic signaling, not facts).
- **T6** — punditry, social posts, first-principles inference.

**Competitive power ratings**
- 🟢 **Strong** — mature, accruing, 3+ years to replicate.
- 🟡 **Moderate** — exists but nascent, eroding, or scope-limited.
- 🔴 **Weak/Absent** — no meaningful barrier.

**Recommendation format (O→I→R→C→W)**
- **O**bservation [evidence tier] → **I**mplication (mechanism) → **R**esponse (action, owner, timeline) → **C**onfidence (H/M/L + key assumption) → **W**atch (observable signal).

**Flags**
- `[POTENTIALLY STALE]` — source data older than 6 months.
- `[EVIDENCE-LIMITED]` — conclusion rests on T4–T6 evidence only.

---

## Step 0: Context Fitness Check

| Question | Answer | Consequence |
|---|---|---|
| Is the core problem external (competitive) or internal (activation)? | External: benchmark credibility and positioning. There is also an internal readiness defect (unrun campaign, Mock-only form adapter). | Proceed with a benchmark-credibility map, with an explicit internal-readiness section. |
| Do we have T1–T2 behavioral data? | For Native GUI, yes (repo, CI, raw JSON). For competitors, only public T1 artifacts and T3 synthesis. | Competitor intent claims are capped at M; Native GUI claims can reach H. |
| Is distribution through user choice or IT provisioning? | Developer choice; procurement constrains enterprise adoption. | Benchmark evidence must serve both a 5-minute developer read and a procurement appendix. |
| Is the product standalone or a feature of a larger platform? | Standalone library; the benchmark program is an evidence asset attached to it. | The benchmark can win independently of framework adoption, which is the strategic opening. |

**Context verdict:** A competitive benchmark map is the right artifact. The market is external, the competitive set is identifiable, and the evidence gap is structural rather than a feature deficit.

---

## Step 0b: Framework Selection

| Question type | Primary frameworks | Supporting frameworks | Skipped |
|---|---|---|---|
| Benchmark positioning and why trust is lost | 7 Powers, Jobs-to-be-Done, Blue Ocean, Crossing the Chasm | Aggregation Theory/COAP, Wardley, Win/Loss | Porter's Five Forces (adds no signal for a two-sided evidence market) |

Applying all nine frameworks would dilute the signal. The four primary frameworks answer: who holds durable advantage (7 Powers), what developers hire benchmarks for (JTBD), where the uncontested space is (Blue Ocean), and what "whole product" the mainstream needs (Chasm).

---

## 1. The Competitive Set Is Vendors, Community Harnesses, and "Do Nothing"

| Tier | Competitors | Why they matter |
|---|---|---|
| **Primary** | Tauri, egui/eframe, iced, Slint | The four Rust frameworks Native GUI is compared against; each publishes or fails to publish benchmark evidence. |
| **Secondary** | Flutter Desktop, Qt/PySide, Electron, .NET MAUI, Avalonia | Adjacent ecosystems whose benchmark practices set developer expectations. |
| **Non-obvious / paradigm** | Elanis `web-to-desktop-framework-comparison`, Kalbertodt's 2023 blog, `js-framework-benchmark`, `PtCookie/rust-gui-benchmark`, Flutter's Skia dashboards | These are the artifacts developers actually cite when they distrust vendors. |
| **Non-consumption** | "Do nothing / trust the README" | Most developers never run a benchmark; they read a claim and move on. The biggest competitor is indifference. |

**Decision point:** The relevant question is not "whose framework is faster" but "whose evidence gets cited." Tauri is the only incumbent with a recurring cross-framework pipeline; the community harnesses are the only neutral artifacts; Native GUI has neither a citation base nor a published campaign yet.

---

## 2. No Incumbent Holds a Neutral Benchmark Moat — The Evidence Layer Is Contestable

| Power | Tauri | egui | iced | Slint | Flutter | Native GUI |
|---|:---:|:---:|:---:|:---:|:---:|:---:|
| Scale Economies | 🟡 ecosystem data (T1) | 🔴 none (T1) | 🔴 none (T1) | 🟡 embedded data (T1) | 🟢 device lab + dashboards (T1) | 🔴 small base (T1) |
| Network Effects | 🟡 contributor/citation base (T1) | 🟡 demo ecosystem (T1) | 🔴 none (T1) | 🟡 embedded users (T1) | 🟢 platform ecosystem (T1) | 🔴 none yet (T1) |
| Counter-Positioning | 🔴 self-benchmark conflict (T1) | 🔴 cannot publish without exposing custom-render costs (T6) | 🔴 same (T6) | 🔴 embedded claims do not transfer to desktop (T1) | 🔴 self-referential dashboards (T1) | 🟢 native controls + neutral harness (T1) |
| Switching Costs | 🟡 historical claims + JSON pipeline (T1) | 🔴 none (T1) | 🔴 none (T1) | 🟡 embedded design wins (T1) | 🟢 dashboard habit (T1) | 🔴 no installed evidence base (T1) |
| Branding | 🟢 recognized Rust desktop brand (T1) | 🟢 recognized immediate-mode brand (T1) | 🟡 recognized Rust brand (T1) | 🟡 recognized embedded brand (T1) | 🟢 Google-scale brand (T1) | 🔴 unknown (T1) |
| Cornered Resource | 🟡 recurring harness + raw JSON (T1) | 🔴 microbenchmarks only (T1) | 🔴 microbenchmarks only (T1) | 🔴 compiler/MCU benches only (T1) | 🟢 physical DeviceLab + perf infra (T1) | 🟢 BENCH-001 contract + six-framework harness (T1) |
| Process Power | 🟢 recurring CI publication (T1) | 🔴 no bench CI (T1) | 🔴 no bench CI (T1) | 🔴 no bench CI (T1) | 🟢 perf sheriffs + dashboards (T1) | 🟡 contract/reporting exist, campaign not run (T1) |
| **Accruing / Eroding** | **Eroding** — Electron baseline frozen 2023-09 (T1) | **Static** — no publication (T1) | **Static** — no publication (T1) | **Static** — no desktop evidence (T1) | **Accruing** — but self-referential (T1) | **Accruing if the campaign lands; otherwise static** (T1) |

📊 Key evidence: Tauri's own `benchmark_results` repository has Tauri data through 2026-10-15 but Electron data ending 2023-09-24 [T1: `tauri-apps/benchmark_results`]. Tauri's CI builds and runs only the three Tauri apps; it does not run Wry or Electron [T1: `tauri/.github/workflows/bench.yml`]. egui, iced, Slint, fltk-rs, and gtk4-rs have no benchmark CI job [T1: repo scans, 2026-10-17]. Flutter's dashboards measure Flutter only [T1: `flutter/flutter:dev/benchmarks`]. Native GUI's contract and runner exist, but no measured campaign has been published [T1: `docs/prds/competitive-task-benchmarks/contract-v1.md`; no report in `docs/benchmarks/`].

**Decision point:** No competitor holds more than two strong, *neutral* evidence powers. Tauri's distribution and process power are real but self-interested and eroding; Flutter's infrastructure is strong but not comparative. The evidence layer is structurally contestable (H).

---

## 3. The Durable Switching Cost Is Trust, Not Tooling

Switching-cost decomposition for *adopting a benchmark as evidence* (1–10; higher = harder to abandon):

| Cost type | Tauri self-benchmark | Flutter dashboards | Elanis community CI | Native GUI target |
|---|:---:|:---:|:---:|:---:|
| Financial/contractual | █░░░░░░░░░ 1/10 (T1) | █░░░░░░░░░ 1/10 (T1) | █░░░░░░░░░ 1/10 (T1) | █░░░░░░░░░ 1/10 (T1) |
| Data/migration | █████░░░░░ 5/10 (T1) | ████░░░░░░ 4/10 (T1) | ███░░░░░░░ 3/10 (T1) | ██░░░░░░░░ 2/10 (T1) |
| Workflow/integration | █████░░░░░ 5/10 (T1) | ██████░░░░ 6/10 (T1) | ████░░░░░░ 4/10 (T1) | ████░░░░░░ 4/10 (T1) |
| Identity | ██████░░░░ 6/10 (T6) | ███████░░░ 7/10 (T6) | ██░░░░░░░░ 2/10 (T6) | █░░░░░░░░░ 1/10 (T6) |
| Learning/procedural | ████░░░░░░ 4/10 (T1) | █████░░░░░ 5/10 (T1) | ███░░░░░░░ 3/10 (T1) | ███░░░░░░░ 3/10 (T1) |
| Relational/trust | ██████░░░░ 6/10 (T3) | ███████░░░ 7/10 (T3) | █████░░░░░ 5/10 (T3) | █░░░░░░░░░ 1/10 (T1) |
| Social/community | ███████░░░ 7/10 (T1) | ████████░░ 8/10 (T1) | ████░░░░░░ 4/10 (T1) | █░░░░░░░░░ 1/10 (T1) |

**Key insight:** No benchmark creates meaningful financial or data lock-in. The only durable costs are **relational/trust** and **social/community** — and those are customer-created through repeated citation, not vendor-imposed. Tauri's trust cost is eroding because its baseline is stale and its own maintainers call the benchmark a smoke test; Flutter's is high but scoped to Flutter regressions, not comparisons. Native GUI starts at 1/10 on every trust dimension. The path to a durable position is therefore **reproducibility and independent citation**, not a better marketing page (H).

---

## 4. Value Is Shifting to the Evidence Layer, Not the Runtime

**Aggregation Theory**

| Question | Finding | Evidence |
|---|---|---|
| Who owns the developer relationship? | Framework vendors. Benchmark publishers own the *evidence* relationship, which is weaker but more neutral. | T1: all frameworks publish docs/READMEs; no neutral benchmark authority exists. |
| Are marginal costs near zero? | Yes for publishing raw JSON and reports; the harness is a fixed cost. | T1: Tauri publishes JSON per OS from CI; Elanis publishes `benchmarks.json`. |
| Are acquisition costs decreasing with scale? | Weakly: citation compounds, but each new framework/version adds maintenance. | T3: Tauri's 14-star results repo is cited by blogs, not independently validated. |
| Can suppliers multi-home? | Yes: a developer can cite multiple benchmarks; a framework can appear in many. | T1: Rust GUI projects appear in Elanis, Kalbertodt, and PtCookie simultaneously. |

**Conservation of Attractive Profits (COAP)**

| Layer | State | Who captures value |
|---|---|---|
| Runtime/rendering | Commoditizing (webviews, GPU backends, OS controls are all available) | Framework vendors compete on DX and ecosystem |
| Harness/apps | Custom-built, high effort | Vendors and community projects that invest |
| Raw data + analysis | Underserved, low marginal cost | Whoever publishes it first with credibility |
| Distribution/citation | Scarce | Neutral publishers and trusted blogs |

**Decision point:** As runtimes commoditize, the attractive layer is **neutral, reproducible evidence**. Tauri integrated harness + raw data + distribution but compromised neutrality (self-published, stale baseline, no gate). Elanis integrated CI + raw data but covers only web wrappers. Native GUI can integrate all four layers for native-control Rust apps — a position no incumbent occupies (H).

**Christensen disruption test**

| Test | Evidence | Assessment |
|---|---|---|
| Serves non-consumers? | Teams that need procurement evidence but cannot afford a lab or a vendor benchmark | ✅ |
| "Good enough" for the job? | A frozen task suite with raw JSON and confidence intervals is sufficient for framework selection | ✅ |
| Incumbent cannot respond? | Tauri cannot publish a neutral native-vs-webview task benchmark without exposing webview costs; egui/iced cannot without exposing render costs | ✅ |
| Trajectory toward mainstream? | Procurement and security review increasingly demand reproducible evidence | ⚠️ Watch |

---

## 5. Competitors Say "Fast" but Invest in Regression Tools, Not Neutral Evidence

| Competitor | Stated strategy | Revealed strategy (resource allocation) | Gap = insight |
|---|---|---|---|
| **Tauri** | "Tiny, blazingly fast binaries" (T5) | Recurring CI benchmark, raw JSON, but no regression gate and a 2023 Electron baseline (T1) | The benchmark is a smoke/regression tool and marketing artifact, not neutral evidence. |
| **egui** | "Simple, fast"; "1–2 ms per frame" (T5) | Criterion microbenchmarks for demo UI and tessellation; no CI, no published numbers (T1) | Performance is an engineering side quest, not a credibility program. |
| **iced** | No headline performance claim (T1) | Criterion renderer microbenchmarks; no CI, no published numbers (T1) | Deliberate restraint; no evidence to challenge or cite. |
| **Slint** | "Lightweight, minimal resources" (T5) | Compiler/MCU benchmarks; no desktop comparison (T1) | Embedded credibility does not transfer to desktop. |
| **Flutter** | "Predictable performance" (T5) | Physical DeviceLab, perf dashboards, sheriffs (T1) | Strong regression program, zero cross-framework comparison. |
| **Elanis** | Neutral web-framework comparison (T1) | CI + raw JSON + source apps; only web wrappers (T1) | The most credible neutral artifact, but outside native Rust. |
| **Native GUI** | "Rigorous, evidence-gated benchmarks" (T1) | BENCH-001 contract, runner, reporting, adapters; no measured campaign (T1) | The gap between stated rigor and revealed evidence is the central risk. |

**Wardley position:** Benchmark harnesses are **custom-built** for every project; raw-data publication is **productizing**; a neutral, multi-framework standard is still **genesis**. Native GUI sits at the custom/product boundary with a contract that is more rigorous than any incumbent's, but it has not shipped the product. Tauri has productized a self-benchmark; Flutter has productized a self-dashboard; neither has productized neutrality.

---

## 6. The Blue Ocean Is "Neutral Native Task Evidence," Not "Faster Than Tauri"

**Strategy canvas factors** (offering level, qualitative): bare-window scope, task-level scope, metric breadth, platform coverage, statistical rigor, raw-data disclosure, reproducibility, independence, recency, negative/unsupported reporting.

Incumbents cluster high on brand and ecosystem, low on independence, raw data, negative results, and recency. Native GUI's target curve is high on rigor and disclosure, low on brand — a different value curve, not a better version of the same one.

**ERRC grid**

| Action | Factors |
|---|---|
| **Eliminate** | Bare-window-only headlines; single-run medians; cross-OS ranking from heterogeneous hosts; "up to X" claims. |
| **Reduce** | Hand-authored numbers in prose; framework count in headlines (keep the six-framework matrix but lead with the task). |
| **Raise** | Statistical rigor (paired blocks, bootstrap, Holm, MDE); provenance and hashing; negative/inconclusive reporting; platform lanes. |
| **Create** | A neutral Rust GUI **task** benchmark; public raw bundles and reproduction scripts; stale-claim flags; native-control KPIs (input-to-photon, idle CPU, memory per million rows); an independent-reviewer badge; a public discrepancy log. |

**Six paths**

| Path | Move |
|---|---|
| Alternative industries | Borrow the `js-framework-benchmark` task/raw-data model, not its web scope. |
| Strategic groups | Position between vendor self-benchmarks and one-off blogs. |
| Chain of buyers | Serve the procurement reviewer, not only the developer. |
| Complementary products | Ship a reproduction package and a disclosure table with every claim. |
| Functional vs emotional | Replace "trust us, it's fast" with "rerun it yourself." |
| Time | Rust desktop is moving from early adopters to mainstream; evidence demand rises with procurement. |

---

## 7. The Market Is Pre-Chasm: Developers Want a Number, Procurement Wants a Whole Product

| Question | Finding |
|---|---|
| TAL position | Early adopter / pre-chasm for neutral Rust GUI benchmarks. Developers cite 2023 blog tests; procurement has no standard artifact. |
| Chasm status | In the chasm: vendor data is not trusted, neutral data is incomplete, and no whole product exists. |
| Whole product gap | Hosted/versioned report, raw bundles, reproduction scripts, disclosure table, independent reviewer, claim registry, support/response policy. |
| Bowling-alley head pin | **Data-heavy Rust desktop apps** (W2 tables, W3 logs) where native-control memory and startup advantages are measurable and the incumbent alternatives (Tauri/egui/iced) have visible costs. |
| Next pins | Accessibility/regulated enterprises (native a11y tree), then cross-platform desktop teams (Win32/GTK/Cocoa lanes). |

**Whole product gap by buyer:**

| Buyer | Accepts today | Needs to cross the chasm |
|---|---|---|
| Early adopter | A blog post, a vendor chart, a single run | Raw data, same app, version/date |
| Pragmatist | Nothing without references | Reproducible bundle, confidence intervals, independent review, support |
| Procurement | A vendor claim plus a demo | Disclosure table, signed/attested bundle, negative results, revalidation policy |

---

## 8. Tactical Layer: Native GUI Has the Best Contract and the Weakest Published Evidence

| Capability | Strategic weight | Tauri | Flutter | Elanis | egui/iced | Native GUI now | Native GUI target |
|---|:---:|:---:|:---:|:---:|:---:|:---:|:---:|
| Checked-in benchmark harness | H | ✅ (T1) | ✅ (T1) | ✅ (T1) | ✅ micro (T1) | ✅ (T1) | ✅ (T6) |
| Same app across frameworks | H | 🔄 Tauri/Wry/Electron apps, Electron not run (T1) | ❌ (T1) | ✅ web wrappers (T1) | ❌ (T1) | 🔄 adapters exist, campaign not run (T1) | ✅ (T6) |
| Raw data published | H | ✅ JSON (T1) | ✅ dashboards (T1) | ✅ JSON (T1) | ❌ (T1) | 🚧 schema + runner (T1) | ✅ (T6) |
| Recurring CI cadence | H | ✅ (T1) | ✅ (T1) | ✅ (T1) | ❌ (T1) | 🔄 smoke + budgets only (T1) | ✅ (T6) |
| Regression gate | H | ❌ (T1) | ✅ internal (T1) | ❌ (T1) | ❌ (T1) | 🔄 4 budgets (T1) | ✅ noise-aware (T6) |
| Startup measurement | H | ✅ (T1) | ✅ internal (T1) | ✅ (T1) | ❌ (T1) | 🔄 Windows bare-window (T1) | ✅ per platform (T6) |
| Memory measurement | H | ✅ `mprof` (T1) | ✅ dashboard (T1) | ✅ (T1) | ❌ (T1) | ✅ post-show WS (T1) | ✅ process tree + cgroup (T6) |
| Binary/install size | M | ✅ (T1) | ✅ (T1) | ✅ (T1) | ✅ partial (T1) | ✅ (T1) | ✅ (T6) |
| Input-to-photon latency | H | ❌ (T1) | ✅ internal (T1) | ❌ (T1) | ❌ (T1) | 🚧 contract KPI, no observer (T1) | ✅ calibrated (T6) |
| Frame pacing / jank | H | ❌ (T1) | ✅ internal (T1) | ❌ (T1) | ❌ (T1) | ❌ (T1) | ✅ (T6) |
| Large-data tasks | H | ❌ (T1) | ❌ (T1) | ❌ (T1) | ❌ (T1) | 🚧 W2-L contract (T1) | ✅ (T6) |
| Provenance/hashing | H | 🟡 some metadata (T1) | 🟡 dashboard metadata (T1) | 🟡 CI metadata (T1) | ❌ (T1) | ✅ contract requires it (T1) | ✅ signed bundle (T6) |
| Negative/unsupported results | M | ❌ (T1) | ❌ (T1) | 🟡 some cells (T1) | ❌ (T1) | ✅ rejection rules (T1) | ✅ published (T6) |
| Independent reproduction | H | ❌ (T1) | ❌ (T1) | 🟡 community reruns (T1) | ❌ (T1) | 🚧 reviewer required (T1) | ✅ public invitation (T6) |

**Current-state findings (T1):**
- `scripts/benchmarks/apps/native-gui-form` enabled `features = ["full", "mock"]` and hardcoded `MockBackend`, while the egui, iced, Slint, and fltk form adapters use real UI toolkits. Any W1 timing comparison from that adapter was invalid (fixed in B-1234).
- All three Native GUI adapters defaulted `observer_kind` to `"compositor-confirmed"` when the request omitted an observer, and hashed a synthetic string as "evidence." The runner cross-checks the marker against the manifest's observer, but the adapter should never manufacture the claim (fixed in B-1233).
- `scripts/benchmarks/run_comparison.ps1` is Windows-only; `comparison.md` numbers come from one loaded host.
- CI enforces four microbenchmark budgets; there is no trend/regression tracking for the rest of the suite.
- The contract requires 30 paired blocks across two sessions, 10,000 bootstrap resamples, and Holm α=0.05, but it does not require an A/A noise floor, a power/MDE statement, or a pre-registered analysis manifest.
- No frame-pacing KPI exists; `visible_latency` is defined, but no calibrated observer is implemented.

**Remediation status (2026-10-18):**
- **Fixed (B-1234):** `native-gui-form` now selects `GtkBackend` on Linux when a display is present, refuses the Mock fallback for non-synthetic runs, and emits clean JSON only. Verified under Xvfb: 1,065 semantic actions, oracle pass, 84.6 ms GTK versus ~10 ms Mock.
- **Fixed (B-1233):** Form/table/log adapters no longer default to `compositor-confirmed`; non-synthetic runs require an explicit observer descriptor, the runner passes the manifest observer to the adapter, and `evidence_sha256` now covers a real evidence JSON file. The log adapter also rejects malformed start requests.
- **Open:** the measured Linux campaign, A/A noise floor, frame pacing, multi-platform bare-window lanes, trend tracking, public reproduction package, and generated benchmark page remain tracked as B-1235 through B-1240.

**GTM comparison**

| Dimension | Tauri | Flutter | Elanis | Native GUI |
|---|---|---|---|---|
| Where published | GitHub results repo + website charts (T1) | Skia dashboards (T1) | GitHub README + JSON (T1) | Markdown + JSON in-repo (T1) |
| License | Apache-2.0/MIT (T1) | BSD-3 (T1) | MIT (T1) | MIT (T1) |
| Raw data | Yes (T1) | Yes (T1) | Yes (T1) | Schema/runner, no campaign (T1) |
| Independence | Self (T1) | Self (T1) | Community (T1) | Contract requires reviewer (T1) |
| Recency | Tauri current; Electron 2023 (T1) | Current (T1) | Current (T1) | No campaign (T1) |
| Commercial interest | Vendor (T1) | Vendor (T1) | None (T1) | Vendor (Native GUI) (T1) |

**Customer/user signals**
- Tauri's results repo has ~14 stars despite being the most complete public dataset; citation comes from blogs, not the repo [T1: GitHub, 2026-10-17].
- Elanis has ~1,998 stars and is updated monthly; it is the most credible cross-framework artifact for web wrappers [T1: GitHub, 2026-10-17].
- Kalbertodt's 2023 comparison remains the most-cited Rust GUI reference despite N=3–5 and one Linux machine [T3: blog, 2023-02-03].
- PtCookie's 2026 community harness is the closest neutral artifact: it compares Electron, Tauri, Slint, and GPUI on an 82,327-commit graph and a 1M-row SQLite grid with three runs per combination on five machines [T1: `PtCookie/rust-gui-benchmark` REPORT.md, measured 2026-09-30]. It does not cover the egui/iced/fltk-rs/native-gui set.
- No widely cited independent Rust GUI benchmark covering the six-framework set was found [T3: research synthesis, 2026-10-17].

---

## 9. Trust Is Won by Reproduction and Lost by Ambiguity

| Pattern | Structural cause | Framework attribution |
|---|---|---|
| "Tauri vs Electron" charts are cited but disputed | Stale Electron baseline + self-publication + undefined memory metric | 7 Powers: Branding/Process; JTBD: procurement evidence job |
| "egui is fast" is repeated but unproven | No published benchmark; README estimate | 7 Powers: no evidence power; JTBD: developer wants a number |
| "Native GUI is rigorous" is not yet credible | Contract exists, campaign does not; Mock-only form adapter | 7 Powers: Cornered Resource without distribution; Chasm: whole product gap |
| Blog comparisons get cited despite small N | No neutral alternative; transparency beats polish | JTBD: a transparent but weak artifact beats an opaque vendor claim |
| Community CI comparisons get cited despite noise | Raw data + same apps + recency | Aggregation: marginal cost of publication ~0 |
| Procurement rejects vendor-only evidence | No independent reproduction, no negative results | Chasm: pragmatist buying process |

---

## 10. Strategic Recommendations

### P0 — Fix integrity before publishing anything

**Recommendation 1: Make the native form adapter actually native.** *(Implemented as B-1234, 2026-10-18.)*
- **Observation** [T1]: `scripts/benchmarks/apps/native-gui-form/Cargo.toml` enabled `mock`, and `src/main.rs` hardcoded `MockBackend`; competitor form adapters use real toolkits.
- **Implication:** A W1 comparison would measure Native GUI's headless model against competitors' real UI stacks — an invalid result that would undermine credibility.
- **Response:** Genericize `run()` over `Backend`, select `GtkBackend` on Linux when a display exists, keep `MockBackend` only for synthetic fixture mode, and add a CI assertion that the native-adapter build links a native backend.
- **Confidence:** H — assumes the GTK adapter can drive the same 40-field form (the table/log adapters already do).
- **Watch:** `cargo tree -p native-gui-form --features native-adapter` includes `native-gui-gtk`; a non-synthetic run emits a real `presentation` marker only from GTK.

**Recommendation 2: Never manufacture presentation evidence.** *(Implemented as B-1233, 2026-10-18.)*
- **Observation** [T1]: Form/table/log adapters fell back to `observer_kind: "compositor-confirmed"` and hashed a synthetic string when the request omitted an observer.
- **Implication:** A naive run can produce a "measured" artifact with no external evidence, violating BENCH-001 §1/§4 and poisoning the first public campaign.
- **Response:** Require an explicit observer descriptor and an evidence artifact path in the request; refuse to emit `presentation` otherwise. Extend the runner to verify that `evidence_sha256` matches a file in the immutable bundle.
- **Confidence:** H — the runner already compares marker kind to manifest observer; this closes the remaining gap.
- **Watch:** An adapter run without observer config exits non-zero with an actionable message; `evidence_sha256` resolves to a file.

**Recommendation 3: Run and publish the Linux campaign before any new marketing claim.**
- **Observation** [T1]: BENCH-001/runner/reporting/adapters exist; no measured six-framework report has been published; competitors publish recurring data even when flawed.
- **Implication:** The strongest contract in the category currently has zero citation value. The first neutral Rust GUI task benchmark is an open position.
- **Response:** Execute the controlled Linux pilot on a quiesced host, produce the immutable bundle and report with wins/losses/ties/inconclusive cells, and link it from the README and docs index. No headline without raw data.
- **Confidence:** M — depends on a dedicated host and Tauri adapter completion (B-780/B-781/B-775).
- **Watch:** A report with `measured` cells for all six frameworks, version/date scope, and raw bundle links.

### P1 — Make the evidence defensible

**Recommendation 4: Add an A/A noise floor, power/MDE statement, and pre-registration to BENCH-001.**
- **Observation** [T1]: The contract specifies 30 blocks, two sessions, 10,000 bootstrap resamples, Holm α=0.05, and practical floors, but no A/A calibration, power analysis, or pre-registered analysis manifest.
- **Implication:** Without an A/A floor, "inconclusive" and "equivalent" are judgment calls; without MDE, a null result can hide a real regression.
- **Response:** Amend to contract 1.1.0: 20 null A/A pairs per host, report MDE at 80% power, freeze primary metrics and exclusions in a hashed manifest before timing, and publish deviations.
- **Confidence:** H — standard experimental practice; the reporting pipeline already computes paired statistics.
- **Watch:** Every report includes A/A noise, MDE, and a manifest hash.

**Recommendation 5: Add Linux and macOS bare-window lanes and a quiesced profile.**
- **Observation** [T1]: `run_comparison.ps1` is Windows-only; the published numbers were taken on a host running concurrent workloads.
- **Implication:** The "framework floor" claim is one-platform and noisy; Linux GTK is Native GUI's primary CI lane and macOS is the #1 enterprise objection.
- **Response:** Add `run_comparison.sh` for Linux/macOS, a quiesced-runner profile, per-lane JSON, and explicit "not comparable across OS" labels. Keep the existing Windows lane.
- **Confidence:** H — the measurement protocol is already documented; the work is scripting and host access.
- **Watch:** `comparison.json` gains `linux` and `darwin` lanes; medians are reported with host load metadata.

**Recommendation 6: Add frame pacing and input-to-photon measurement to the native task lanes.**
- **Observation** [T1/T3]: The contract defines `visible_latency` and `miss_rate`, but no adapter implements a calibrated external observer; research shows in-app timers stop before composition/scanout.
- **Implication:** Native controls' biggest advantage (no GPU pipeline, direct OS paint) is invisible; conversely, a slow native paint could be hidden behind an optimistic timer.
- **Response:** Use DWM timing/PresentMon on Windows, `GdkFrameTimings`/Wayland presentation feedback on GTK, and `CADisplayLink` on Cocoa; calibrate against a photodiode or external observer with ≤1 ms error and ≤1% overhead; report p50/p95/p99 and dropped frames.
- **Confidence:** M — platform observer support varies; start with one lane (Linux GTK) and mark others `unsupported`.
- **Watch:** Reports include frame-interval distributions and `miss_rate`, not just task medians.

### P2 — Build the durable evidence position

**Recommendation 7: Add noise-aware regression tracking for the whole Criterion suite.**
- **Observation** [T1]: CI runs a smoke pass and four budget checks; there is no baseline comparison or trend history.
- **Implication:** Regressions inside the current three-orders-of-magnitude headroom can persist for months; the budget gate is a floor, not a trend.
- **Response:** Save Criterion baselines on a dedicated runner, publish trend JSON, set warn/block thresholds at `max(A/A noise, practical significance)`, and require two consecutive runs before blocking.
- **Confidence:** H — standard practice; shared CI runners are too noisy for wall-clock gating.
- **Watch:** A PR that regresses `set_text` by >20% warns or blocks; trend artifacts are retained.

**Recommendation 8: Publish an independent-reproduction package and invitation.**
- **Observation** [T1/T3]: BENCH-001 requires reviewer signoff, but no public "reproduce this" bundle or invitation exists; no incumbent offers one.
- **Implication:** Trust is social; an open reproduction path is a differentiator and a defense against "vendor benchmark" objections.
- **Response:** Ship `reproduce.sh`, raw bundles, environment manifests, a disclosure table, and a public discrepancy log; invite external reruns and publish results whether they confirm or contradict.
- **Confidence:** M — requires the campaign first; the runner/reporting already produce most artifacts.
- **Watch:** An external issue/PR that reruns a claim; a discrepancy entry in the log.

**Recommendation 9: Downgrade overclaims in the v1 performance audit.**
- **Observation** [T1]: `docs/benchmarks/v1-performance-benchmarks.md` labels the Mock microbenchmark suite "TIER-1" and "EXCEEDS v1.0 PERFORMANCE BUDGETS," while the canonical results file explicitly says the host ran concurrent workloads and no quiesced pass exists.
- **Implication:** A skeptical reviewer will treat the strongest-sounding claim as the weakest evidence; this undermines the credible parts of the suite.
- **Response:** Reword to "Mock-engine budgets met; native end-to-end evidence pending," reconcile the layout figures with `benchmark-results.md`, and add a limitations box pointing to B-551/BENCH-006.
- **Confidence:** H — the contradiction is textual and verifiable.
- **Watch:** `grep -n "TIER-1\|EXCEEDS" docs/benchmarks/v1-performance-benchmarks.md` returns only scoped, caveated claims.

**Recommendation 10: Turn benchmark evidence into a product surface, not a repo appendix.**
- **Observation** [T1/T3]: Native GUI's evidence lives in Markdown/JSON; Tauri publishes charts, Flutter has dashboards, Elanis has a README table.
- **Implication:** Citation follows discoverability; a static appendix is invisible to developers evaluating frameworks.
- **Response:** Generate a versioned benchmark page from the raw bundle (task, metric, host, date, CI interval, status), with stale-claim flags and reproduction links. Keep Markdown as the source of truth.
- **Confidence:** M — depends on Recommendations 3 and 8; the reporting generator already emits Markdown.
- **Watch:** A benchmark URL that a third party can cite without reading the repo.

---

## Three Horizons Threat Landscape

| H1 (0–12 months) | H2 (12–36 months) | H3 (36+ months) |
|---|---|---|
| **Threat:** Tauri refreshes its Electron baseline and adds a regression gate; the "Tauri is fast" narrative hardens. **Response:** publish first, with raw data and task workloads. | **Threat:** Elanis or a new community project extends to native Rust frameworks and becomes the neutral reference. **Response:** open the harness and invite contribution; make Native GUI the reference implementation. | **Threat:** A vendor consortium or standards body defines desktop GUI benchmark metrics; Native GUI is a participant, not the author. **Response:** publish the contract as a candidate standard and contribute the harness. |
| **Threat:** A Native GUI integrity defect (Mock adapter, fabricated observer) surfaces after publication. **Response:** fix integrity first; no headline until the bundle is clean. | **Threat:** Platform observers (DWM/Wayland/Cocoa) change and invalidate claims. **Response:** versioned observers + revalidation triggers. | **Threat:** Webview/native performance gap closes; the differentiator shifts to accessibility/DX. **Response:** keep the benchmark multi-metric and explicit about ties. |

---

## Cross-Framework Contradictions

| Contradiction | Framework A says | Framework B says | Resolution |
|---|---|---|---|
| Tauri's moat strength vs. evidence erosion | 7 Powers: Tauri has Branding + Process Power (🟢) | COAP/Win-Loss: its benchmark credibility is eroding (stale baseline, self-published, no gate) | Weight COAP for the *evidence* market: brand wins attention, but neutrality wins citation. Tauri remains the distribution leader, not the evidence leader. |
| Blue Ocean "don't compete on features" vs. JTBD "developers want a number" | Blue Ocean: reframe the arena around neutral evidence | JTBD: the functional job is still "which framework is faster for my app" | Reframe the *evidence product*, not the question. Keep the task metrics; change who owns the answer. |
| Chasm "whole product" vs. current "publish a report" | Chasm: mainstream buyers need a whole product | Current plan: a Markdown report plus raw JSON | The report is the core product; the whole product adds reproduction, disclosure, support, and revalidation. Sequence the core first, then the wrapper. |
| "Mock-first" engineering vs. native evidence | Repo convention: Mock-first, then parity | Benchmark credibility: Mock-only numbers cannot support native claims | Keep Mock for engine regressions; never publish Mock as native evidence. The two tracks must be labeled separately. |

---

## Assumption Registry

| # | Assumption | Framework it underpins | Confidence | Evidence | What would invalidate this |
|---|---|---|---|---|---|
| 1 | A neutral Rust GUI task benchmark will be cited by developers within 12 months of publication. | 7 Powers (Cornered Resource), Aggregation | M | No neutral artifact exists; Elanis/Kalbertodt citation patterns | Developers continue to cite vendor charts despite raw data. |
| 2 | Tauri's Electron baseline stays stale long enough for Native GUI to publish first. | 7 Powers, COAP | M | Electron data ends 2023-09-24; no workflow runs Electron | Tauri refreshes the baseline and adds a gate before Native GUI publishes. |
| 3 | A quiesced Linux host is available for the campaign. | Chasm (whole product), Recommendations 3/5 | M | B-551 and BENCH-006 are host-gated; current host is loaded | No dedicated host is funded; the campaign slips again. |
| 4 | Native GUI's GTK form adapter can reproduce the W1 trace with equivalent work. | Integrity fix, Win/Loss | H | Table/log adapters already run on GTK; the form uses the same `Ui` API | GTK control differences break the trace or the oracle. |
| 5 | Frame-pacing observers can meet the 1 ms/1% calibration gate on at least one platform. | Recommendation 6 | M | Contract already sets the gate; GTK/Wayland expose presentation feedback | Observer overhead or resolution fails the gate; cell stays `unsupported`. |

---

## Self-critique

**Weakness 1: "Neutral evidence" is not a moat.**
The analysis assumes that publishing raw data creates a durable position. In practice, benchmarks are commodities: anyone can copy the harness and rerun it. If Tauri refreshes its baseline and adds a gate, its distribution advantage may overwhelm Native GUI's first-mover evidence. The recommendation to publish first is necessary but not sufficient; the durable asset is the *contract and reviewer network*, not the first report. **Watch:** Tauri ships a current Electron baseline plus a regression gate; if that happens before Native GUI publishes, the window narrows to M/L.

**Weakness 2: The integrity defects may be symptoms, not isolated bugs.**
The Mock form adapter and fabricated observer fallback suggest the benchmark program optimized for "make it run" over "make it accurate." Fixing two files does not fix the incentive. A campaign run by the same authors who wrote the adapters may still produce self-serving choices (workload scope, virtualization policy, warm-up). The contract's independent-reviewer requirement is the real control; if the reviewer is not independent, the evidence is vendor-grade. **Watch:** the first report's reviewer identity and whether they can reject a cell.

**Weakness 3: The market may not care.**
Most developers choose frameworks on ecosystem, docs, and vibes, not benchmarks. A perfect neutral benchmark may be ignored. The analysis treats benchmark credibility as a purchase driver; the validation study says DataGrid/PropertyGrid and macOS support are the real enterprise blockers. Benchmark evidence may be a supporting asset, not a wedge. **Watch:** citation/usage of the first report; if it does not change evaluation behavior, reweight toward product capabilities.

---

## Revision Triggers

| Trigger | What to re-assess | Timeline |
|---|---|---|
| Tauri publishes a current Electron baseline and a regression gate | Sections 2, 4, 10; Recommendation 3 urgency | Check quarterly |
| Native GUI publishes its first measured campaign | Sections 8–10; replace "now" with "published" | On publication |
| A platform observer changes (DWM/Wayland/Cocoa) | Section 8; Recommendation 6 | On OS/SDK release |
| A competitor publishes a neutral native Rust benchmark | Sections 1, 4, 6; the "open position" claim | Check quarterly |
| Procurement feedback rejects the report format | Section 7; whole-product gap | After first external review |
| A benchmark integrity defect is found post-publication | Section 10; retract/repair protocol | Immediately |

---

## Sources

**Native GUI repository (T1)**
- `docs/prds/competitive-task-benchmarks/epic.md` — BENCH epic, workloads W1–W6, W2-L.
- `docs/prds/competitive-task-benchmarks/contract-v1.md` and `contract-v1.json` — frozen methodology, sampling, KPIs, rejection rules.
- `scripts/benchmarks/runner/README.md`, `scripts/benchmarks/reporting/README.md`, `scripts/benchmarks/adapters/README.md`.
- `docs/benchmarks/benchmark-results.md`, `docs/benchmarks/comparison.md`, `docs/benchmarks/comparison.json`, `docs/benchmarks/v1-performance-benchmarks.md`.
- `scripts/benchmarks/run_comparison.ps1`, `scripts/benchmarks/check_bench_budgets.sh`, `scripts/measure_memory.sh`, `scripts/measure_binary_size.sh`.
- `scripts/benchmarks/apps/native-gui-form/`, `native-gui-table/`, `native-gui-log/`.
- the internal backlog B-769–B-785, B-551 (archived, gated).

**Competitor primary artifacts (T1)**
- Tauri benchmark harness and results: <https://github.com/tauri-apps/tauri/tree/dev/bench>, <https://github.com/tauri-apps/benchmark_results> (Tauri data 2026-10-15; Electron data 2023-09-24).
- Tauri benchmark workflow: <https://github.com/tauri-apps/tauri/blob/dev/.github/workflows/bench.yml>.
- Tauri memory dispute: <https://github.com/tauri-apps/tauri/issues/5889> (opened 2022-12-21, closed 2024-05-17).
- egui benchmarks: <https://github.com/emilk/egui/tree/master/crates/egui_demo_lib/benches>, <https://github.com/emilk/egui/tree/master/crates/epaint/benches>.
- egui README performance notes: <https://github.com/emilk/egui/blob/master/README.md>.
- iced benchmarks: <https://github.com/iced-rs/iced/tree/master/benches>.
- Slint benchmarks: <https://github.com/slint-ui/slint/tree/master/internal/compiler/benches>, <https://github.com/slint-ui/slint/blob/master/demos/printerdemo_mcu/bench.rs>.
- Slint MCU blog: <https://slint.dev/blog/porting-slint-to-microcontrollers.html> (2022-03-30).
- fltk-rs README: <https://github.com/fltk-rs/fltk-rs>.
- Szibele memory comparison: <https://szibele.com/memory-footprint-of-gui-toolkits/> (2019-08-16; author calls it non-scientific).
- Flutter benchmarks/dashboards: <https://github.com/flutter/flutter/tree/master/dev/benchmarks>, <https://flutter-dashboard.appspot.com/>.
- Elanis comparison: <https://github.com/Elanis/web-to-desktop-framework-comparison> (updated 2026-10-02).
- Kalbertodt comparison: <https://knt.mapf.net/blog/tauri-vs-iced-vs-egui/> (2023-02-03).
- PtCookie Rust GUI benchmark: <https://github.com/PtCookie/rust-gui-benchmark> (measured 2026-09-30).
- js-framework-benchmark: <https://github.com/krausest/js-framework-benchmark>.
- 7GUIs (fltk-rs implementation): <https://github.com/tdryer/7guis-fltk-rs>.

**Methodology sources (T1/T3)**
- Intel PresentMon console README: <https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md>.
- Microsoft DWM timing info: <https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ns-dwmapi-dwm_timing_info>.
- GTK `GdkFrameTimings.get_presentation_time`: <https://docs.gtk.org/gdk4/method.FrameTimings.get_presentation_time.html>.
- Wayland presentation-time protocol: <https://gitlab.freedesktop.org/wayland/wayland-protocols/-/blob/main/stable/presentation-time/presentation-time.xml>.
- Apple `CADisplayLink`: <https://developer.apple.com/documentation/quartzcore/cadisplaylink>.
- Criterion.rs analysis/FAQ: <https://bheisler.github.io/criterion.rs/book/analysis.html>, <https://bheisler.github.io/criterion.rs/book/faq.html>.
- Kalibera & Jones, *Rigorous Benchmarking in Reasonable Time* (ISMM 2013): <https://doi.org/10.1145/2464157.2464160>.
- Georges, Buytaert & Eeckhout, *Statistically Rigorous Java Performance Evaluation* (OOPSLA 2007): <https://doi.org/10.1145/1297027.1297033>.
- Bencher and CodSpeed documentation (CI regression models): <https://bencher.dev/docs/>, <https://codspeed.io/docs>.

---

## Appendix: Adoptable Benchmark Credibility Checklist

1. Pre-register metrics, practical margin, MDE, exclusions, and stopping rule; hash the analysis manifest.
2. Pin toolchain, dependencies, OS image, framework versions, renderer/backend, and input fixtures.
3. Record CPU/microcode, RAM, GPU/driver, display mode/refresh, governor/turbo/SMT/ASLR, and background load.
4. Use a quiesced host for wall-clock; one job at a time; report host load.
5. Calibrate in-app timers against an external observer; report input-to-photon p50/p95/p99/max.
6. Measure frame pacing (dropped/skipped frames, interval distribution) separately from task latency.
7. Run randomized paired blocks; measure an A/A noise floor; warm up to steady state.
8. Retain all raw runs; predeclare outlier handling; report sensitivity.
9. Report median + 95% CI, effect size, paired test; correct for multiple comparisons; say "inconclusive" inside the margin.
10. Validate every workload with an independent oracle/checksum; block dead-code elimination; declare cold/warm cache.
11. Hold dataset, memory limit, page-cache, and I/O conditions constant; report RSS, page faults, CPU vs wall time.
12. Gate regressions at `max(noise floor, practical significance)`; require two consecutive runs; bisect.
13. Publish raw data, harness, analysis code, environment manifest, and a machine-readable bundle.
14. Sign/attest the bundle; keep an immutable checksum manifest.
15. Publish a disclosure table, date/version scope, negative/unsupported results, limitations, and an independent-reproduction invitation.
