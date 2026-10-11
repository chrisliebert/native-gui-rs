# RENAME-001 Decision: Native GUI Naming Surfaces and Migration Specification

- **Backlog epic:** B-1077 (RENAME-EPIC: Replace the Native GUI identity everywhere with Native GUI).
- **Backlog row:** B-1078 (RENAME-001: Reserve and finalize the Native GUI naming surfaces before repository edits).
- **Status:** **Accepted / Finalized (2026-10-08).**
- **Decision:** Establish **Native GUI** as the canonical product identity, reserve public namespaces, define the exhaustive machine/code/file surface map, and specify the migration plan for child rows B-1079 through B-1090. No legacy shims, forwarding crates, compatibility aliases, or transitional narratives will be preserved in the current tree.

---

## 1. Executive Summary and Motivation

Following the project governance decision dated 2026-10-07, the project is executing a complete identity replacement across all packages, code symbols, runtime contracts, design formats, tooling, documentation, and external distribution channels.

The project identity transitions from the working name the legacy working name to **Native GUI**. The public repository becomes `native-gui-rs`, published under `github.com/chrisliebert/native-gui-rs`, and the public Rust facade crate becomes `native-gui` (`crates.io/crates/native-gui`), imported as `native_gui`.

This document records:
1. Formal verification and reservation status of external namespaces on crates.io and GitHub.
2. The authoritative canonical naming surface map covering code, filesystem, runtime identifiers, and contact channels.
3. The dependency-ordered step-by-step execution checklists for child tasks B-1079 through B-1090.

---

## 2. External Namespace Reservation and Availability Audit

Registry and namespace availability audits were conducted on 2026-10-08 via direct API queries. All requested public names across crates.io and GitHub are verified clear and ready for immediate cutover without name collision.

### 2.1 crates.io Package Registry

All target package names return HTTP 404 (unregistered, unreserved by third parties):

| Target Package Name | Crates.io Status (2026-10-08) | Role in Workspace |
|---|---|---|
| `native-gui` | HTTP 404 (Available) | Public facade crate |
| `native-gui-core` | HTTP 404 (Available) | Shared backend-agnostic core |
| `native-gui-mock` | HTTP 404 (Available) | Headless test and simulation backend |
| `native-gui-gtk` | HTTP 404 (Available) | Linux GTK4 native backend |
| `native-gui-win32` | HTTP 404 (Available) | Windows Win32 native backend |
| `native-gui-cocoa` | HTTP 404 (Available) | macOS Cocoa/AppKit native backend |
| `native-gui-builder` | HTTP 404 (Available) | Visual GUI designer application |
| `native-gui-examples` | HTTP 404 (Available) | Examples and showcase application bundle |
| `native-gui-mcp` | HTTP 404 (Available) | Model Context Protocol GUI server |

**Reservation Protocol:**
- Primary publish target is `native-gui`.
- Internal backend crates and utilities will be published or maintained within the workspace using the `native-gui-*` naming scheme.
- No legacy `Native GUI` packages will be published to crates.io; the initial public release will debut natively under `native-gui`.

### 2.2 GitHub Repository Namespace

Verification conducted against the `chrisliebert` namespace:

| Target URI | GitHub API Status (2026-10-08) | Role |
|---|---|---|
| `github.com/chrisliebert/native-gui-rs` | HTTP 404 (Available) | Primary repository path |
| `github.com/chrisliebert/native-gui` | HTTP 404 (Available) | Secondary vanity/redirect candidate |

**Cutover Protocol:**
- In task B-1086, the existing GitHub repository `chrisliebert/Native GUI` will be renamed to `chrisliebert/native-gui-rs`.
- GitHub's native redirect automatically routes incoming traffic, clones, and web requests from the former URL to `chrisliebert/native-gui-rs`.

---

## 3. Canonical Naming Surface Map

Every occurrence of `native-gui` and `ngrs` across the repository is classified into one of the following authoritative mappings.

### 3.1 Product and Brand Identity

| Scope | Old Identifier | Canonical Identifier | Notes |
|---|---|---|---|
| Product Name | `Native GUI` / `Native GUI` | **Native GUI** | Capitalized in prose; "Native GUI" |
| Tagline / Slogan | Cross-platform native GUI in Rust | Cross-platform native GUI in Rust | Preserved |
| Commercial Support | `Native GUI Assurance` | **Native GUI Assurance** | Enterprise support offering |
| Contact Email | `https://github.com/chrisliebert/native-gui-rs/issues` | `https://github.com/chrisliebert/native-gui-rs/issues` / project contact | Replace legacy token with public repository issue tracker or official maintainer contact |

### 3.2 Workspace Packages, Directories, and Binaries

