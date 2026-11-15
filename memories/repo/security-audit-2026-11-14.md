# Security Audit — Core Library (2026-11-14)

**Scope:** Full core + backends hygiene, SAFETY comment enforcement across all native backends and test harnesses, claims & evidence verification, provenance & integrity guards, zero-secrets/zero-network surface audit, pure-core dependency boundary verification, duplicate dependency tree audit, and quad-backend native verification (Linux GTK4 native aarch64, Windows Win32, macOS Cocoa cross-target, and pure Mock). Audited after landing CAP-009 GTK4 native drag sessions (`B-1516`), B-1488 RFC, and contract updates in Wave 198. Executed via the `security-audit-core` skill.

**Agent:** Antigravity (Advanced Agentic Coding)

**Date:** 2026-11-14 (Update post-Wave 198)

## Prerequisites (verified green)
- Working tree clean: verified at commit `df755572`.
- `python scripts/check_backlog.py` → 70 rows checked, 0 issues, 0 warnings; archive: 1,372 rows (1,356 done, 16 gated).
- Baseline `cargo check --examples --features gtk-backend` passed cleanly (0 warnings).
- Baseline `cargo test` passed across workspace (0 failed).
- `python scripts/check_all.py` passed (30/30 checks passed).
- `cargo test -p native-gui-core --all-features` passed (467 unit tests, 14 test suites, 14 doc-tests passed, 0 failed).

## Step-by-Step Execution

### 1. Inventory unsafe sites (all backends)
Commands (exact):
```bash
python scripts/check_safety_comments.py
python scripts/check_safety_comments.py --backend cocoa
python scripts/check_safety_comments.py --backend win32
python scripts/check_safety_comments.py --backend gtk
```

Results: All invocations reported **0 violations** (100% compliance).
- `cocoa`: 1 file (`crates/native-gui-cocoa/src/lib.rs`), 100% have adjacent `// SAFETY:` comments.
- `win32`: 4 files (`crates/native-gui-win32/src/{lib.rs, timer.rs, tray.rs, window.rs}`), 100% have adjacent `// SAFETY:` comments.
- `gtk`: 2 files (`crates/native-gui-gtk/src/{lib.rs, drop_paths.rs}`), 100% have adjacent `// SAFETY:` comments.
- `crates/native-gui-core/src/`: 2 `unsafe` blocks in `crates/native-gui-core/src/window_handle.rs` (raw window/display handle borrowing), both strictly preceded by full `// SAFETY:` lifetime rationale; 0 in other modules.
- `crates/native-gui/src/`: 0 `unsafe` blocks or impls (pure safe Rust facade).
- `crates/native-gui-mock/src/`: 0 `unsafe` blocks or impls (pure safe Rust mock).
- `crates/native-gui-host/src/`: 0 `unsafe` blocks or impls (pure safe Rust host).
- Result: 100% of all `unsafe` blocks and impls across all crates have adjacent `// SAFETY:` rationale.

### 2. Full hygiene matrix
Command:
```bash
python scripts/check_all.py
```
Result: **30/30 check(s) passed**.
- `backlog`, `backlog_self_test`: OK (70 rows checked, 0 issues)
- `book`, `book_self_test`, `book_pdf_layout_self_test`: OK (0 issues)
- `mojibake`, `mojibake_self_test`: OK (437 files checked, 0 issues)
- `claims`, `claims_self_test`: OK (40 claims checked, 0 issues)
- `corruption`, `corruption_self_test`: OK (no placeholder signatures found)
- `content_shrink`, `content_shrink_self_test`: OK (10 commits scanned, 0 allow-listed incidents, no content gutting)
- `recover_worktree_self_test`, `archive_backlog_self_test`, `go_live_self_test`: OK
- `skill_parity`, `skill_parity_self_test`, `skill_parity_fixtures`: OK
- `agent_customization`, `agent_customization_self_test`, `agent_customization_fixtures`: OK
- `agent_guidance`, `agent_guidance_self_test`: OK
- `safety_comments`, `safety_comments_gtk`, `safety_comments_win32`: OK
- `example_coverage`: OK
- `book_samples`: OK (199 total, 33 standalone crate-backed, 166 fragments)
- `visual_glitches_self_test`: OK (all 5/5 fixtures passed cleanly)

### 3. Claims & evidence ledger
Command:
```bash
python scripts/check_claims.py
```
Result: **claim ledger: 40 claim(s) checked, 0 issue(s)**.

### 4. Provenance & integrity guards
Commands:
```bash
python scripts/check_corruption.py
python scripts/check_content_shrink.py
```
Result: Clean. Zero placeholder content, zero unapproved deletions.

### 5. Core library surface (no secrets, no network, gated features)
- Verified: Zero network dependencies (`reqwest`, `ureq`, `tokio::net`, `hyper`) in `crates/native-gui-core` and `crates/native-gui`.
- Verified: Zero credentials, API keys, or secret tokens across all crates.
- Audited `std::env::var` usage: only non-test usage is CI headless `autoclose.rs` (`NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS`, `NATIVE_GUI_AUTOCLOSE_MS`), `NATIVE_GUI_QUIET_MOCK` log suppression, and backend test configuration overrides (`NATIVE_GUI_DISABLE_SYSTEM_TRAY`, etc.).
- Feature-gating verified: Native backends are strictly cfg- and feature-gated; Mock remains the zero-cost default backend.
- `cargo test -p native-gui-core --all-features` passed cleanly (467 unit tests, 14 integration suites, 14 doc-tests).

### 6. Dependency & FFI hygiene
Commands:
```bash
cargo tree -p native-gui --duplicates
cargo tree -p native-gui --target all --duplicates
cargo tree -p native-gui-core --duplicates
```
Result: **Zero duplicate dependencies** across the workspace and across all target architectures.
- FFI & Unsafe Contracts: verified matching integration tests exist in `crates/native-gui/tests/`:
  - GTK4 native drag session bridge tested via `test_gtk_native_drag_sessions_suite` (`crates/native-gui-gtk`) and `gtk_drag_and_drop_session_contracts_b1516` (`crates/native-gui/tests/gtk_contracts.rs`).
  - Cocoa AppKit verified via `cargo check --target aarch64-apple-darwin --features cocoa-backend` (PASS) and `cocoa_contracts.rs`.
  - GTK4 Linux native verified via `LIBRARY_PATH=/tmp/lib:$LIBRARY_PATH xvfb-run -a cargo test --no-default-features --features gtk` (PASS).

### 7. Remediation Rows Filed
- None required. All 7 audit dimensions passed with 0 vulnerabilities, 0 regressions, and 0 hygiene issues.

## Summary Status
- **Audit Outcome:** PASS (Clean bill of health).
- **Vulnerabilities Found:** 0 (P0: 0, P1: 0, P2: 0).
- **Backlog Impact:** 0 new tickets required. All security invariants verified intact.
