# Commercial Strategy, Monetization & Market Research Hub

Welcome to the `native-gui` business and commercial documentation hub. This directory contains the complete commercialization strategy, enterprise market research, customer discovery validation, competitive intelligence, launch playbooks, and legal licensing frameworks for `native-gui`.

`native-gui` combines native desktop controls, a headless `Mock` backend for application-flow
tests, and an MIT-licensed public core. The proposed **Native GUI Assurance** business
model sells scoped engineering services, not permission to use the library.
Dependency and platform-asset obligations remain separate from the MIT license.

## Start here: Native GUI Assurance

**The library is MIT. The partnership is commercial.**

| Document | Purpose |
|---|---|
| [Current native-gui press release](press-release.md) | Project announcement, GitHub installation route, current platform status, and support links |
| [Offer and commercial boundaries](native-gui-assurance.md) | Readiness Review, Team, Release, and Sponsored Engineering; quote-based pricing, coverage, licensing, and delivery limits |
| [Complete marketing content kit](native-gui-assurance-marketing-kit.md) | Landing page, SEO, pricing page, FAQ, launch article, email sequence, social posts, buyer brief, and form microcopy |
| [Sales and launch playbook](native-gui-assurance-sales-playbook.md) | Discovery, qualification, objection handling, proposal template, delivery handoff, campaign, metrics, and publication gates |
| [Founder business and operating plan](native-gui-assurance-business-plan.md) | Chris Liebert's pricing/capacity model, business setup, sales operations, launch sequence, and case-study template |
| [Donations and sponsorship setup](donations-and-sponsorship.md) | Ko-fi and GitHub Sponsors activation, funding-button wiring, supporter copy, fees, and payment/privacy boundaries |

**Founder and commercial contact:** Chris Liebert,
[Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues).
Assurance engagements and voluntary contributions are distinct: donations fund
general open-source work, not contractual services.

**Status:** Proposed offering, not a claim of staffed support or approved SLAs.
Use exploratory copy until the publication gates pass.

The older strategy suite below remains background planning. Its dollar prices,
per-developer tiers, market estimates, interview assertions, premium-feature lists,
certification language, and delivery promises are not approved Assurance terms or
proof of current commercial availability. Do not reuse them in Assurance campaigns
without separate verification and approval. The software EULA draft does not govern
Assurance services, and public MIT functionality is not retroactively paywalled.

---

## The Core Business Strategy Suite

The commercial strategy is documented across five comprehensive deliverables:

| Document | Identifier / Context | Focus & Deliverable | Primary Audience |
|:---|:---|:---|:---|
| **[`monetization-market-research.md`](monetization-market-research.md)** | BIZ-001 | Macro market sizing ($1.8B–$2.5B native GUI TAM), vertical analysis, competitor intelligence, five monetization pillars, and 3-year venture/bootstrapped financial model ($300k Y1 → $1.2M Y2 → $3.7M Y3). | Leadership, Investors, Product Strategy |
| **[`business-plan-deck.md`](business-plan-deck.md)** | Commercial Deck | Four-tier business model (Community, Pro, Enterprise, Consortium), open-source sustainability, customer acquisition economics, unit margins, and risk mitigation. | Leadership, Enterprise Sales, Investors |
| **[`customer-validation-study.md`](customer-validation-study.md)** | B-198 / BIZ-001 | Empirical discovery across 10 enterprise engineering teams deploying Rust: pain point validation, feature criticality (`DataGrid` 5.0/5.0, `PropertyGrid` 4.7/5.0), calibrated willingness-to-pay ($1,999/dev/yr), and non-negotiable procurement gates. | Product, Sales, Engineering Leadership |
| **[`marketing-launch-kit.md`](marketing-launch-kit.md)** | GTM Playbook | Launch positioning statements, multi-channel rollout (Show HN, Reddit /r/rust, Twitter/X, developer forums), objection handling scripts, and comparative analysis matrices. | Marketing, Developer Relations, Community |
| **[`competitive-marketing-research-2026-10.md`](competitive-marketing-research-2026-10.md)** | BIZ-002 | Refreshed competitive landscape (October 2026), 4-point defensible wedge sharpening, repository vs. public positioning audit, and prioritized P0–P2 product and marketing improvement plan. | Product Management, Marketing, Engineering |
| **[`../benchmarks/competitive-benchmark-war-map-2026-10.md`](../benchmarks/competitive-benchmark-war-map-2026-10.md)** | Benchmark credibility | Who owns desktop GUI benchmark evidence across Tauri, egui, iced, Slint, Flutter, and community harnesses; prioritized plan to make Native GUI's benchmarks the neutral reference (2026-10). | Product, Engineering, DevRel |