| Workspace Component | Old Path / Package | Canonical Path / Package | Import Path / Binary |
|---|---|---|---|
| Facade Crate | `crates/native-gui` (`Native GUI`) | `crates/native-gui` (`native-gui`) | `use native_gui::*` |
| Core Engine | `crates/native-gui-core` (`native-gui-core`) | `crates/native-gui-core` (`native-gui-core`) | `use native_gui_core::*` |
| Mock Backend | `crates/native-gui-mock` (`native-gui-mock`) | `crates/native-gui-mock` (`native-gui-mock`) | `use native_gui_mock::*` |
| GTK4 Backend | `crates/native-gui-gtk` (`native-gui-gtk`) | `crates/native-gui-gtk` (`native-gui-gtk`) | `use native_gui_gtk::*` |
| Win32 Backend | `crates/native-gui-win32` (`native-gui-win32`) | `crates/native-gui-win32` (`native-gui-win32`) | `use native_gui_win32::*` |
| Cocoa Backend | `crates/native-gui-cocoa` (`native-gui-cocoa`) | `crates/native-gui-cocoa` (`native-gui-cocoa`) | `use native_gui_cocoa::*` |
| Builder App | `apps/native-gui-builder` (`native-gui-builder`) | `apps/native-gui-builder` (`native-gui-builder`) | binary: `native-gui-builder` |
| Examples App | `apps/native-gui-examples` (`native-gui-examples`) | `apps/native-gui-examples` (`native-gui-examples`) | binary suite |
| MCP Tool | `tools/mcp` (`native-gui-mcp`) | `tools/mcp` (`native-gui-mcp`) | binary: `native-gui-mcp` |
| Benchmark App | `scripts/benchmarks/apps/native-gui-form` (`native-gui-form`) | `scripts/benchmarks/apps/native-gui-form` (`native-gui-form`) | binary: `native-gui-form` |
| Starter Template | `starter-template` (`dependency = Native GUI`) | `starter-template` (`dependency = native-gui`) | `use native_gui::prelude::*` |

### 3.3 Code Symbols and Types

| Category | Old Convention | Canonical Convention | Examples |
|---|---|---|---|
| Rust Types / Structs | `NativeGui*` | `NativeGui*` | `NativeGuiApp` -> `NativeGuiApp`<br>`NativeGuiError` -> `NativeGuiError`<br>`NativeGuiBuilder` -> `NativeGuiBuilder`<br>`NativeGuiContext` -> `NativeGuiContext` |
| Rust Modules | `native_gui_*` | `native_gui_*` | `native_gui_core::layout` -> `native_gui_core::layout`<br>`native_gui_mock::MockBackend` -> `native_gui_mock::MockBackend` |
| Public Prelude | `native_gui::prelude::*` | `native_gui::prelude::*` | Exported facade symbols |

### 3.4 Runtime Identifiers, Environment Variables, and OS Atoms

| Surface | Old Form | Canonical Form | Purpose |
|---|---|---|---|
| Environment Variables | `NATIVE_GUI_*` | `NATIVE_GUI_*` | E.g. `NATIVE_GUI_BACKEND`, `NATIVE_GUI_LOG`, `NATIVE_GUI_DISABLE_TIMERS`, `NATIVE_GUI_DISABLE_EXTENDED_WINDOWS`, `NATIVE_GUI_FORCE_MOCK` |
| Win32 Window Class / Atoms | `NATIVE_GUI_*` / `ngrs_*` | `NATIVE_GUI_*` / `native_gui_*` | Win32 class registration atom, internal property brushes (`NATIVE_GUI_BG_BRUSH`) |
| GTK CSS Class Names | `ngrs-*` | `native-gui-*` | Custom widget styling nodes, CSS class names |
| Cocoa Accessibility Identifiers | `ngrs.*` / `ngrs_*` | `native_gui.*` / `native_gui_*` | AppKit view hierarchy accessibility tags |
| MCP Config Server Key | `native-gui-mcp` | `native-gui-mcp` (or `native-gui`) | `.vscode/mcp.json` server identifier |
| Temp / Cache File Prefixes | `Native GUI-*` / `ngrs-*` | `native-gui-*` | Temporary test fixtures, cache stores |

### 3.5 File Formats and Design Assets

| Asset Type | Old File Pattern | Canonical File Pattern | Specification |
|---|---|---|---|
| Declarative Design Files | `*.ngrs` / `*.ngrs.json` | `*.native-gui-design.json` | Explicit, unambiguous JSON format |
| Design Schema ID | `ngrs-design-v1` | `native-gui-design-v1` | Schema version identifier |
| Storage Keys | `ngrs_canvas_*` | `native_gui_canvas_*` | Serialized canvas states |

