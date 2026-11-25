# Doctoral Dissertation Defense Examination: Extended Windowing Capabilities, Modal Loops, and Transient Lifecycle Invariants (CAP-008 / B-1046)

**Date:** 2026-10-07  
**Candidate Architecture:** `Native GUI` Cross-Platform Native GUI Library (Rust)  
**Document Series:** Formal Doctoral Defense Archive (`docs/defense/`)  
**Scope:** Extended Windowing Capabilities, Re-Entrant Modal Loops, Transient Popup Lifecycle, and Observational Bisimulation (CAP-008 / B-1046 / B-573)

---

## ⚠️ Synthetic AI Adversarial Review Notice

> [!IMPORTANT]
> **Synthetic AI Persona Notice:**  
> All academic bodies, examination committees, doctoral degrees, and named professors referenced in this document are **fictional, synthetic AI personas** designed to simulate rigorous academic and systems critique. No real-world academic institutions or individuals are represented. This document serves as an adversarial engineering evaluation and architectural formalization tool.

---

## 1. Executive Summary & Thesis Statement

The candidate system, `Native GUI`, provides a shared, backend-agnostic GUI architecture in Rust compiling down to headless Mock, native Win32, native GTK4, and native Cocoa/AppKit controls. Following the foundational completion of the shared windowing contracts (CAP-008 Phase 1, B-1026) and Mock modal loops, the project now confronts the implementation of **CAP-008 Phase 2 Native Window Support (B-1046)** across Cocoa, Win32, and GTK.

### The Candidate Thesis
> *A unified, cross-platform window management abstraction can support arbitrary nesting of modal loops, transient tool popups, and non-blocking splash screens while preserving affine Rust ownership safety (`!Send Ui`), deterministically bounded event dispatch, and observational bisimulation between headless Mock execution and native OS windowing runtimes.*

### The Board's Adversarial Inquest
The Examination Board convened to stress-test the theoretical and empirical foundations of this thesis. Key tensions evaluated:
1. **Re-Entrant Modal Loops vs. Cooperative Task Queues:** Native modal loops (Win32 `GetMessage` pumps, AppKit `runModalForWindow:`) hijack the thread's call stack. How does `Native GUI` ensure that asynchronous background tasks posted through `UiProxy` do not suffer starvation or out-of-order execution during modal sessions?
2. **Formal Bisimulation Gap:** Does the synchronous in-memory model in `crates/native-gui-mock/tests/modal_loops.rs` bisimulate native asynchronous window manager messages (DWM, AppKit Window Server, Wayland compositors)?
3. **Transient Popup and Sheet Destruction Invariants:** What ensures parent-child window close ordering and prevents dangling native window handles under abnormal termination?

---

## 2. The Synthetic Examination Committee

| Persona | Academic Specialty | Primary Scrutiny Focus |
|---|---|---|
| **Systems & OS Runtimes Reviewer** *(Chair)* | Operating Systems & Native Runtimes | Stack-reentrant modal loops, Win32/Cocoa message pump interaction, cooperative task queues |
| **Concurrency & Formal Invariants Reviewer** | Formal Methods & Concurrency | Observational bisimulation, modal state transition invariants, queue parking preservation |
| **Native Platform Specialist** | Native Platform Architect | AppKit `NSWindow` sheets, Win32 window ownership & disabling, GTK transient-for protocols |
| **HCI & Typography Reviewer** | HCI & Accessible Systems | VoiceOver/Narrator accessibility tree focus trapping, modal keyboard affordances |

---

## 3. Adversarial Cross-Examination

### Round 1: Re-Entrant Message Pumps and Task Queue Starvation
**Systems & OS Runtimes Reviewer:**
"In `crates/native-gui-core/src/async_ui.rs`, background tasks post closures to `UiProxy` which are drained in `Ui::run` or `Ui::wait_event`. However, when a native modal dialog opens on Win32, the OS takes over the thread in an internal modal loop (`DialogBoxParamW` or nested `GetMessage`/`DispatchMessage`). On macOS, `[NSApplication runModalForWindow:]` similarly spins a nested runloop.

If your main thread is trapped inside an AppKit or Win32 native modal loop, your top-level `Ui::run` event pump is suspended on the call stack. How do your asynchronous task queue closures get dispatched? If they are not dispatched, background tasks suffer latency starvation. If you hook native timer callbacks to pump the task queue inside the modal loop, what prevents re-entrant state mutations from clobbering widgets that the modal dialog was meant to isolate?"