---

## Detailed Profiles of the Core Suite

### 1. Market Research & Monetization Opportunities ([`monetization-market-research.md`](monetization-market-research.md))
- **ID:** BIZ-001
- **Key Insights:**
  - Identifies the dual market failure in desktop Rust: **The Webview Tax** (150 MB RAM idle, ~120 MB binary, IPC lag) and **The Uncanny Valley** (custom renderers failing OS accessibility, IME, and native theming).
  - Competitor analysis covering Slint UI (tri-license constraints, custom rendering), Tauri/CrabNebula (webview IPC limits), egui/iced (immediate-mode/canvas non-native rendering), and Qt Group ($3,950+/dev/yr licensing costs and C++ memory safety liabilities).
  - Identifies the **$300M+ commercial component vendor vacuum**: zero commercial component vendors (DevExpress, Telerik, Infragistics, Syncfusion) provide Rust components.
  - Formulates the Five Monetization Pillars: Tiered Subscriptions, Premium Components Suite, Infrastructure Cloud, Compliance Packs, and Visual Tooling (WYSIWYG).

### 2. Commercial Strategy & Pitch Deck ([`business-plan-deck.md`](business-plan-deck.md))
- **Structure:** 12-slide executive presentation detailing the commercialization roadmap.
- **Key Tenets:**
  - **Four-Tier Revenue Model:**
    - **Community (Free forever, MIT):** Win32 + GTK4 + Cocoa + Mock, 31 core widgets, full native accessibility, zero lock-in.
    - **Pro ($49/dev/month or $499/year):** Advanced theming, async reactive state bridges, priority issue response, and pre-built binaries.
    - **Enterprise ($199/dev/month or $1,999/year):** Production-grade `DataGrid` & `PropertyGrid` components, SLA support, zero-telemetry certification, and source code escrow.
    - **Consortium ($50,000–$100,000+/year):** Dedicated engineering allocations, upstream roadmap voting, and tailored compliance packages.
  - Unit economics: gross margins of 80–95%, LTV:CAC ratios of 3:1 to 5:1, and negative net churn in enterprise cohorts.

### 3. Enterprise Customer Validation Study ([`customer-validation-study.md`](customer-validation-study.md))
- **ID:** B-198 / BIZ-001 companion
- **Empirical Scope:** 10 qualitative, 60-minute structured interviews with VPs of Engineering and Principal Architects across Fintech (HFT, crypto custody, fixed income), Medical Devices (surgical robotics, Class III cardiac), Defense/Aerospace (UAV telemetry, naval combat, ground stations), and SCADA/Energy.
- **Core Findings:**
  - **100% Dissatisfaction** with current desktop alternatives (Electron memory overhead breaking Citrix/VDI hypervisor density; custom canvas GUIs failing Section 508 / WCAG federal accessibility mandates; Qt commercial audits and LGPL legal risks).
  - **Calibrated Willingness-to-Pay:** High-confidence validation of **$1,999/developer/year** for the Enterprise tier.
  - **Component Urgency:** `DataGrid` scored 5.0/5.0 and `PropertyGrid` scored 4.7/5.0 as required blockers for production migration.
  - **Procurement Mandates:** Enterprise adoption is strictly contingent upon zero telemetry, offline node-locked or floating license key verification, and source escrow.

### 4. Marketing Launch Kit & Positioning Playbook ([`marketing-launch-kit.md`](marketing-launch-kit.md))
- **Role:** Comprehensive execution kit for developer-facing go-to-market communication.
- **Contents:**
  - The Core Narrative: "True native controls, headless CI testing, zero webview bloat, pure Rust safety."
  - Launch templates for Show HN, Reddit (`r/rust`, `r/programming`), Twitter/X announcement threads, and community forums.
  - Detailed objection handling addressing common questions: "Why not Slint?", "Why not Tauri?", "Why not iced/egui?", and "Is macOS really ready?".
  - Comprehensive feature comparison matrix illustrating `native-gui` advantages across accessibility, memory, binary size, and testing ergonomics.

### 5. Competitive Marketing Research & Improvement Plan ([`competitive-marketing-research-2026-10.md`](competitive-marketing-research-2026-10.md))
- **ID:** BIZ-002
- **Role:** Fall 2026 competitive landscape review and repository positioning audit.
- **Key Findings & Plan:**
  - **The 4-Point Defensible Wedge:** `native-gui`'s defensibility lies in the intersection of real OS controls + headless `Mock` backend + MIT license + zero-IPC direct FFI.
  - **Positioning Audit Remediations:**
    - Resolves the legacy `native-gui` branding split across starter templates and marketing collateral to point cleanly to `native-gui` 1.0.0.
    - Synchronizes public macOS status with shipped core evidence; the current matrix now records 56/61 screenshot examples, while older test/capture totals remain historical.
    - Formulates dated, gated delivery commitments for Enterprise anchor controls (`DataGrid` and `PropertyGrid`).
  - Prioritized P0 (Immediate unblockers), P1 (Marketing wedge elevation), and P2 (Enterprise anchor delivery) execution backlog.