---

## 4. Execution Checklists for Child Items (B-1079..B-1090)

The migration is strictly dependency-ordered. Each task has defined invariants and verification gates.

```mermaid
flowchart TD
    B1078["B-1078 (RENAME-001)<br>Finalize Naming & Reservations<br>(Accepted)"] --> B1079["B-1079 (RENAME-002)<br>Workspace & Directory Renames"]
    B1078 --> B1081["B-1081 (RENAME-003)<br>Runtime Identity Contracts"]
    B1079 --> B1083["B-1083 (RENAME-004)<br>Docs, Book & Skills Rewrite"]
    B1081 --> B1083
    B1083 --> B1085["B-1085 (RENAME-005)<br>Assets, Branding & Gallery"]
    B1085 --> B1086["B-1086 (RENAME-006)<br>GitHub & Local Repo Cutover"]
    B1086 --> B1088["B-1088 (RENAME-007)<br>Zero-Residue Gate & Full Matrix"]
    B1088 --> B1090["B-1090 (RENAME-008)<br>Git History Rewrite (Optional)"]
```

### Phase 1: Workspace and Code Migration (B-1079)

- [ ] Execute directory renames via `git mv`:
  - `crates/native-gui` -> `crates/native-gui`
  - `crates/native-gui-core` -> `crates/native-gui-core`
  - `crates/native-gui-mock` -> `crates/native-gui-mock`
  - `crates/native-gui-gtk` -> `crates/native-gui-gtk`
  - `crates/native-gui-win32` -> `crates/native-gui-win32`
  - `crates/native-gui-cocoa` -> `crates/native-gui-cocoa`
  - `apps/native-gui-builder` -> `apps/native-gui-builder`
  - `apps/native-gui-examples` -> `apps/native-gui-examples`
  - `scripts/benchmarks/apps/native-gui-form` -> `scripts/benchmarks/apps/native-gui-form`
- [ ] Update root `Cargo.toml` workspace members and default members.
- [ ] Rename Cargo packages:
  - `name = "Native GUI"` -> `name = "native-gui"`
  - `name = "native-gui-core"` -> `name = "native-gui-core"`
  - `name = "native-gui-mock"` -> `name = "native-gui-mock"`
  - `name = "native-gui-gtk"` -> `name = "native-gui-gtk"`
  - `name = "native-gui-win32"` -> `name = "native-gui-win32"`
  - `name = "native-gui-cocoa"` -> `name = "native-gui-cocoa"`
  - `name = "native-gui-builder"` -> `name = "native-gui-builder"`
  - `name = "native-gui-examples"` -> `name = "native-gui-examples"`
  - `name = "native-gui-mcp"` -> `name = "native-gui-mcp"`
- [ ] Update internal path dependencies and dependency keys across all manifests.
- [ ] Update Rust `use` statements:
  - `use native_gui::` -> `use native_gui::`
  - `use native_gui_core::` -> `use native_gui_core::`
  - `use native_gui_mock::` -> `use native_gui_mock::`
  - `use native_gui_gtk::` -> `use native_gui_gtk::`
  - `use native_gui_win32::` -> `use native_gui_win32::`
  - `use native_gui_cocoa::` -> `use native_gui_cocoa::`
- [ ] Update `starter-template/Cargo.toml` and `starter-template/src/main.rs`.
- [ ] Regenerate `Cargo.lock` via `cargo metadata`.
- [ ] Verification gate:
  - `cargo metadata --no-deps`
  - `cargo test`
  - `cargo check --examples`
  - `cargo check -p native-gui-builder --all-targets`
  - `cargo check -p native-gui-mcp --all-targets`

### Phase 2: Runtime and Machine Contracts (B-1081)

- [ ] Rename all `NATIVE_GUI_*` environment variables to `NATIVE_GUI_*` across core, mock, backends, and tests.
- [ ] Rename `NativeGui*` structs/enums to `NativeGui*` (e.g. `NativeGuiError`, `NativeGuiApp`).
- [ ] Replace `ngrs` identifiers in GTK CSS, Win32 atoms/classes, and Cocoa accessibility tags with `native_gui`.
- [ ] Update design file extensions in builder and export machinery:
  - `.ngrs` / `.ngrs.json` -> `*.native-gui-design.json`.
- [ ] Update MCP server naming in `tools/mcp/` and `.vscode/mcp.json`.
- [ ] Update test fixture prefixes and temporary directory factories to `native-gui-*`.
- [ ] Add explicit rejection tests: confirm old `NATIVE_GUI_*` variables and old design file extensions are rejected without fallback.
- [ ] Verification gate:
  - Unit and integration tests for environment variable parsing.
  - Design file import/export contract tests.
  - MCP stdio integration tests.

