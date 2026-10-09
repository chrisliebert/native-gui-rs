# Competitive Marketing Research & Product Improvement Plan

- **ID:** BIZ-002
- **Status:** Session deliverable (research + planning)
- **Date:** 2026-10-02
- **Companion docs:** [`README.md`](README.md), [`monetization-market-research.md`](monetization-market-research.md), [`business-plan-deck.md`](business-plan-deck.md), [`customer-validation-study.md`](customer-validation-study.md), [`marketing-launch-kit.md`](marketing-launch-kit.md)
- **Scope:** Refresh the competitive picture, audit the current positioning against the *actual* repo state, and produce a prioritized product + marketing improvement plan.

> This document is deliberately grounded in the codebase as of 2026-10-02. Where the commercial story and the shipped product disagree, the disagreement is called out — that is the point of the session.

---

## 1. Executive summary

The strategic wedge is real and defensible: **genuine OS controls + a headless test backend + MIT license** is a position no Rust GUI framework occupies. The customer-validation study confirms acute, unserved demand and a clear willingness to pay.

But the session surfaced **three gaps between the commercial story and the product that are actively suppressing adoption and conversion**, and they are fixable without new architecture:

1. **Branding split (adoption blocker).** The published crate is [`native-gui`](../../Cargo.toml) v1.0.0, but the DX-008 starter template, the marketing launch kit, and the webview-tax page all still point users at the deprecated `native-gui` name. A first-time user following the "first-run success" path is steered to the wrong crate.
2. **The anchor product is not built.** The two controls that drive ~90% of enterprise willingness-to-pay — `DataGrid` (5.0/5.0) and `PropertyGrid` (4.7/5.0) — are **empty feature placeholders** in [`Cargo.toml`](../../Cargo.toml). The commercial deck sells them as the Enterprise anchor; the code does not yet ship them.
3. **macOS status was inconsistent across surfaces at audit time.** B-676 reconciled the README to shipped Cocoa core status. The current gallery is 56/61, with two Vulkan cells unsupported and three captures pending (B-696); the testing matrix is the current evidence source. macOS remains an adoption question in the validation study, so public status and capability boundaries must stay aligned.
	- Reconciles public macOS status with the shipped core; refreshes older evidence totals to the current 56/61 gallery count (B-676, B-696).

The plan below sequences fixes in the order that maximizes adoption and conversion per unit of effort: **trust/branding → first-run DX → anchor controls → macOS proof → enterprise packaging.**

---

## 2. Competitive landscape (2026-10 refresh)

### 2.1 The field

