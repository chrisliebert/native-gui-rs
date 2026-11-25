# Doctoral Dissertation Defense Examination (Session 2026-10-07c)

**Candidate:** Native GUI Core Architecture & Native Platform Parity Working Group  
**Dissertation:** *Uniformity Across Native Affordances: Formal Operational Semantics for Portable GUI Runtimes with Host-Mediated Event Dispatch*  
**Date:** 2026-10-07  
**Examination Board:**
- Distributed Systems & Concurrency Reviewer (Lead Reviewer) — Distributed Systems & Concurrency Invariants
- Formal Semantics & State Machines Reviewer (Formal Semantics Reviewer) — Formal Semantics & Interactive State Machines
- Native OS & Platform Interop Reviewer (Native OS & Platform Interop Reviewer) — Native Operating System Subsystems & Platform Interop
- Type Systems & API Usability Reviewer (Type Systems & API Usability Reviewer) — Type Systems & API Usability

---

## 1. Board Convening & Topic Scope

The Chair opened the examination session at 07:15 UTC. The scope of this defense session is dedicated to **CAP-009: Drag and Drop Lifecycle, Multi-MIME Payload Exchange, and Cross-Platform Pasteboard Mediation**.

While the project has formalized Phase 1 bounded drag session vocabulary on the headless `Mock` backend (`crates/native-gui-mock/`), the transition to native platform runtimes (macOS AppKit `NSDraggingDestination`/`NSDraggingSource`, Windows Win32 `IDropTarget`/`IDropSource` via OLE, and Linux GTK4 `GdkDrop`/`GdkDrag`) introduces non-trivial concurrency and re-entrancy hazards that require formal verification.

---

## 2. Committee Cross-Examination

### Round 1: Formal Semantics & State Machines Reviewer — The Drag Lifecycle State Machine and Terminal Ordering

**Formal Semantics & State Machines Reviewer:**
"In CAP-009 Section 3, the candidate specifies an ordered lifecycle for interactive drag sessions:
$$\text{Enter} \longrightarrow \text{Updated}^* \longrightarrow (\text{Drop} \mid \text{Leave} \mid \text{Cancel})$$
On paper, this appears to be a deterministic finite automaton. However, host window systems do not execute in an idealized single-threaded realm. Specifically:
1. In macOS AppKit, when a drag source initiates `[NSView beginDraggingSessionWithItems:event:source:]`, AppKit takes control of the event loop in a private tracking mode (`NSEventTrackingRunLoopMode`).
2. If the user drags over a target widget, moves rapidly outside the window boundary, and releases the cursor while the host window is losing focus, in what order does the library guarantee `DragExited` vs `WindowFocusLost` vs `DragSessionEnded`?
3. What prevents an application from observing an orphan `DragEntered` without a matching `DragExited` or `DropCompleted`?"

**Candidate Defense:**  
"We maintain that the library enforces terminal lifecycle guarantees via backend session tracking invariants:
1. Every native target view maintains a monotonic session generation counter. When an entering drag operation is acknowledged, a session token is bound to the target `WidgetId`.
2. Even if AppKit's tracking loop drops an intermediate `draggingExited:` callback during an abrupt window deactivation or task switch, the shared `Ui` event pump detects session cancellation upon the next queue drain: if focus transitions or the window becomes inactive before a drop commits, any pending target session is synthesized into an explicit `UiEvent::DragExited`.
3. An application state machine can never witness an orphan entry state without a corresponding terminal event, because the drop session transition is closed by construction in both normal completion and abrupt host interruption."

**Evaluation:** Satisfactory. Formal Semantics & State Machines Reviewer confirmed that synthetic terminal emission upon focus loss resolves the window boundary race condition.

---

### Round 2: Native OS & Platform Interop Reviewer — OLE vs AppKit Pasteboard Mediation and Synchronous Scraping Hazards

