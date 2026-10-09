---
marp: true
theme: default
paginate: true
---

# Native GUI (formerly nrg)
## Business Plan, Revenue Projections & Unit Economics

**One API. Real OS widgets. A test backend that runs anywhere.**

*Prepared 2026-09-15 · Refreshed 2026-10-02 (BIZ-002) · Directional estimates from public benchmarks and market research; not audited forecasts.*

> **Current founder-led services model:** Use the
> [Native GUI Assurance operating plan](native-gui-assurance-business-plan.md) and
> [offer boundaries](native-gui-assurance.md), owned by Chris Liebert
> ([Official GitHub Issue Tracker](https://github.com/chrisliebert/native-gui-rs/issues)).
> The software tiers, prices, and forecasts in this older deck are planning,
> not approved Assurance terms. Existing public MIT code is not paywalled.
> [Voluntary donations](donations-and-sponsorship.md) do not purchase services.

---

# Business model snapshot

- **MIT core** — Win32, GTK4, and Mock form the adoption and CI wedge.
- **Subscriptions** — Pro and Enterprise add supported platform and productivity capabilities as they reach their own release gates.
- **Premium components** — Enterprise DataGrid and PropertyGrid are planned commercial commitments (delivery gated in Q4 2026); StyledText is separately gated; WebView remains optional embedded content, never the application shell.
- **Services and sponsorship** — migration work, support, and consortium-funded milestones finance validated demand.
- **Long-horizon investments** — cloud, compliance, and visual tooling remain conditional on capacity and adopter evidence.

The wedge no competitor occupies:
*egui's README: "If you want a GUI that looks native, egui is not for you."*

---

# Pricing ladder

| Tier | Price | Includes |
|---|---|---|
| Community | Free (MIT) | Win32 + GTK4 + Mock, portable core widgets |
| Pro | $49/dev/mo ($499/yr) | Released macOS, theming, async, and accessibility |
| Enterprise | $199/dev/mo ($1,999/yr) | Planned advanced controls (Enterprise DataGrid & PropertyGrid gated Q4 2026), builder capabilities, support SLA |
| Consortium Sponsor | $50K+/yr | + Dedicated engineering time, roadmap steering, custom provider integrations |

**Planning ARPU:** $1,200 / developer / year for the venture-backed base case.
This is a planning assumption, not a price commitment; it requires customer-validation evidence.

Services: migrations $15–50K · sponsored milestones $25–100K.

---

# Enterprise anchor delivery gates (BIZ-002)

DataGrid (5.0/5.0 WTP) and PropertyGrid (4.7/5.0 WTP) drive ~90% of enterprise willingness-to-pay. Per BIZ-002 findings, these are **planned Q4 2026 commitments**, not marketed as shipped:

- **Enterprise DataGrid (Target Gate: Q4 2026)**
  - *Current baseline:* Core `WidgetKind::DataGrid` provides base tabular display.
  - *Gate acceptance criteria:* Virtualized scrolling (100k+ rows @ 60 FPS), frozen columns/headers, in-place typed cell editors, and sub-millisecond cell update throughput.
- **PropertyGrid (Target Gate: Q4 2026)**
  - *Current baseline:* Feature placeholder (`property-grid = []`) in `Cargo.toml`.
  - *Gate acceptance criteria:* Hierarchical property grouping, typed in-place editors (string, numeric, enum, color, file-path), validation/veto semantics, dirty-state tracking; dogfooded in WYSIWYG builder.
- **Commercial availability policy:**
  - Enterprise tier ($1,999/dev/yr) activates only upon passing these release gates; early access available to Design Partners and Consortium Sponsors.

---

# Five revenue pillars

| Stream | Type | Margin | Notes |
|---|---|---|---|
| Tiered subscriptions | Recurring | 90–95% | Pro and Enterprise only after their included capabilities pass release gates |
| Premium components | Recurring | 90–95% | Enterprise DataGrid & PropertyGrid committed for Q4 2026 release gate; StyledText demand validated before commitment |
| Infrastructure cloud | Recurring | 80–90% | Signing, update, and diagnostic services require explicit privacy review |
| Compliance packs | Project/recurring | 70–85% | Medical, accessibility, and government evidence is product-specific |
| Visual tooling and services | Mixed | 60–90% | Builder, migration consulting, support, and consortium sponsorship |

Target mix by Year 3: **60% subscriptions / 25% sponsorships / 15% services**.

---

# Projection assumptions

| Assumption | Value |
|---|---|
| Blended ARPU | $1,200/dev/yr |
| Blended annual churn | ~15–25% (enterprise stickiness) |
| CAC (content-led + enterprise sales) | $500–1,500/seat |
| Gross margin (software) | 90% |
| Opex (7-8 FTEs) | ~$1.2M/yr Y1 → $1.8M/yr Y3 |
| Gate | Seed funding plus capacity/owner gates before Advanced Controls scaling |

---

# Seat ramp (3 scenarios)

| Scenario | Y1 seats | Y2 seats | Y3 seats |
|---|---|---|---|
| 🟠 Conservative | 100 | 400 | 1,000 |
| 🟢 Base | 200 | 800 | 2,500 |
| 🔵 Upside | 400 | 1,500 | 5,000 |

SOM from market research: **2,500–10,000 paid seats within 36 months.**

---

# ARR projections

| Scenario | Y1 ARR | Y2 ARR | Y3 ARR |
|---|---|---|---|
| Conservative | $120K | $480K | $1.2M |
| **Base** | **$240K** | **$960K** | **$3.0M** |
| Upside | $480K | $1.8M | $6.0M |

---

# Total revenue (ARR, services, and sponsorships)

| Scenario | Y1 | Y2 | Y3 | 3-yr cumulative |
|---|---|---|---|---|
| Conservative | $220K | $630K | $1.4M | ~$2.25M |
| **Base** | **$440K** | **$1.3M** | **$3.5M** | **~$5.24M** |
| Upside | $780K | $2.3M | $6.8M | ~$9.88M |

Services & Sponsorships: +$200K/$340K/$500K per year in base case.

---

# Cost structure (7+ FTE Scale)

```mermaid
xychart-beta
  title "ARR by scenario ($K/yr)"
  x-axis ["M0","M6","M12","M18","M24","M30","M36"]
  y-axis "ARR $K" 0 --> 3000
  line "Base" [0, 40, 240, 560, 960, 1800, 3000]
  line "Conservative" [0, 20, 120, 280, 480, 800, 1200]
  line "Upside" [0, 80, 480, 1000, 1800, 3000, 6000]
```

*(If mermaid doesn't render in your viewer, the tables on the previous slides are the source of truth.)*

---

| Line | Y1 | Y3 |
|---|---|---|
| Engineering (7 FTEs) | $1.05M | $1.4M |
| Cloud/CI/Mac hardware + hosting | $10K | $30K |
| Tools & subscriptions | $15K | $35K |
| Marketing & DevRel | $50K | $200K |
| Legal, HR & Ops | $75K | $135K |
| **Total opex** | **~$1.2M** | **~$1.8M** |

---

# Unit economics & Runway

| Metric | Value | Benchmark |
|---|---|---|
| LTV (Enterprise mix, ~36 mo) | ~$3,600 | — |
| CAC | ~$500–1,500 | — |
| **LTV : CAC** | **~3–7 : 1** | Healthy: >3 |
| CAC payback | ~6–15 months | Healthy: <15 |
| Gross margin (software) | 90% | — |
| NRR target | 110–130% | Dev-tool norm |

---
**Runway Requirements:**
- Total burn before breakeven: ~$1.5M - $2M in base case.
- **Target Seed Round: $3M - $4M** (provides 30-36 months runway).
- Breakeven expected around Month 24-28.

# Funding and runway

- Base-case pre-breakeven burn: **~$1.5M–$2M**.
- Target seed: **$3M–$4M**, intended to fund 30–36 months of execution.
- Breakeven is a planning range around months **24–28**, conditional on capacity, sponsorship, and paid conversion gates.

---

# Milestone-driven plan

```mermaid
flowchart LR
  A["M0–3: M1 macOS + async"] --> B["M4–6: beta, 3 design partners"]
  B --> C["M7–9: launch Pro, breakeven"]
  C --> D["M10–12: Enterprise + consulting"]
  D --> E["Y2–3: scale seats, sponsored milestones"]
  A["Y1: Desktop Parity + Substrates"] --> B["Y2: PropertyGrid Alpha"]
  B --> C["Y3: StyledText GA"]
  C --> D["Y4: WebView Alpha"]
  D --> E["Y5: Advanced Controls GA"]
```

Every paid milestone maps to a roadmap ID (M1, M2–M4, M5–M7, M9). Enterprise anchor controls (DataGrid & PropertyGrid) are explicitly gated for Q4 2026 delivery rather than sold as already shipped.
Five-Year concurrent execution plans ensure Advanced Controls run in parallel without destabilizing Desktop v1.

---

# KPI targets (base case)

| KPI | M6 | M12 | M24 |
| KPI | M12 | M24 | M36 |
|---|---|---|---|
| Paid seats | 0 | 60 | 400 |
| MRR | $0 | $3.5K | $23K |
| Design partners | 3 | 8 | 20 |
| Logo churn (mo) | — | <3% | <3% |
| LTV : CAC | — | ≥7 | ≥7 |
| First-run success (README→`mock_demo`) | ≥80% | ≥80% | ≥80% |
| Paid seats | 200 | 800 | 2,500 |
| MRR | $20K | $80K | $250K |
| Enterprise Sponsors | 3 | 8 | 15 |
| Logo churn (mo) | <2% | <2% | <2% |
| Cross-platform parity % | 100% Core | 100% GTK4 | 100% Win32 |

---

# Risks & mitigations

| Risk | Mitigation |
|---|---|
| macOS gate slips (M1) | Contract a macOS dev; cap scope to 10 example apps |
| No paid conversion | Design partners *before* launch; paid pilots, not free trials |
| Churn (single maintainer) | Public roadmap, sponsored milestones, contractor bench |
| Webview incumbents out-market | Compete on specificity: benchmarks + comparison page |
| Legal exposure | EULA + counsel review before first invoice |
| Capital intensity (7 FTEs required) | Secure $3M+ Seed round early; fallback to delayed 5-year plan |
| WebView security liability | Treat WebView as optional embedded content, not a required shell |
| Webview incumbents out-market | Compete on specificity: real platform controls, zero shell overhead |
| Enterprise adoption stalls | Stand up WYSIWYG editor internally as first PropertyGrid adopter |

---

# Ask

1. ✅ Commit to **open-core + paid premium** (core stays MIT)
2. ✅ Ship **M1 macOS** as the revenue gate
3. ✅ Recruit **3 paid design partners** from the WinForms/WPF migration niche
4. ✅ Launch Pro at month ~9, breakeven at ~15 seats
1. ✅ Commit to **open-core + paid premium/enterprise** (core stays MIT)
2. 🔄 **Raise $3M-$4M Seed round** to fund the capacity required for the 5-year plans.
3. 🔄 Recruit **3 Consortium Sponsors** ($50K+/yr) to co-fund Advanced Controls development.
4. ✅ Execute the multi-agent **Five-Year Concurrent Execution Plan**.

**The market is real (iced 2.67M downloads, Tauri 110k stars).**
**The market is real (Tauri 110k stars, iced 2.67M downloads).**
**The gap is declared (egui's non-goal).**
**The model is proven (Slint sells exactly this).**
**The product vision achieves desktop perfection across Windows, Linux, and macOS.**
