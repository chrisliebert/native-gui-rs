# ST-006 Decision: StyledText Production Hardening and General Availability (S17–S18)

- **Backlog row:** B-083 (`ST-006`), Lane L9 (`adv-styledtext-b`) of the 2026-09-28 concurrent backlog wave.
- **Status:** **Accepted Design Contract** — Ready for implementation under `styled-text`.
- **Date:** 2026-09-28
- **Author:** GitHub Copilot (cli-dispatch L9 adv-styledtext-b)
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (§4 Capability Manifests: S17–S18; Bet 3; Five-Year Outcome Map).
  - `docs/quality/advanced-controls-test-plan.md` (§8 StyledText Cases: ST-S17-001..009, ST-S18-001..010; §13 Performance Fixture).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: extension traits, capability records, no silent no-ops).
  - `docs/spikes/st-001-scintilla-lexilla-provider-spike.md` (ST-001: Scintilla 5.6.6 Win32/Cocoa vs. GTK4 GtkSourceView 5 provider strategy).
  - `docs/decisions/st-004-styledtext-diagnostics-structure.md` & `docs/decisions/st-005-styledtext-assistance-selection.md` (ST-004 & ST-005 companion decisions).

---

## 1. Executive Summary

This document specifies the architectural contracts, memory limits, performance benchmarks, accessibility criteria, migration guide, and provider maintenance runbook for **StyledText Production Hardening and General Availability (GA)**, fulfilling manifest groups **S17 (Shared Documents and Large Files)** and **S18 (Production Quality and GA)**.

### Key Decisions

1. **Decoupled Document vs. View Model:** StyledText separates persistent document buffers (`DocumentHandle`, reference-counted text, markers, indicators, undo history) from presentation view state (caret positions, selections, scroll offsets, wrap mode, active margins). Multiple views can bind to a single document, enabling split-editor views (e.g. side-by-side diffs or dual panes) with zero synchronization latency.
2. **Asynchronous Background Ingestion:** Files up to 50 MiB or 1,000,000 lines load off the UI thread via `UiProxy` and `OperationId`. The UI remains fully responsive during ingestion with cancellable progress events.
3. **Rigid Resource Footprint Ceilings:** Resident set size (RSS) is bounded to $\le 10 \times$ the raw UTF-8 input size. A standardized **5 MiB / 200,000-line performance fixture** enforces hard thresholds: load time $\le 2.0$ s, typing latency $p95 \le 50$ ms, and incremental lexing $p95 \le 100$ ms.
4. **Complete Accessibility & IME Conformance:** All four backends (Mock, GTK4, Win32, Cocoa) must implement accessible text patterns (`AtkText`, UI Automation `ITextProvider`, `AXTextArea`), reporting caret moves, selection boundaries, and inline squiggles to assistive technologies.
5. **Provider Upgrade & Maintenance Protocol:** Upstream C++ dependencies (Scintilla 5.6.6, Lexilla 5.5.3) are vendored under private crates with cryptographic SHA-256 digest pinning, verified offline builds, and an explicit CVE triage runbook.

---

## 2. Problem Statement & Production Hardening Goals

Most text editor components fail when moving from simple demos to production environments:
- **Memory Explosion:** Naive line indexing or line node allocations consume 50–100 bytes per line, leading to gigabyte footprints for large log files.
- **Split-View Desynchronization:** Duplicating document buffers across split tabs leads to race conditions, divergent undo histories, and data loss.
- **UI Freezes:** Synchronous file reading blocks the platform event pump, causing the OS to report the window as "Not Responding".
- **Screen Reader Invisibility:** Assistive technology treats foreign custom-drawn text canvases as opaque black boxes, locking out visually impaired engineers.

`native-gui-rs` addresses each of these failure modes systematically in the final GA tier.

---

## 3. Core Domain Model & Public API Contract

The types below reside in `src/styled_text/` (feature-gated behind `styled-text`) and re-exported via `native_gui_rs::styled_text::*`.

### 3.1 Group S17: Shared Documents & Multi-View

```rust
use crate::WidgetId;
use std::sync::Arc;

/// Opaque, reference-counted handle to a shared text document buffer.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentHandle(pub u64);

/// Metadata and statistics describing a document buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentMetadata {
    pub byte_length: usize,
    pub line_count: usize,
    pub encoding: DocumentEncoding,
    pub eol_mode: crate::styled_text::EolMode,
    pub is_modified: bool,
    pub view_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentEncoding {
    Utf8,
    Ascii,
}

/// Progress report during asynchronous document loading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentLoadProgress {
    pub operation_id: crate::advanced::OperationId,
    pub bytes_read: usize,
    pub total_bytes: Option<usize>,
    pub lines_parsed: usize,
}
```

---

### 3.2 Group S18: Production Quality, Diagnostics, & Export

