---
name: technical-review
description: 'Conduct an adversarial technical review and architecture audit using multi-discipline engineering review lenses to stress-test native-gui architecture, cross-platform parity, layout invariants, and documentation; cross-examine technical claims; and file structured remediation items in $NATIVE_GUI_PLANNING_DIR/backlog.md.'
argument-hint: '[scope or milestone, e.g. "Wave 5 Cocoa audit", "milestone-15 layout", "book monograph"]'
---

# Technical Review & Architecture Audit Skill

Conducts an in-depth, adversarial technical review of `native-gui` architecture, runtime systems, layout calculus, and documentation. This skill uses distinct engineering review lenses (without academic degrees or PhD framing) to interrogate technical claims, isolate empirical anomalies, formalize invariants, and translate critique into actionable, verified backlog items.

---

## Multi-Discipline Engineering Review Notice

> [!IMPORTANT]
> **Adversarial Engineering Review Notice:**
> The specialist review lenses used in this workflow (Systems & OS Runtimes, Concurrency & Formal Invariants, HCI & Accessibility, and Native Platform Engineering) are **structured AI engineering review perspectives**.
>
> - **Engineering Framing:** Critique is organized by technical domain rather than academic titles or degrees.
> - **Purpose:** Subject systems software to adversarial multi-disciplinary critique, eliminate optimism or marketing bias, stress-test invariant proofs against reproducible evidence, and systematically derive prioritized remediation items for `$NATIVE_GUI_PLANNING_DIR/backlog.md`.

---

## Purpose & Architectural Value

Why structure engineering critique as a multi-discipline adversarial technical review?
1. **Adversarial Falsification:** Ordinary code reviews often suffer from optimism bias. An adversarial technical review enforces a strict falsification standard: every capability claim must define its own falsification boundary and provide reproducible empirical evidence.
2. **Multi-Disciplinary Tension:** Desktop GUI architecture sits at the intersection of four divergent engineering disciplines:
   - *Systems Architecture & OS Runtimes:* Event loops, native handle lifetimes (`HWND`, `NSView`, `GtkWidget`), thread affinity, ABI boundaries.
   - *Concurrency, Formal Methods & Invariants:* Bisimulation relations, layout invariant calculus, bounded backpressure, affine ownership models (`!Send Ui`, `MainThreadMarker`).
   - *HCI, Typography & Accessibility:* Subpixel rendering, native typographic metrics, accessibility trees (MSAA/IAccessible/UIA, NSAccessibility, AT-SPI), platform affordances.
   - *Native Platform Engineering:* Compound control assembly, window frame management, direct GPU/Vulkan/Metal isolation.
3. **Structured Backlog Remediation:** Critique is only useful if it results in verifiable engineering work. Every panel finding must map to an explicit work order and a new or updated row in `$NATIVE_GUI_PLANNING_DIR/backlog.md`.

---

## Review Panel Perspectives

When running a technical review session, evaluate the codebase from each of the following four engineering lenses:

| Review Lens | Core Audit Focus | Typical Probing Angle |
|---|---|---|
| **Systems Architecture & OS Runtimes (Lead)** | Message pumps, native event loops, coordinate space conversion, layout engine interaction | "Why are child coordinates collapsing in nested containers? How does your layout engine avoid clobbering secondary modal roots?" |
| **Concurrency, Formal Methods & Invariants** | Algebraic mappings, observational bisimulation, thread affinity, queue backpressure | "If `MockBackend` executes synchronously in-memory, how do you verify observational equivalence with asynchronous native windowing messages?" |
| **HCI, Typography & Accessibility** | Platform HIG compliance, font metrics, subpixel anti-aliasing, native affordances, keyboard/IME navigation | "Why does `LinkLabel` render as flat gray text without underline or pointer cursor? Where is your SF Symbols fallback on macOS?" |
| **Native Platform Specialist** | AppKit/Win32/GTK/Web/TUI control lifecycles, compound controls, scroll enclosures, GPU bridges | "Why is an `NSTextView` vanishing inside an `NSScrollView`? What is the `clipView.bounds` synchronization mechanism?" |

---

## Step-by-Step Technical Review & Remediation Workflow

