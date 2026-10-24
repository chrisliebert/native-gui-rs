# Security Audit — Core Library (2026-10-23)

**Scope:** Full core + backends hygiene, SAFETY comment enforcement across all native backends and test harnesses, claims & evidence verification, provenance & integrity guards, zero-secrets/zero-network surface audit, pure-core dependency boundary verification, trait inventory contract synchronization, and cross-target native verification (Linux GTK, Windows Win32 via `x86_64-pc-windows-gnu`, macOS Cocoa via `aarch64-apple-darwin`). Executed via the `security-audit-core` skill.

**Agent:** Antigravity (Advanced Agentic Coding)

**Date:** 2026-10-23

## Prerequisites (verified green)
- Working tree clean / reviewable changes strictly documented.
- `python scripts/check_backlog.py` → 0 issues (pre-existing warnings on duplicate archive IDs tolerated).
- Baseline `cargo check --examples` passed in ~4s.
- Baseline `cargo test` passed across workspace (0 failed).
- `python scripts/check_all.py` passed (26/26 checks passed).
- `cargo test -p native-gui-core --all-features` passed (608 tests passed, 0 failed).

## Step-by-Step Execution

### 1. Inventory unsafe sites (all backends)
Commands (exact):
```bash
python scripts/check_safety_comments.py
python scripts/check_safety_comments.py --backend cocoa
python scripts/check_safety_comments.py --backend win32
python scripts/check_safety_comments.py --backend gtk
```

Results: All four invocations reported **0 violations**.
- `cocoa`: 1 file (`crates/native-gui-cocoa/src/lib.rs`), 331 `unsafe` sites, all have adjacent `// SAFETY:` comments.
- `win32`: 4 files (`crates/native-gui-win32/src/{lib.rs, timer.rs, tray.rs, window.rs}`), 809 total `unsafe` sites (769 lib, 3 timer, 34 tray, 3 window), all have adjacent `// SAFETY:` comments.
- `gtk`: 1 file (`crates/native-gui-gtk/src/lib.rs`), 12 `unsafe` sites, all have adjacent `// SAFETY:` comments.
- `crates/native-gui-core/src/`: **0 `unsafe` blocks or impls** (pure safe Rust core).
- `crates/native-gui/src/`: **0 `unsafe` blocks or impls** (pure safe Rust facade).
- `crates/native-gui-mock/src/`: **0 `unsafe` blocks or impls** (pure safe Rust mock).
- `crates/native-gui-host/src/`: **0 `unsafe` blocks or impls** (pure safe Rust host).
- **Proactive Test/Bench Sweep:** Added single-line adjacent `// SAFETY:` comments to test and benchmark harness blocks:
  - `crates/native-gui/benches/memory_footprint.rs`: `CountingAllocator` GlobalAlloc implementation.
  - `crates/native-gui/tests/cocoa_contracts.rs`: ObjC runtime AppKit window/view queries (lines 248, 417).
  - `apps/native-gui-examples/tests/win32_runtime_evidence.rs`: Win32 test-window event loop teardown message.
  - Result: 100% of all `unsafe` blocks and impls across all crates and tests now have adjacent `// SAFETY:` comments.

### 2. Full hygiene matrix
Command:
```bash
python scripts/check_all.py
```
Result: **26/26 check(s) passed**.
- backlog, backlog_self_test: OK (0 issues)
- book, book_self_test: OK (0 issues)
- mojibake, mojibake_self_test: OK (399 files checked, 0 issues)
- claims, claims_self_test: OK (40 claims checked, 0 issues)
- corruption, corruption_self_test: OK (no placeholder signatures)
- content_shrink, content_shrink_self_test: OK (10 commits scanned, 0 allow-listed incidents, no content gutting)
- recover_worktree_self_test, archive_backlog_self_test, go_live_self_test: OK
- skill_parity, skill_parity_self_test, skill_parity_fixtures: OK
- agent_customization, agent_customization_self_test, agent_customization_fixtures: OK
- safety_comments, safety_comments_gtk, safety_comments_win32: OK
- example_coverage: OK
- book_samples: OK (196 total, 34 standalone crate-backed, 162 fragments)