| Framework | Rendering | Native OS controls? | Headless/CI backend | License | Primary weakness vs. native-gui |
|:---|:---|:---|:---|:---|:---|
| **native-gui** | Native OS controls (Win32 / GTK4 / Cocoa) | ✅ yes — wraps real `HWND`/`GtkWidget`/`NSView` | ✅ built-in `Mock` | MIT | Anchor controls (DataGrid/PropertyGrid) not yet shipped |
| **Slint** | Native *or* software renderer | ⚠ native renderer exists, but custom-drawn | ⚠ via test harness | Tri-license (GPLv3 / Ambassador / Commercial) | Forces `.slint` DSL; commercial license for proprietary desktop; no headless test backend |
| **Tauri** | Webview (system browser) | ❌ no — web UI | ❌ needs a browser | MIT (core) | The Webview Tax; IPC serialization; not native controls |
| **egui** | Immediate-mode GPU | ❌ no | ⚠ via egui | MIT | Non-native; egui's own README: *"If you want a GUI that looks native, egui is not for you."* |
| **iced** | Custom GPU renderer | ❌ no | ⚠ via test harness | MIT | Custom-rendered; no native a11y tree |
| **Qt** | Native (C++) | ✅ yes | ⚠ | Commercial / LGPL | C++ memory safety; $3,950+/dev/yr; MOC complexity |
| **Component suites** (DevExpress, Infragistics, Syncfusion, Progress) | Native (C#/.NET, C++) | ✅ yes | ⚠ | Commercial | **Zero Rust support** — an open runway |

### 2.2 The defensible wedge (sharpened)

The prior positioning leaned on "native vs. webview." That is necessary but **not sufficient**, because Slint also renders natively. The defensible, hard-to-copy wedge is the *intersection* of four properties that no single competitor holds:

1. **Wraps real OS controls** (not a native *renderer* — the OS owns the pixels, the a11y tree, IME, and theming). This is the "Uncanny Valley" escape.
2. **A first-class headless `Mock` backend** for deterministic UI-flow tests in CI without a display server. This is the single most-praised differentiator in the validation study (Org-I: *"the headless Mock backend alone makes this worth $50k/year"*).
3. **MIT core, free forever** — no tri-license, no Ambassador attribution, no per-seat gate on the base widgets.
4. **Zero IPC, zero GPU pipeline** — the UI *is* the backend; `ui.set_text()` is a direct FFI call, not a JSON bridge.

**Marketing implication:** lead with the *intersection*, not any single axis. The one-liner should be:

> **native-gui is the only Rust GUI that wraps real OS controls, ships a headless test backend, and is MIT-licensed — so your UI is native, testable in CI, and free to ship.**

### 2.3 Where the wedge is under-marketed today

- The headless `Mock` backend is the strongest enterprise differentiator but is buried in the README's "Why Native GUI?" list. It deserves its own section and a dedicated deep-dive (the launch kit already plans one — ship it).
- The "zero IPC / UI-is-the-backend" claim is the cleanest technical differentiator vs. Tauri/Electron and is currently only in [`the-webview-tax.md`](../audits/the-webview-tax.md). It should be promoted into the README comparison table.
- The "no Rust component vendor exists" gap (DataGrid/PropertyGrid/StyledText) is the biggest *revenue* opportunity and is currently only implied. It should be a named, dated commitment (see §4).

---

## 3. Positioning audit (repo state vs. public story)

### 3.1 Branding split — **adoption blocker (P0)**

The crate was rebranded to `native-gui` v1.0.0, with a deprecated shim left for migration. But the public surfaces are inconsistent:

| Surface | References | Status |
|:---|:---|:---|
| [`Cargo.toml`](../../Cargo.toml) | `name = "native-gui"`, `version = "1.0.0"` | ✅ correct |
| [`README.md`](../../README.md) | `cargo add native-gui` | ✅ correct |
| [`crates/native_gui_shim/src/lib.rs`](../../crates/native_gui_shim/src/lib.rs) | `#[deprecated]` re-export of `native-gui` | ✅ correct (migration path) |
| [`starter-template/Cargo.toml`](../../starter-template/Cargo.toml) | `native-gui = { version = "0.1" }` | ❌ **wrong crate + wrong version** |
| [`starter-template/src/main.rs`](../../starter-template/src/main.rs) | `use native_gui::prelude::*;` | ❌ **deprecated name** |
| [`marketing-launch-kit.md`](marketing-launch-kit.md) | `cargo add native-gui` | ❌ **deprecated name** |
| [`the-webview-tax.md`](../audits/the-webview-tax.md) | `cargo add native-gui` | ❌ **deprecated name** |

**Why this matters:** the DX-008 starter template is the literal "first-run success" KPI (≥80% README→`mock_demo`). A new user who copies the template gets a dependency on the deprecated `native-gui` shim at version `0.1`, which does not match the published `native-gui` `1.0.0`. This is a trust and correctness failure at the exact moment of first contact.

**Fix (small, high-leverage):**
- Point [`starter-template/Cargo.toml`](../../starter-template/Cargo.toml) at `native-gui = { version = "1.0", default-features = false }` and update the feature re-exports to `native-gui/...`.
- Change [`starter-template/src/main.rs`](../../starter-template/src/main.rs) to `use native_gui::prelude::*;`.
- Replace every `cargo add native-gui` in [`marketing-launch-kit.md`](marketing-launch-kit.md) and [`the-webview-tax.md`](../audits/the-webview-tax.md) with `cargo add native-gui`.
- Add a one-line "`native-gui`" note in the README so search traffic on the old name still lands correctly.

### 3.2 macOS status inconsistency — **trust issue (P1)**

- [`product-improvements-roadmap.md`](../roadmaps/product-improvements-roadmap.md) marks **M1 Cocoa core: Shipped** (B-632, B-645).
- The earlier 378-test/56-example total was a dated snapshot. Current matrix evidence records 56/61 screenshot examples, with two unsupported Vulkan cells and three captures pending (B-696).
- The README's shipped-core wording and current gallery count follow the same matrix evidence.

macOS is the **#1 objection** in the validation study (§8.2: *"macOS support must be first-class"*). An inconsistent public status undermines the exact claim enterprise buyers are testing. The README should reflect the shipped state (with the honest caveat that `VulkanCanvas`/Metal bridging is still pending under CAP-026), and the two documents should cite the same evidence.

### 3.3 Anchor controls sold but not shipped — **conversion risk (P0 for revenue)**

The commercial deck and validation study make `DataGrid` + `PropertyGrid` the Enterprise anchor (90% of WTP). In the code:

- [`Cargo.toml`](../../Cargo.toml) declares `property-grid = []`, `styled-text = []`, `webview = []` as **empty placeholders** — "placeholders until their substrate rows land."
- `DataGrid` exists as a shared widget kind (see the README widget table and `gui_widget_data_grid`), but the *enterprise-grade* virtualized/frozen-column/inline-edit tier that Org-A/Org-C/Org-G asked for is not the shipped surface.

**Implication:** the Enterprise tier ($1,999/dev/yr) is currently selling a capability that is not yet delivered. That is fine as a *roadmap commitment* — but it must be (a) dated, (b) gated on a real acceptance criterion, and (c) not presented as available today. The business deck already says "Pro and Enterprise only after their included capabilities pass release gates" — keep that discipline and make the gate explicit.

### 3.4 First-run "aha" tension — **DX (P1)**

Default features are empty ([`Cargo.toml`](../../Cargo.toml)), so `cargo run` on the starter template builds headlessly on `Mock` and exits ([`starter-template/src/main.rs`](../../starter-template/src/main.rs)). This is a *defensible* design (portable, CI-friendly) and the headless path is a feature, not a bug. But the "wow" moment — a real native window — requires the user to know to add `--features windows-backend`/`gtk-backend`/`cocoa-backend`.

**Recommendation (no architecture change):**
- Make the README quick-start show the *native* command first (the "aha"), with the headless `cargo run` as the "no display? this still works" line.
- Add a `cargo-generate` one-liner to the README so the starter template is one command, not a copy-paste.
- Keep the headless fallback — it is a differentiator — but frame it as "works everywhere, including CI," not as the default experience.

---

## 4. Product improvement plan (prioritized)

Prioritization rule: **adoption and conversion per unit of effort**, weighted by the WTP evidence in [`customer-validation-study.md`](customer-validation-study.md). P0 = do now; P1 = next sprint; P2 = this quarter.

### P0 — Unblock adoption and trust (this week)

| # | Action | Why | Evidence / owner |
|:---|:---|:---|:---|
| P0-1 | Fix the branding split: point the starter template + marketing + webview-tax page at `native-gui` `1.0` | First-contact correctness; the "first-run success" KPI currently routes to the deprecated crate | [`starter-template/Cargo.toml`](../../starter-template/Cargo.toml), [`marketing-launch-kit.md`](marketing-launch-kit.md) |
| P0-2 | Reconcile macOS status: README ↔ roadmap, cite B-632/B-645, keep the honest CAP-026 caveat | #1 enterprise objection; inconsistent status erodes trust | [`README.md`](../../README.md), [`product-improvements-roadmap.md`](../roadmaps/product-improvements-roadmap.md) |
| P0-3 | Publish a dated, gated commitment for `DataGrid`/`PropertyGrid` (the Enterprise anchor) with an explicit acceptance criterion | The revenue anchor must be a *dated commitment*, not an implied availability | [`Cargo.toml`](../../Cargo.toml), [`business-plan-deck.md`](business-plan-deck.md) |

### P1 — Convert the wedge into a story (next sprint)

| # | Action | Why |
|:---|:---|:---|
| P1-1 | Promote the headless `Mock` backend to a first-class README section + a dedicated deep-dive post | Most-praised differentiator (Org-I); currently buried |
| P1-2 | Promote "zero IPC / UI-is-the-backend" into the README comparison table | Cleanest technical differentiator vs. Tauri/Electron |
| P1-3 | Reorder the README quick-start: native "aha" first, headless as the portability proof | First-run "wow" without sacrificing the CI story |
| P1-4 | Add a `cargo-generate` one-liner for the starter template | Reduces first-run friction to one command |
| P1-5 | Ship the "no Rust component vendor exists" page (DataGrid/PropertyGrid/StyledText gap) as a named, dated commitment | The biggest revenue opportunity is currently only implied |

### P2 — Deliver the anchor and enterprise packaging (this quarter)

| # | Action | Why |
|:---|:---|:---|
| P2-1 | Land the enterprise `DataGrid` tier (virtualization, frozen columns, inline edit, sub-ms cell updates) behind the `property-grid`/advanced-controls feature | 5.0/5.0 criticality; the Enterprise anchor |
| P2-2 | Land `PropertyGrid` (hierarchical grouping, typed editors, validation/veto, dirty tracking) | 4.7/5.0 criticality; robotics/medical/SCADA |
| P2-3 | Package the zero-telemetry + offline-license + source-escrow story as a compliance artifact | Absolute non-negotiable gate for air-gapped/SCIF/HIPAA buyers (Org-E/G/H/I) |
| P2-4 | Stand up the WYSIWYG editor as the *first internal adopter* of PropertyGrid | De-risks the anchor by dogfooding it (already in the deck's risk table) |

### Sequencing rationale

P0 removes the things that *actively suppress* adoption (wrong crate, inconsistent status, unsold-but-unbuilt anchor). P1 turns the already-true differentiators into a story that converts. P2 delivers the revenue anchor. Doing P2 before P0/P1 would spend the most effort on the least-adopted surface while the front door is still mislabeled.

---

## 5. Marketing & positioning recommendations

1. **Lead with the intersection, not a single axis.** "Native + headless-testable + MIT + zero-IPC" is the moat. No single competitor holds all four.
2. **Make the headless `Mock` backend a headline feature.** It is the most-praised differentiator and the cleanest CI story. It is currently under-marketed.
3. **Compete on specificity, not breadth.** The deck already says "compete on specificity: benchmarks + comparison page." Ship the reproducible benchmark vs. egui/iced/Tauri/Electron and the webview-tax calculator as lead-gen assets.
4. **Name the open runway.** "Zero commercial component vendors serve Rust" is a strong, true, and currently under-used claim. Turn it into a dated commitment for DataGrid/PropertyGrid/StyledText.
5. **Keep the MIT core sacred.** It is the adoption wedge and the reason the Community tier gets 100% approval. Do not let the commercial tiers blur the "free forever" core.
6. **Be honest about macOS.** Accurate, consistent, evidence-cited status is more persuasive than an overclaim — especially given it is the #1 objection.

---

## 6. Concrete action items (file-level)

- [ ] [`starter-template/Cargo.toml`](../../starter-template/Cargo.toml) (tracked via B-674) — depend on `native-gui = { version = "1.0", default-features = false }`; re-export `native-gui/...` features.
- [ ] [`starter-template/src/main.rs`](../../starter-template/src/main.rs) (tracked via B-674) — `use native_gui::prelude::*;`.
- [ ] [`marketing-launch-kit.md`](marketing-launch-kit.md) (tracked via B-675) — `cargo add native-gui` (all occurrences).
- [ ] [`the-webview-tax.md`](../audits/the-webview-tax.md) (tracked via B-675) — `cargo add native-gui`.
- [ ] [`README.md`](../../README.md) (tracked via B-676) — reconcile macOS status with [`product-improvements-roadmap.md`](../roadmaps/product-improvements-roadmap.md); cite B-632/B-645; keep CAP-026 caveat.
- [ ] [`README.md`](../../README.md) (tracked via B-676) — add "`native-gui`" note; reorder quick-start (native first); add `cargo-generate` one-liner.
- [ ] [`business-plan-deck.md`](business-plan-deck.md) (tracked via B-675) — make the DataGrid/PropertyGrid Enterprise gate explicit and dated.
- [ ] [`Cargo.toml`](../../Cargo.toml) — keep `property-grid`/`styled-text`/`webview` placeholders until the substrate rows land; do not advertise as available.
- [x] [`docs/business/README.md`](README.md) (tracked via B-677) — author comprehensive business & monetization index hub linking all 5 business suite documents.
- [x] [`docs/business/competitive-marketing-research-2026-10.md`](competitive-marketing-research-2026-10.md) (tracked via B-677) — formalize BIZ-002 deliverable into git tracking with verified cross-references.

---

## 7. What this session did *not* change

- No architecture changes. The wedge is sound; the gaps are in *trust, DX, and delivery sequencing*, not design.
- No pricing changes. The four-tier model and WTP evidence remain valid; the plan only makes the *gates* explicit.