**Native OS & Platform Interop Reviewer:**
"Host platforms differ radically in how dragged payload bytes are exposed to potential drop targets.
- In Win32 OLE, `IDropTarget::DragEnter` receives an `IDataObject*`. Calling `IDataObject::GetData` during hover can cause severe UI freezes if the source application must synthesize heavy data synchronously across IPC channels.
- In AppKit, `[sender draggingPasteboard]` allows inspecting available `NSPasteboardType` identifiers without reading the payload bytes.
- In GTK4, `GdkDrop` uses asynchronous `gdk_drop_read_async` streams.

How does Native GUI reconcile these differing host contracts into a uniform, non-blocking API without triggering synchronous IPC lockups during hover?"

**Candidate Defense:**  
"The library enforces a strict two-phase inspection contract:
1. **Phase 1 (Negotiation during Hover):** Drop targets are only provided with MIME type metadata (`&[String]`) and proposed `DropEffect` actions during `DragEntered` and `DragUpdated`. Backend implementations are strictly prohibited from reading payload buffers during hover. On Win32, the backend inspects `FORMATETC` enumeration without calling `GetData`. On macOS, it reads `types` on the pasteboard. On GTK4, it queries `gdk_drop_get_formats`.
2. **Phase 2 (Payload Retrieval on Commit):** Actual payload bytes (`Vec<u8>` or parsed text) are only fetched once the user releases the mouse and a drop is accepted. If a source data synthesis fails or times out, the backend returns `DropEffect::None` and aborts the transfer cleanly without wedging the target window loop.
3. This guarantees $O(1)$ hover latency across all platforms, preventing drag-livelock caused by eager multi-megabyte payload decoding."

**Evaluation:** Commended. Native OS & Platform Interop Reviewer noted that separating MIME negotiation from payload materialization is an essential defensive design for native desktop environments.

---

### Round 3: Distributed Systems & Concurrency Reviewer — Re-entrant Modal Loops and Nested Event Pumps

**Distributed Systems & Concurrency Reviewer:**
"Consider a drag-and-drop scenario where a dropped item triggers a confirmation modal dialog (e.g., 'Do you want to overwrite this existing file?').
Under Native GUI's re-entrant modal loop design (analyzed in Session 2026-10-07b), the application spins an inner modal pump while handling the drop event:
1. If the host platform's drag session has not formally acknowledged completion to the OS pasteboard service, does spinning a modal loop cause the host drag manager to deadlock waiting for the target's drop outcome?
2. How does Native GUI guarantee that the drag transaction is finalized *before* application event handlers trigger downstream UI flows?"

**Candidate Defense:**  
"The candidate acknowledges this critical ordering requirement:
1. The native backend must complete the host drop transaction (`[sender draggingPasteboard]` release on macOS, returning `DROPEFFECT` from `IDropTarget::Drop` on Win32, `gdk_drop_finish` on GTK4) immediately upon receiving the drop payload and enqueuing `UiEvent::DropCompleted`.
2. Event dispatch to the application happens in the subsequent outer `Ui` pump iteration, completely decoupled from the OS drag handshake.
3. Therefore, if the user's event handler opens a re-entrant modal loop or an alert dialog, the host operating system has already received its drop completion acknowledgment and has successfully returned control to the normal run loop mode. No host-level deadlock can occur."

**Evaluation:** Satisfactory.

---

## 3. Defense Board Findings & Remediation Items

The board unanimously found the theoretical foundation of CAP-009 robust and approved the operational invariants subject to the following action items:

1. **Formalize Non-Blocking Hover Invariant (REM-009a):** Ensure backend documentation in `docs/decisions/cap-009-drag-mime-preview-contract.md` explicitly mandates that `DragEntered`/`DragUpdated` implementations never read payload streams, only type manifests.
2. **Synthetic Terminal Drain on Deactivation (REM-009b):** Specify that window deactivation and widget removal must automatically synthesize terminal `DragExited` events for active drop targets.
3. **Decouple Host Handshake from Event Dispatch (REM-009c):** Guarantee that OS drop acknowledgments occur prior to invoking client-side event handlers to support safe re-entrant dialog presentation.

---

**Chair's Conclusion:**  
The candidate working group successfully defended the concurrency and platform mediation properties of CAP-009. The board adjourns with the recommendation to proceed to native implementation and testing.