### Phase 3: Documentation, Book, and Customizations (B-1083)

- [ ] Contextual rewrite of root documents:
  - `README.md`
  - `CHANGELOG.md`
  - `CONTRIBUTING.md`
  - `ADOPTERS.md`
  - `AGENTS.md`
- [ ] Rewrite all documentation under `docs/` (`guides/`, `reference/`, `roadmaps/`, `business/`, `platforms/`, `quality/`).
- [ ] Rewrite *The Native Contract* (`book/`):
  - Update all chapter text and code listings.
  - Update `book/meta/OUTLINE.md`, `book/meta/SOURCES.md`, `book/meta/polish-log.md`.
  - Maintain page count and formatting integrity.
- [ ] Update agent customizations and skill files:
  - `.agents/skills/**` and `.github/skills/**`.
  - `.github/agents/*.agent.md` and `.github/instructions/*.instructions.md`.
  - Run `python scripts/check_skill_parity.py --fix`.
  - Run `python scripts/check_agent_customization.py`.
- [ ] Replace contact references:
  - Remove `https://github.com/chrisliebert/native-gui-rs/issues` from all docs and replace with public repository issues URL.
  - Rebrand `Native GUI Assurance` to `Native GUI Assurance`.
- [ ] Verification gate:
  - `python scripts/check_all.py`
  - `python scripts/check_book.py --pages`
  - `python scripts/check_backlog.py`

### Phase 4: Visual Branding, Screenshots, and Assets (B-1085)

- [ ] Replace or update logo/icon assets:
  - SVG and PNG marks in `docs/` and web assets.
  - Remove any legacy monogram marks.
- [ ] Re-capture screenshots where window headers, titles, or UI labels display old branding.
- [ ] Regenerate manifest `docs/screenshots/manifest.json` and gallery `docs/screenshot-gallery.md`.
- [ ] Rebuild generated docs/reports if present.
- [ ] Verification gate:
  - `python scripts/update_screenshot_gallery.py --verify`
  - Binary search for legacy strings in images and assets.

### Phase 5: Hosted Repository Cutover (B-1086)

- [ ] Rename GitHub repository `chrisliebert/Native GUI` to `chrisliebert/native-gui-rs`.
- [ ] Update git remote `origin` in local workspace:
  - `git remote set-url origin git@github.com:chrisliebert/native-gui-rs.git`
- [ ] Update CI workflow files (`.github/workflows/ci.yml`) and badges.
- [ ] Rename local checkout root directory if required (`Native GUI` -> `native-gui-rs`).
- [ ] Verification gate:
  - `git remote -v`
  - Verify CI triggers on new remote.

### Phase 6: Zero-Residue Gate and Full Verification Matrix (B-1088)

- [ ] Run zero-residue grep sweeps (case-insensitive) across the active tree:
  - Search for `native-gui` and `ngrs` in tracked files (excluding historical defense transcripts explicitly approved as immutable archival records).
  - Search for `NATIVE_GUI_*`, `NativeGui*`, `*.ngrs`.
- [ ] Run the complete verification matrix:
  - `cargo metadata --no-deps`
  - `cargo test --all`
  - `cargo check --examples`
  - `cargo check -p native-gui-builder --all-targets`
  - `cargo check -p native-gui-mcp --all-targets`
  - `python scripts/check_all.py`
  - `python scripts/check_backlog.py`
  - `python scripts/check_claims.py`
  - `python scripts/check_dx_metrics.py --run`
- [ ] Sign off completion of B-1077 (RENAME-EPIC).

### Phase 7: Historical Git History Rewrite (Optional, B-1090)

- [ ] B-1090 is an optional destructive follow-up.
- [ ] By default, the current-tree migration (B-1079..B-1088) fulfills the product requirement of zero residue in the active tree.
- [ ] If and only if explicit maintainer authorization is granted:
  - Create full offline bare mirrors.
  - Formulate `git-filter-repo` expression list.
  - Rewrite refs and force-push.
  - Coordinate reclone communications with collaborators.

---

## 5. Invariants and Guardrails

1. **No Shims:** No legacy compatibility crates (e.g. dummy `Native GUI` crate re-exporting `native-gui`) will be published or checked in.
2. **No "Formerly" Lore:** Current documentation and marketing copy will describe the framework purely as Native GUI.
3. **Atomic Cutover:** Identifiers within code and machine contracts will be switched cleanly in Phase 1 and Phase 2 before documentation closeout.
4. **Disjoint Workstreams:** Epic B-1077 must remain isolated from concurrent widget feature work to prevent merge collisions during directory moves.