**Candidate Rebuttal:**  
"The `Native GUI` architecture separates the *outer event pump* from the *backend modal hook*. Under the CAP-008 contract:
1. On `MockBackend`, modal loops park the outer event queue and drain only modal-scoped events until the terminator signal arrives (`tests/modal_loops.rs::run_modal_loop_dispatches_reentrantly_and_parks_the_outer_queue`).
2. On native backends, modal dialogs must not spin untracked blocking C-level loops that starve the Rust executor. In Cocoa, rather than blocking on synchronous `[NSApp runModalForWindow:]` (which wedges GCD and custom runloop observers), `MacosBackend` will utilize AppKit modal sheets (`[NSWindow beginSheet:completionHandler:]`) or bounded `[NSApp runModalSession:]` iterations integrated into the existing `Ui::wait_event` pump.
3. Every pump iteration evaluates `wake_handle` posts, ensuring task proxy closures execute strictly in FIFO order even while a modal window remains active."

---

### Round 2: Formal Observational Bisimulation of Modal Parking
**Concurrency & Formal Invariants Reviewer:**
"In your formal verification claims, you assert bisimulation between `MockBackend` and native backends. Let $(\mathcal{S}_M, \Sigma, \to_M)$ be the Mock transition system and $(\mathcal{S}_N, \Sigma, \to_N)$ be a native backend transition system.

In `MockBackend`, when modal loop $L_1$ is entered:
$$\mathcal{S}_M \xrightarrow{\text{EnterModal}(W_1)} \mathcal{S}_M'$$
The outer event queue $Q_{\text{outer}}$ is explicitly parked into a frozen state, and a fresh queue $Q_{\text{inner}}$ is minted. But in Win32, when a window is disabled via `EnableWindow(hwndOwner, FALSE)`, input messages (`WM_LBUTTONDOWN`, `WM_KEYDOWN`) targeting the owner window are discarded by Windows at the driver queue level, while non-queued messages (`WM_PAINT`, `WM_STYLECHANGED`) continue to be dispatched synchronously to the owner window proc!

Your Mock implementation does not discard input events targeting the owner—it simply parks the whole queue. This is a failure of observational equivalence! How do you formalize the bisimulation relation across this semantic divergence?"

**Candidate Rebuttal:**  
"We formalize the equivalence by defining the bisimulation over *observable widget state projections*, not intermediate window-manager queue representations. Let $\pi_{\text{Ui}}: \mathcal{S} \to \mathcal{W}$ map a backend state to the tuple of widget specs, focused widget, and emitted `UiEvent` stream.

Under CAP-008:
$$\forall s_M \sim s_N, \quad s_M \xrightarrow{e} s_M' \implies \exists s_N \xrightarrow{\tau^* e \tau^*} s_N' \quad \text{such that } \pi_{\text{Ui}}(s_M') = \pi_{\text{Ui}}(s_N')$$
When an input event $e_{\text{input}}$ targets an owner window during an active modal session for child $W_{\text{modal}}$:
- In Mock: `Ui` rejects or ignores input directed at the inactive parent while the modal loop is active.
- In Win32: `EnableWindow(owner, FALSE)` causes the OS to beep and swallow input before reaching the widget proc.
- In Cocoa: `[NSApp runModalSession:]` restricts hit-testing to the modal window's view hierarchy.

Thus, $\pi_{\text{Ui}}$ observes zero state mutation on the owner window across all backends. Synthetic paint passes ($\tau$-transitions) preserve widget invariant $\mathcal{I}_{\text{spec}}$ without mutating application data."

---

### Round 3: AppKit Window Lifecycle and Deallocation Ordering
**Native Platform Specialist:**
"On macOS, `NSWindow` ownership is notoriously subtle. If `WindowOptions::Popup` creates a transient, borderless `NSPanel` or popover attached as a child window (`addChildWindow:ordered:`), closing the parent window before the child window can cause an orphaned window leak, or worse, an AppKit crash when the parent deallocates its child list.

Furthermore, in `crates/native-gui-cocoa/src/lib.rs`, `MacosBackend::remove` tears down view hierarchies. If a parent window is removed via `Ui::remove(parent_id)` while a modal sheet or popup child is attached:
1. In what exact order does `native-gui-cocoa` dismantle the AppKit native objects?
2. How do you ensure `[childWindow orderOut:nil]` and `[parentWindow removeChildWindow:childWindow]` execute before the parent `NSWindow` is released?"