```mermaid
flowchart TD
    A["1. Define Scope & Claims Under Review"] --> B["2. Gather Empirical Matrix (L0-L4)"]
    B --> C["3. Synthesize Defect Taxonomy"]
    C --> D["4. Adversarial Cross-Examination (Review Panel)"]
    D --> E["5. Invariant Formalization & Analysis"]
    E --> F["6. Formulate Work Orders & File Backlog Rows"]
    F --> G["7. Validate Backlog Hygiene & Archive Record"]
```

### Step 1: Define Scope & Claims Under Review
- Identify the subsystem, milestone, or document set under review (e.g. "Milestone 15 Multi-Root Layout & Wave 5 Cocoa Visual Defects").
- State the concrete engineering claims being evaluated (e.g., zero-cost native convergence, lossless actor backpressure, layout geometry invariance).

### Step 2: Gather Empirical Evidence (L0–L4 Matrix)
Never conduct an audit purely from assumptions or code reading alone. Gather empirical ground truth:
1. **L0/L1:** `cargo check --all-targets`, `cargo test --lib` (verify unit test counts and pass rates).
2. **L2:** `cargo test --tests` (verify functional scenarios and layout regression suites like `apps/native-gui-examples/tests/dialog_layout_regression.rs`).
3. **L3:** Native platform test passes (`cargo test --features <backend> --lib`).
4. **L4 / Visual Assets:** Run `python scripts/update_screenshot_gallery.py --verify` and review stored PNGs across `docs/screenshots/<platform>/`. Conduct side-by-side cross-platform visual comparisons (Win32 vs GTK4 vs Cocoa vs Web vs TUI). Apply the discriminator from `screenshot-review`:
   - Distinguish **True Platform Differences** (native HIG button styling, system font metrics, window decorations, native control affordances) from **Layout Glitches / Parity Bugs** (clipped text descenders, crushed 0px heights, dead zones, unpainted gutters, missing child widgets).

### Step 3: Synthesize the Defect Taxonomy
Group discovered defects into a structured taxonomy:
- *Container Frame Degeneracy & Layout Glitches:* Nested containers, coordinate flipping (`isFlipped`), subview recursion, unpainted gutters, and cross-platform geometry collapses.
- *Complex Control Realization:* Compound controls (e.g. SpinBox stepper + text field), scroll enclosures (`NSScrollView` `documentView` sizing), layer-backing (`wantsLayer`).
- *Visual Affordance & Asset Pipeline Gaps:* Missing link styling, corrupt/blank screenshot captures, missing vector icons, checkbox/radio dot rendering failures.
- *Cross-Platform Visual Disparity:* Divergences between platform captures that cannot be justified by native HIG conventions (e.g., clipped label descenders on Cocoa while Win32 renders full bounds, keypad column truncation on GTK).
- *Hardware Isolation:* GPU surface bridges (Vulkan, Metal, DirectComposition).

### Step 4: Adversarial Cross-Examination
Construct realistic, probing technical Q&A between the working implementation and each of the four engineering review lenses:
- Have each lens press on an unproven assumption, empirical visual bug, cross-platform visual disparity, or concurrency edge case.
- Require both the **root cause mechanism** and the **architectural/mathematical justification** (backed by exact file paths, line ranges, test results, or screenshot evidence).
- Interrogate whether visual differences are genuine platform affordances or unhandled layout engine regressions.

### Step 5: Invariant Formalization & Analysis
Express architectural guarantees and reflow invariants cleanly (using LaTeX/KaTeX where mathematical notation clarifies bounds):
- Algebraic mappings: $\Phi_T : G \longrightarrow H_T$.
- Multi-root dynamic propagation: $R \subseteq V_{\text{Windows}}, \forall r \in R : \Delta_{\text{Resize}}(r, w, h) \Longrightarrow \operatorname{ComputeLayout}(r, w, h)$.
- Non-overlap guarantees: $\operatorname{Box}(L_{\text{message}}) \cap \operatorname{Box}(B_{\text{Cancel}}) = \emptyset$.
- Empirical claim ledger falsifiability rule:
  $$ \operatorname{Supported}(f) \iff (\operatorname{Level}(f) \ge \text{L2}) \land (\operatorname{DefectCount}(f) = 0) \land (\operatorname{HostTested}(f) = \text{True}) $$