```rust
/// Detailed runtime report of the active StyledText engine provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledTextProviderReport {
    pub engine_name: String,
    pub engine_version: String,
    pub is_vendored: bool,
    pub features: Vec<String>,
}

/// Print and export formatting options.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportOptions {
    pub include_line_numbers: bool,
    pub include_styles: bool,
    pub page_header: Option<String>,
    pub page_footer: Option<String>,
    pub wrap_lines: bool,
}

/// Target format for document export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Html,
    Rtf,
    Pdf,
}
```

---

## 4. Backend Seam & Extension Trait Contract

The `StyledTextBackend` trait expands with document lifecycle, asynchronous I/O, and production export methods:

```rust
pub trait StyledTextBackend: crate::ui::Backend {
    // S17: Shared Documents & Large Files
    fn create_document(&mut self) -> crate::error::GuiResult<DocumentHandle>;
    fn retain_document(&mut self, doc: DocumentHandle) -> crate::error::GuiResult<()>;
    fn release_document(&mut self, doc: DocumentHandle) -> crate::error::GuiResult<()>;
    fn active_document(&self, widget: WidgetId) -> crate::error::GuiResult<DocumentHandle>;
    fn set_active_document(&mut self, widget: WidgetId, doc: DocumentHandle) -> crate::error::GuiResult<()>;
    fn document_metadata(&self, doc: DocumentHandle) -> crate::error::GuiResult<DocumentMetadata>;

    // Asynchronous Background Ingestion
    fn load_file_async(
        &mut self,
        widget: WidgetId,
        doc: DocumentHandle,
        file_path: std::path::PathBuf,
        token: crate::async_ui::TaskToken,
    ) -> crate::error::GuiResult<crate::advanced::OperationId>;

    // S18: Production Quality & Export
    fn provider_report(&self) -> crate::error::GuiResult<StyledTextProviderReport>;
    fn export_document(
        &self,
        doc: DocumentHandle,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> crate::error::GuiResult<Vec<u8>>;
    fn print_document(
        &mut self,
        widget: WidgetId,
        options: &ExportOptions,
    ) -> crate::error::GuiResult<()>;
}
```

---

## 5. Platform Mapping & Engine Architecture

| Capability Area | Scintilla 5.6 (Win32 & Cocoa) | GtkSourceView 5 (GTK4) | Mock Reference Backend |
|---|---|---|---|
| **Document Handles** | `SCI_CREATEDOCUMENT`, `SCI_ADDREFDOCUMENT`, `SCI_RELEASEDOCUMENT`, `SCI_SETDOCPOINTER` | Reference-counted `GtkSourceBuffer` shared across multiple `GtkSourceView`s | In-memory `Arc<RwLock<MockDocument>>` shared across `MockStyledText` widgets. |
| **Split-View State** | Each HWND / NSView holds independent selection, scroll, and wrap flags while sharing doc pointer. | Multiple `GtkSourceView` instances bound to one `GtkSourceBuffer`. | Verified independent caret/scroll while asserting synchronized buffer. |
| **Large File I/O** | Stream blocks via background thread to `SCI_ADDTEXT` with `begin_undo_action` disabled during load. | Background streaming into `GtkSourceBuffer` via GLib asynchronous channels. | Chunked background read via `UiProxy` emitting deterministic progress events. |
| **Accessibility** | Windows UIA Text Pattern (`ITextProvider`), macOS NSAccessibility text protocol. | AT-SPI `AtkText` interface on `GtkTextView`. | Mock reports accessible text attributes, caret index, and selection spans. |
| **Print / Export** | `SCI_FORMATRANGE` for Windows GDI printing / PDF export. | `GtkSourcePrintCompositor` for GTK printing. | Synthetic HTML/RTF generator for deterministic assertion. |

---

## 6. Performance Budgets & Reference Hardware

All StyledText implementations must satisfy the following performance ceilings when running in release mode (`--release`) against the project's canonical **5 MiB / 200,000-line UTF-8 fixture**:

| Metric | Target Ceiling | Testing Protocol |
|---|---|---|
| **Cold File Load** | $\le 2,000$ ms | Background ingestion from SSD to fully rendered first frame. |
| **Typing Latency** | $p95 \le 50$ ms | Keypress event dispatch to screen buffer damage invalidation. |
| **Incremental Lexing** | $p95 \le 100$ ms | Re-colorization latency for a 500-line edit block. |
| **Memory Ceiling (RSS)** | $\le 10 \times \text{File Size}$ | Resident set size (RSS) $\le 50$ MiB for a 5 MiB document. |
| **Undo Transaction Step** | $\le 15$ ms | Single atomic undo/redo of a 50-caret simultaneous edit. |

---

## 7. wxStyledTextCtrl Migration Guide

For developers migrating legacy wxWidgets applications to `native-gui-rs`:

| wxStyledTextCtrl Method | native-gui-rs Equivalent | Architectural Advantage |
|---|---|---|
| `CreateDocument()` / `SetDocPointer()` | `ui.styled_text(w)?.create_document()?` / `set_active_document()` | Type-safe handles; memory leaks prevented by Rust RAII. |
| `AddText(len, str)` | `ui.styled_text(w)?.append_text("...")` | Strict UTF-8 verification; no buffer overflows. |
| `MarkerDefine(n, sym)` | `ui.styled_text(w)?.define_marker(&MarkerSpec)` | Typed `MarkerId` and enum symbols instead of raw integers. |
| `IndicSetStyle(n, style)` | `ui.styled_text(w)?.define_indicator(&IndicatorSpec)` | Distinct diagnostic categories without slot collisions. |
| `ToggleFold(line)` | `ui.styled_text(w)?.fold_line(line, FoldAction::Toggle)` | Structural validation; handles nested child fold state safely. |
| `AutoCompShow(len, list)` | `ui.styled_text(w)?.show_completion(len, &items, &opts)` | Structured proposals with icons, documentation, and fuzzy sorting. |
| `SetMultipleSelection(true)` | `ui.styled_text(w)?.set_selections(&[carets], primary)` | Atomic multi-caret undo transactions and IME safety guaranteed. |

---

## 8. Provider Upgrade & CVE Maintenance Runbook

To maintain security, reproducibility, and stability:

1. **Vendoring Strategy:** Upstream Scintilla and Lexilla sources are pinned by cryptographic SHA-256 release tarball digests in `tools/vendors/scintilla.manifest`. No untracked external downloads occur during `cargo build`.
2. **Upgrade Cadence:** Upstream releases are audited bi-annually. Upgrades must compile warning-free under MSVC, Clang, and AppleClang with `-Wall -Wextra -Werror`.
3. **Emergency CVE Response:**
   - Security vulnerabilities reported in upstream Scintilla/Lexilla trigger a patch release within 72 hours.
   - Patches are applied as quilt-style patches in `crates/scintilla-sys/patches/`.
4. **Kill Criteria:** If an upstream update introduces breaking licensing terms or drops MSVC/C++17 compatibility, the library freezes the last known good version and triggers the alternative-provider contingency plan.

---

## 9. Conformance Test Suite (ST-S17..S18)

The conformance suite defines 19 deterministic acceptance tests implemented in `tests/styled_text_production_flow.rs`:

### ST-S17: Shared Documents & Multi-View (001–009)
- `ST-S17-001`: Create `DocumentHandle` and bind across two independent StyledText views.
- `ST-S17-002`: Instantaneous edit reflection: text insertion in View 1 is readable in View 2 without event lag.
- `ST-S17-003`: View state isolation: View 1 caret, selection, and scroll position do not modify View 2.
- `ST-S17-004`: Shared document lifetime: destroy View 1; assert View 2 continues normal operation.
- `ST-S17-005`: Asynchronous file loading: verify progress events and completed document state.
- `ST-S17-006`: Cancellation of async file load via `TaskToken`: assert document buffer untouched.
- `ST-S17-007`: 5 MiB / 200,000-line performance fixture: verify clean load under 2,000 ms.
- `ST-S17-008`: Bounded memory: assert document RSS does not exceed $10\times$ input size.
- `ST-S17-009`: Complete document release when all view widgets are destroyed.

### ST-S18: Production Quality & GA (001–010)
- `ST-S18-001`: Full Unicode corpus verification (combining marks, CJK, emoji, RTL bidi text).
- `ST-S18-002`: Complex IME composition lifecycle (`ImeStart`, `ImeComposition`, `ImeEnd`).
- `ST-S18-003`: Screen reader accessibility audit: verify text navigation by line, word, and character.
- `ST-S18-004`: Print and export capability query; verify HTML syntax-highlighted export.
- `ST-S18-005`: Crash isolation: simulated FFI panic containment without host process abort.
- `ST-S18-006`: Autosave journaling: restore document to exact dirty state from emergency log.
- `ST-S18-007`: 24-hour soak test simulation: zero memory leak across 100,000 edit/undo cycles.
- `ST-S18-008`: Dual editor example verification (`gui_styled_text_editor` and `mock_styled_text_editor`).
- `ST-S18-009`: wxStyledTextCtrl migration validation against upstream sample cases.
- `ST-S18-010`: Provider upgrade script offline compilation and hash verification.

---

## 10. GA Gate Acceptance Checklist

Before closing the parent epic **B-077** and declaring StyledText **General Availability (GA)**, the following criteria must be satisfied:

- [ ] **S1–S18 100% Conformance:** All 18 capability groups pass on Mock, Win32, GTK4, and Cocoa.
- [ ] **Dual Pilot Validation:** Successfully integrated and validated in two production-grade tools:
  1. An in-repo IDE-style code editor application (`gui_styled_text_editor`).
  2. A real-world log analysis / markdown editor external pilot.
- [ ] **Zero Critical Defects:** 0 open severity-1 accessibility, security, or crash defects.
- [ ] **Performance Ratification:** All performance budgets met on reference CI hardware.
- [ ] **Docs & Book Integration:** Complete API reference in `docs/reference/widget-reference.md` and dedicated chapter in *The Native Contract*.