**Candidate Rebuttal:**  
"The `native-gui-core` widget hierarchy enforces a strict Directed Acyclic Forest (single parentage invariant). In `Ui::remove`, tree teardown executes in **bottom-up post-order traversal**:
1. All descendants of a node are recursively removed and unattached before the parent node's native resources are dismantled.
2. In `crates/native-gui-cocoa/src/lib.rs`, `remove` explicitly unlinks child orders, dismisses active toolbars, detaches delegates, and calls `[parent removeChildWindow:child]` followed by `release_object(child)`.
3. In CAP-008 Phase 2, `MacosBackend` will track transient popups in a dedicated `popups: HashMap<WidgetId, PopupWindowEntry>` map. Closing the parent automatically dismisses and deallocates all child popups transactionally before the parent window is closed."

---

### Round 4: Accessibility Focus Trapping (HIG & WCAG Compliance)
**HCI & Typography Reviewer:**
"When a modal window is presented, platform accessibility guidelines (macOS Accessibility APIs, Windows UI Automation, AT-SPI on Linux) require that screen readers must be immediately notified of the new accessibility context, and focus navigation (VoiceOver rotor, Tab/Shift-Tab) must be bounded strictly within the modal container.

If a VoiceOver user navigates through your modal window, what prevents them from moving the VoiceOver cursor out onto the darkened, inactive owner window behind it?"

**Candidate Rebuttal:**  
"In `Native GUI`, accessibility metadata is unified under `native_gui_core::WidgetProperty::AccessibleName` and platform-specific role bridges:
1. In Cocoa, presenting a modal window or sheet posts `NSAccessibilityFocusedUIElementChangedNotification` to the root view of the modal window. Concurrently, setting the parent window's modal session causes AppKit's accessibility server to mark the parent window as non-accessible (`NSAccessibilityRole: AXGroup` with `accessibilityElement = NO`), effectively hiding its controls from VoiceOver traversal.
2. On Win32, UI Automation automatically bounds focus when `WS_DISABLED` is asserted on the owner window via `EnableWindow(owner, FALSE)`.
3. In Phase 2 implementation, we will verify this with automated screen-reader inspection hooks in the E2E adapter suite."

---

## 4. Formal Mathematical Model of Modal Transitions

Let $\mathcal{U} = \langle W, E, \mathcal{Q}, \mathcal{M} \rangle$ represent the UI state:
- $W$: Set of instantiated widgets (tree nodes)
- $E$: Set of enabled widgets ($E \subseteq W$)
- $\mathcal{Q}$: Active event queue $[\sigma_1, \sigma_2, \dots, \sigma_k]$
- $\mathcal{M}$: Modal stack $[m_1, m_2, \dots, m_n]$, where each $m_i = \langle w_{\text{root}}, \mathcal{Q}_{\text{parked}}, \phi_{\text{terminator}} \rangle$

### Invariant 1: Modal Exclusion
During any state where $|\mathcal{M}| > 0$, the set of interactable widgets is restricted to the subtree rooted at the top of the modal stack:
$$\text{Interactable}(W) = \text{Subtree}(m_{\text{top}}.w_{\text{root}})$$

### Invariant 2: FIFO Queue Preservation on Unwind
When a modal session terminates via $\phi_{\text{terminator}} = \text{true}$:
$$\mathcal{Q}_{\text{resumed}} = m_{\text{top}}.\mathcal{Q}_{\text{parked}} \mathbin{+\!\!+} \mathcal{Q}_{\text{modal\_tail}}$$
All unconsumed parked events are restored without reordering or loss.

---

## 5. Committee Verdict & Work Orders

### Formal Recommendation: ACCEPT WITH MODIFICATIONS
The synthetic examination committee finds the architectural foundations of `native-gui`'s modal loops and window management sound, and approves advancement of CAP-008 Phase 2 native support subject to the following work orders:

1. **WO-MODAL-001 (Cocoa Native Modal Loop Bridge):** Implement `MacosBackend` modal sessions using non-blocking AppKit runloop integration (`runModalSession:`) or sheet presentations rather than blocking `runModalForWindow:`, preserving `UiProxy` FIFO task drainage.
2. **WO-MODAL-002 (Transient Popup Dismissal Ordering):** Enforce bottom-up child window detachment in `crates/native-gui-cocoa/src/lib.rs` upon parent window destruction, preventing AppKit child-window deallocation panics.
3. **WO-MODAL-003 (Owner Disabling & Focus Trapping):** Ensure Win32 `EnableWindow` and Cocoa sheet presentation synchronously restrict input targeting to the modal subtree.

---
*Signed by the Synthetic Examination Committee:*  
Systems & OS Runtimes Reviewer (Chair)<br>
Concurrency & Formal Invariants Reviewer<br>
Native Platform Specialist<br>
HCI & Typography Reviewer