### Step 6: Formulate Work Orders & File Backlog Rows
Translate every finding into a concrete remediation plan:
1. **Prioritize Phases:**
   - Phase 1: Layout & Recursive Propagation (P1)
   - Phase 2: Composite Controls & Enclosures (P1)
   - Phase 3: Affordances, Cross-Platform Visual Parity & Asset Resilience (P1/P2)
   - Phase 4: Formal Safety, Docs & Claim Ledger Synchronization (P2)
2. **Construct Detailed Work Orders:**
   - Specify target files (`crates/native-gui-*/src/...`, `apps/native-gui-examples/examples/...`, `crates/native-gui/tests/...`).
   - Specify concrete code actions (e.g. override `isFlipped`, recurse `apply_frame`, set `clipView.bounds`, adjust intrinsic height for font descenders).
   - Reference exact screenshot paths for evidence and peer comparison.
   - Define unambiguous, measurable success criteria.
3. **File Rows in `$NATIVE_GUI_PLANNING_DIR/backlog.md`:**
   - Follow the 8-cell table format strictly:
     `| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes / Result |`
   - Assign next available sequential backlog IDs (the `B-` prefix plus the next free numbers) and set `Source: technical-review <YYYY-MM-DD>`.

### Step 7: Validate Backlog Hygiene & Archive the Record
1. Run backlog validation:
   ```bash
   python scripts/check_backlog.py --fix
   ```
2. Run UTF-8 mojibake guard:
   ```bash
   python scripts/check_mojibake.py
   ```
3. Save the review record in the planning folder as `$NATIVE_GUI_PLANNING_DIR/defense/technical-review-<YYYY-MM-DD>.md` (or `$NATIVE_GUI_PLANNING_DIR/defense/technical-review-reexamination-<YYYY-MM-DD>.md` for follow-up re-examinations). Review records no longer live in this repository.
4. Ensure the **Adversarial Engineering Review Notice** is displayed prominently at the top of the new document.
5. Index the new review document in `native-gui-docs/defense/README.md`.

---

## Technical Review Record Template

When writing a new technical review document, adhere to this standard template:

```markdown
# Technical Review & Architecture Audit

> [!NOTE]
> **Adversarial Engineering Review Notice:** The specialist review lenses in this document (Systems & OS Runtimes, Concurrency & Formal Invariants, HCI & Accessibility, and Native Platform Engineering) are synthetic multi-perspective AI engineering review roles used to stress-test architecture and verification claims without optimism bias.

## Scope: *<Review Title>*

- **Subject:** The `Native GUI` (`native-gui`) Core Architecture & Runtime Systems
- **Review Date:** <YYYY-MM-DD>
- **Context:** <Context, commit/wave, and background of the review>

---

## Review Panel Composition

| Role | Engineering Lens | Primary Domain of Audit |
|---|---|---|
| **Lead Reviewer** | **Systems Architecture & OS Runtimes** | OS message pumps, layout calculus, coordinate conversions |
| **Reviewer** | **Concurrency, Formal Methods & Invariants** | Algebraic mappings, observational bisimulation, thread safety |
| **Reviewer** | **HCI, Typography & Accessibility** | Platform affordances, font metrics, accessibility trees |
| **Reviewer** | **Native Platform Specialist** | Native control realization, AppKit/Win32/GTK/Web/TUI lifecycles, GPU isolation |

---

# Part I: Architecture & Claims Under Review
<!-- Scope, baseline matrix, invariants, empirical taxonomy -->

# Part II: Critical Vulnerabilities & Strategic Priorities
<!-- Detailed defect taxonomy based on L0-L4 matrix, visual gallery audit, and code inspection -->

# Part III: Multi-Perspective Cross-Examination & Engineering Analysis
<!-- Probing inquiries from each engineering lens with evidence-backed technical analysis -->

# Part IV: Post-Review Remediation Plan
<!-- Phased execution schedule, detailed work orders with file targets, and verdict -->
```