### 3. Claims & evidence ledger
Command:
```bash
python scripts/check_claims.py
```
Result: **40 claim(s) checked, 0 issue(s)**.
All claims in `docs/quality/claim-evidence-ledger.md` conform to the strict schema and are backed by existing runtime evidence paths.

### 4. Provenance & integrity guards
Commands:
```bash
python scripts/check_corruption.py
python scripts/check_content_shrink.py
```
- Corruption: **OK** (no placeholder-content signatures found).
- Content-shrink: **OK** (10 commits scanned, 0 allow-listed incidents, no mass line shrinkage).

### 5. Core library surface (no secrets, no network, gated features)
Findings:
- **Network access:** ZERO network libraries or calls in `crates/native-gui-core/` and `crates/native-gui/` (only mock test hyperlink URLs).
- **Credentials & secrets:** ZERO hard-coded tokens, keys, passwords, bearer strings, or credentials.
- **Environment variables:** Only the intentional `Autoclose::from_env()` in `crates/native-gui-core/src/autoclose.rs` (checking `NATIVE_GUI_<APP>_AUTOCLOSE_MS` and `NATIVE_GUI_EXAMPLE_AUTOCLOSE_MS` for automated test/capture run timeout bounds).
- **Dependency boundary:** `crates/native-gui-core/Cargo.toml` has **zero external dependencies by default** (only optional `serde` / `serde_json` behind the opt-in `serde` feature). Verified via `cargo tree -p native-gui-core` which yields a single leaf node.
- **Trait inventory contract synchronization:** Verified via `cargo test -p native-gui-core backend_inventory_matches_declarations_and_group_totals` (green).
- **Test execution under `--all-features`:**
  `cargo test -p native-gui-core --all-features` $\to$ **608 tests passed, 0 failures** (453 unit, 16 flex, 14 grid, 5 integration, 7 robustness, 27 sizing, 18 tree, 13 wrap, 8 row_delta, 42 transactional_setters, 10 doc tests).

### 6. Dependency & FFI hygiene
Commands:
```bash
cargo tree -p native-gui --duplicates
cargo check --features gtk -p native-gui && cargo check --features gtk --examples
cargo check --target x86_64-pc-windows-gnu -p native-gui-win32
cargo check --target x86_64-pc-windows-gnu --features win32 -p native-gui
cargo check --target aarch64-apple-darwin --lib --features cocoa
cargo check --target aarch64-apple-darwin --examples --features cocoa
cargo check --target aarch64-apple-darwin --tests --features cocoa
```
Findings:
- **Duplicate dependencies:** 0 duplicate crates in `native-gui`, `native-gui-core`, or `native-gui-mock`.
- **GTK backend compilation:** Linux host compilation of `native-gui` and examples with `--features gtk` passed cleanly (exit code 0).
- **Win32 cross-target compilation:** Verified clean with exit code 0 on `x86_64-pc-windows-gnu` for both `native-gui-win32` and `native-gui --features win32`.
- **macOS Cocoa cross-target compilation:** Verified clean with exit code 0 on `aarch64-apple-darwin` for library, examples, and tests.

### 7. Remediation & Lessons Learned
- **Exhaustive SAFETY Comment Coverage:** While `scripts/check_safety_comments.py` scans `crates/<name>/src/**/*.rs`, applying adjacent `// SAFETY:` rationale to benchmark harnesses (`benches/memory_footprint.rs`) and test harness FFI blocks (`tests/cocoa_contracts.rs`, `win32_runtime_evidence.rs`) ensures zero unannotated unsafe sites exist anywhere in the `crates/` repository.