---

## Supporting Business, Brand & Legal Assets

In addition to the five strategy documents, this directory maintains essential brand, marketing, and legal assets:

- **[`brand-guidelines.md`](brand-guidelines.md)**: Visual identity standards, logo lockups, typography choices, and brand color palette (`Slate #0F172A`, `Blue #3B82F6`, `Emerald #10B981`).
- **[`launch-blog-post.md`](launch-blog-post.md)**: Public announcement post describing the motivation behind `native-gui`, the architectural journey, and performance benchmarks.
- **[`webview-tax-calculator.html`](webview-tax-calculator.html)**: Interactive, client-side calculator for enterprise fleet deployments; models RAM footprint, install footprint, and infrastructure savings comparing Electron, Tauri, and `native-gui` (verified by `scripts/check_webview_tax_page.py`).
- **[`EULA-DRAFT.md`](EULA-DRAFT.md)**: Comprehensive commercial software license agreement template governing Pro and Enterprise tiers, including terms for offline verification, warranties, liability limits, and source code escrow.

---

## Strategic Commercial Pillars & Competitive Moat

```mermaid
flowchart TD
    subgraph Commercial Wedge
        A["Genuine Native OS Controls<br>(Win32 / GTK4 / Cocoa)"] --- B["Headless Mock Backend<br>(Deterministic CI / Regulated Testing)"]
        B --- C["Zero-IPC Direct FFI<br>(Sub-millisecond Latency, &lt;16MB RSS)"]
        C --- D["Permissive MIT Core<br>(Zero Royalty, Free Forever)"]
    end

    subgraph Revenue Model
        E["MIT Core<br>(No Assurance subscription required)"]
        F["Assurance Readiness Review<br>(Fixed-scope quote)"]
        G["Assurance Team / Release<br>(Scoped recurring services)"]
        H["Sponsored Engineering<br>(Milestones and acceptance evidence)"]
        E --- F
        E --- G
        E --- H
    end

    subgraph Target Verticals
        I["Fintech & Trading<br>(Zero GC, Sub-ms updates)"]
        J["Medical Devices (IEC 62304)<br>(Deterministic Headless CI)"]
        K["Defense & Gov (ITAR)<br>(Air-Gapped, Zero Telemetry)"]
        L["SCADA & Energy<br>(Decade Longevity, High Reliability)"]
    end
```

### The Unassailable Four-Point Wedge
1. **Genuine OS Controls:** Pixel-perfect OS fidelity, full accessibility tree exposure (`UIA`, `AT-SPI2`, `NSAccessibility`), operating system keyboard shortcuts, and native system high-contrast theming without custom canvas emulation.
2. **Headless `Mock` Backend:** The only Rust GUI framework offering a complete headless backend capable of running high-velocity, deterministic integration tests on headless CI servers without Xvfb or virtual display drivers.
3. **Zero-IPC Direct FFI:** Direct native control manipulation in process memory. Eliminates JSON serialization, webview IPC hops, Chromium multiprocess overhead, and garbage collection pauses.
4. **Permissive Open-Source Foundation:** The core platform is MIT-licensed, eliminating customer fear of predatory licensing changes, royalty fees, or copyleft contamination.

---

## Technical Audits & Cross-References

The commercial strategy is validated by technical and benchmark data across the repository:

- **Technical Analysis:** [`docs/audits/the-webview-tax.md`](../audits/the-webview-tax.md) — Detailed empirical measurement of Electron, Tauri, and native GUI resource consumption.
- **Benchmark Suite:** [`docs/benchmarks/benchmark-results.md`](../benchmarks/benchmark-results.md) and [`docs/benchmarks/comparison.md`](../benchmarks/comparison.md) — Rigorous memory RSS, binary size, and startup time measurements.
- **Visual Evidence:** [`docs/screenshot-gallery.md`](../screenshot-gallery.md) — The single generated cross-platform screenshot gallery verifying visual parity across Windows, Linux, and macOS.
- **Claim Verification:** [`docs/quality/claim-evidence-ledger.md`](../quality/claim-evidence-ledger.md) — Machine-validated mapping of all public capability and support claims to reproducible code and test artifacts.
- **Documentation Index:** [`docs/README.md`](../README.md) — Master documentation index and repository navigation hub.
