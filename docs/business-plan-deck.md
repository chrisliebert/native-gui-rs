---
marp: true
theme: default
paginate: true
---

# native-gui-rs
## Business Plan, Revenue Projections & Unit Economics

**One API. Real OS widgets. A test backend that runs anywhere.**

*Prepared 2026-09-07 · Estimates are directional, not audited*

---

# Business model snapshot

- **MIT core** — Win32 + GTK4 + Mock (adoption flywheel)
- **Paid premium** — macOS backend, theming, async, bindings, a11y
- **Services** — migration consulting, sponsored milestones
- **Solo, bootstrapped** — capital-light, breakeven at ~15 seats

The wedge no competitor occupies:
*egui's README: "If you want a GUI that looks native, egui is not for you."*

---

# Pricing ladder

| Tier | Price | Includes |
|---|---|---|
| Core | Free (MIT) | Win32 + GTK4 + Mock, 25+ widgets |
| Pro | $49/dev/mo | + macOS (M1), theming (M2/M3), async (M4), a11y (M7) |
| Enterprise | $199/dev/mo | + bindings (M5), l10n (M6), builder (M9), SLA, audit |

**Blended ARPU assumption: $700 / dev / year**
(85% Pro, 15% Enterprise, annual-plan discount applied)

Services: migrations $7.5–25K · sponsored milestones $8–25K

---

# Four revenue streams

| Stream | Type | Margin | Notes |
|---|---|---|---|
| Pro subscriptions | Recurring | ~95% | The core engine |
| Enterprise | Recurring | ~95% | Higher ACV, longer sales |
| Migration consulting | Project | ~70% | Feeds the subscription pipe |
| Sponsored milestones | Project | ~85% | Funds roadmap (M1+) directly |

Target mix by Y3: **75% subscriptions / 25% services**

---

# Projection assumptions

| Assumption | Value |
|---|---|
| Blended ARPU | $700/dev/yr |
| Blended annual churn | ~25–35% (dev-tool norm) |
| CAC (content-led, mostly time) | $100–150/seat |
| Gross margin (software) | 95% |
| Opex (solo bootstrap) | ~$12K/yr Y1 → $45K/yr Y3 |
| Gate | M1 macOS shipped before paid beta |

---

# Seat ramp (3 scenarios)

| Scenario | Y1 seats | Y2 seats | Y3 seats |
|---|---|---|---|
| 🟠 Conservative | 25 | 150 | 300 |
| 🟢 Base | 60 | 400 | 800 |
| 🔵 Upside | 120 | 700 | 1,200 |

SOM from market research: **300–1,000 paid seats within 24 months.**

---

# ARR projections

| Scenario | Y1 ARR | Y2 ARR | Y3 ARR |
|---|---|---|---|
| Conservative | $17.5K | $105K | $210K |
| **Base** | **$42K** | **$280K** | **$560K** |
| Upside | $84K | $490K | $840K |

---

# Total revenue (ARR + services)

| Scenario | Y1 | Y2 | Y3 | 3-yr cumulative |
|---|---|---|---|---|
| Conservative | $32.5K | $130K | $245K | ~$408K |
| **Base** | **$67K** | **$330K** | **$640K** | **~$1.04M** |
| Upside | $119K | $580K | $960K | ~$1.66M |

Services: +$25K/$50K/$80K per year in base case.

---

# ARR trajectory

```mermaid
xychart-beta
  title "ARR by scenario ($K/yr)"
  x-axis ["M0","M6","M12","M18","M24","M30","M36"]
  y-axis "ARR $K" 0 --> 600
  line "Base" [0, 8, 42, 110, 280, 400, 560]
  line "Conservative" [0, 4, 17.5, 50, 105, 150, 210]
  line "Upside" [0, 15, 84, 220, 490, 650, 840]
```

*(If mermaid doesn't render in your viewer, the tables on the previous slides are the source of truth.)*

---

# Cost structure (solo bootstrap)

| Line | Y1 | Y3 |
|---|---|---|
| Cloud/CI + hosting | $1K | $6K |
| Tools & subscriptions | $1K | $3K |
| Marketing (content, ads) | $2K | $12K |
| Legal (EULA, counsel) | $4K | $3K |
| Contractor help (macOS/support) | — | $21K |
| **Total opex** | **~$12K** | **~$45K** |

---

# Unit economics

| Metric | Value | Benchmark |
|---|---|---|
| LTV (Pro, ~20 mo) | ~$1,000 | — |
| CAC | ~$100–150 | — |
| **LTV : CAC** | **~7–10 : 1** | Healthy: >3 |
| CAC payback | ~3–4 months | Healthy: <12 |
| Gross margin (software) | 95% | — |
| NRR target | 90–110% | Dev-tool norm |

---

# Breakeven & runway

- Breakeven at **~15 paid seats** (~$12K ARR covers Y1 opex)
- Base case crosses breakeven **around month 8–10**
- Bootstrap cost to M12: **$10–15K total** — no funding required
- Optional: pre-seed $250K at month 12 *only* to accelerate macOS maintenance and outbound — dilutive but 3× faster

---

# Milestone-driven plan

```mermaid
flowchart LR
  A["M0–3: M1 macOS + async"] --> B["M4–6: beta, 3 design partners"]
  B --> C["M7–9: launch Pro, breakeven"]
  C --> D["M10–12: Enterprise + consulting"]
  D --> E["Y2–3: scale seats, sponsored milestones"]
```

Every paid milestone maps to a roadmap ID (M1, M2–M4, M5–M7, M9).

---

# KPI targets (base case)

| KPI | M6 | M12 | M24 |
|---|---|---|---|
| Paid seats | 0 | 60 | 400 |
| MRR | $0 | $3.5K | $23K |
| Design partners | 3 | 8 | 20 |
| Logo churn (mo) | — | <3% | <3% |
| LTV : CAC | — | ≥7 | ≥7 |
| First-run success (README→`mock_demo`) | ≥80% | ≥80% | ≥80% |

---

# Risks & mitigations

| Risk | Mitigation |
|---|---|
| macOS gate slips (M1) | Contract a macOS dev; cap scope to 10 example apps |
| No paid conversion | Design partners *before* launch; paid pilots, not free trials |
| Churn (single maintainer) | Public roadmap, sponsored milestones, contractor bench |
| Webview incumbents out-market | Compete on specificity: benchmarks + comparison page |
| Legal exposure | EULA + counsel review before first invoice |

---

# Ask

1. ✅ Commit to **open-core + paid premium** (core stays MIT)
2. ✅ Ship **M1 macOS** as the revenue gate
3. ✅ Recruit **3 paid design partners** from the WinForms/WPF migration niche
4. ✅ Launch Pro at month ~9, breakeven at ~15 seats

**The market is real (iced 2.67M downloads, Tauri 110k stars).**
**The gap is declared (egui's non-goal).**
**The model is proven (Slint sells exactly this).**
