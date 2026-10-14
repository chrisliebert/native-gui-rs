# Security Audit — Core Library (2026-10-14)

**Scope:** Full core + backends hygiene, SAFETY comment enforcement across all native backends, claims & evidence verification, provenance & integrity guards, zero-secrets/zero-network surface audit, pure-core dependency boundary verification, trait inventory contract synchronization, and cross-target native verification. Executed via the `security-audit-core` skill.

**Agent:** Antigravity (Advanced Agentic Coding)

**Date:** 2026-10-14

## Prerequisites (verified green)
- Working tree clean / reviewable changes strictly documented.
- `python scripts/check_backlog.py` → 0 issues (pre-existing warnings tolerated).
- Baseline `cargo check --examples` passed.
- Baseline `cargo test` (208+ passed across workspace).
- `cargo test -p native-gui-core --all-features` passed (539 tests passed, 0 failed).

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
- `cocoa`: 1 file (`crates/native-gui-cocoa/src/lib.rs`), all `unsafe` blocks and impls have adjacent `// SAFETY:` comments.
- `win32`: 4 files (`crates/native-gui-win32/src/{lib.rs, timer.rs, tray.rs, window.rs}`), all `unsafe` blocks and impls have adjacent `// SAFETY:` comments.
- `gtk`: 1 file (`crates/native-gui-gtk/src/lib.rs`), all `unsafe` blocks and impls have adjacent `// SAFETY:` comments.
- `crates/native-gui-core/src/`: **0 `unsafe` blocks or impls** (pure safe Rust core).
- `crates/native-gui/src/`: **0 `unsafe` blocks or impls** (pure safe Rust facade).
- `crates/native-gui-mock/src/`: **0 `unsafe` blocks or impls** (pure safe Rust mock).

### 2. Full hygiene matrix
Command:
```bash
python scripts/check_all.py
```
Result: **25/25 check(s) passed**.
- backlog, backlog_self_test: OK (0 issues)
- book, book_self_test: OK (0 issues)
- mojibake, mojibake_self_test: OK (314 files checked, 0 issues)
- claims, claims_self_test: OK (38 claims checked, 0 issues)
- corruption, corruption_self_test: OK (no placeholder signatures)
- content_shrink, content_shrink_self_test: OK (10 commits scanned, 0 allow-listed incidents, no content gutting)
- recover_worktree_self_test, archive_backlog_self_test, go_live_self_test: OK
- skill_parity, skill_parity_self_test, skill_parity_fixtures: OK
- agent_customization, agent_customization_self_test, agent_customization_fixtures: OK
- safety_comments, safety_comments_gtk, safety_comments_win32: OK
- example_coverage: OK

### 3. Claims & evidence ledger
Command:
```bash
python scripts/check_claims.py
```
Result: **38 claim(s) checked, 0 issue(s)**.
All claims in `docs/quality/claim-evidence-ledger.md` conform to the strict schema and are backed by existing evidence paths.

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
- **Network access:** ZERO network libraries or calls in `crates/native-gui-core/` and `crates/native-gui/`.
- **Credentials & secrets:** ZERO hard-coded tokens, keys, passwords, or bearer strings.
- **Dependency boundary:** `crates/native-gui-core/Cargo.toml` has **zero external dependencies by default** (only optional `serde` / `serde_json` behind the opt-in `serde` feature). Verified via `cargo tree -p native-gui-core` which yields a single leaf node.
- **Trait inventory contract synchronization:**
  Updated `crates/native-gui-core/src/ui.rs` doc comments and group tables to match current method declarations:
  Backend 150 methods + 1 associated type + 1 supertrait fn = 152 trait items.
  `Canvas, GPU & displays` method group updated to 10 items (reflecting `metal_canvas_handle`).
- **Test execution under `--all-features`:**
  `cargo test -p native-gui-core --all-features` $\to$ **539 tests passed, 0 failures** (432 unit, 16 flex, 14 grid, 5 integration, 7 robustness, 27 sizing, 15 tree, 13 wrap, 10 doc tests).

### 6. Dependency & FFI hygiene
Commands:
```bash
cargo tree -p native-gui --duplicates
cargo test -p native-gui-win32 --lib
cargo test -p native-gui-examples --features windows-backend --test win32_runtime_evidence
cargo check --target aarch64-apple-darwin --lib/--examples --features cocoa
```
Findings:
- **Duplicate dependencies:** 0 duplicate crates in `native-gui`, `native-gui-core`, or `native-gui-mock`.
- **Win32 unit tests:** 106 passed, 0 failed.
- **Win32 runtime evidence:** 4 passed, 0 failed (sub-6.5ms filter latency).
- **macOS cross-target compilation:** Verified clean with 0 errors across lib and examples.

### 7. Remediation & Lessons Learned
- **Inventory Doc Synchronization:** When adding new methods to the `Backend` trait (e.g. `set_placeholder_text` or `metal_canvas_handle`), the trait documentation counts and subsystem group table in `crates/native-gui-core/src/ui.rs` must be atomically updated so that `backend_inventory_matches_declarations_and_group_totals` remains green across all test configurations.
