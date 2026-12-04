---
name: security-audit-core
description: 'Perform a focused security, hygiene, and integrity audit of the Native GUI core library and backends: enforce SAFETY comments on all unsafe blocks/impls, run the full hygiene matrix (check_all.py), verify claims/evidence, corruption/shrink guards, FFI boundaries, and absence of secrets/network in core; produce remediation rows in $NATIVE_GUI_PLANNING_DIR/backlog.md.'
argument-hint: '[scope, e.g. "full core + backends", "win32 unsafe sweep", "post-FFI change"]'
---

# Security Audit — Core Library Skill

Executes a disciplined, repeatable security, hygiene, and provenance audit of the shared core (`crates/native-gui-core`, `crates/native-gui`) and the four backends (Mock is always present; native backends are feature- and cfg-gated). The audit is additive to the normal dev-cycle; it is the required gate after any change that touches `unsafe`, FFI, dependency surfaces, or generated artifacts.

## When to Use

- Before landing any backend change that adds, moves, or edits an `unsafe { ... }` or `unsafe impl`.
- After any workspace split, crate rename, or large refactor that could affect hygiene surfaces.
- As the explicit "security audit the core library" task (the prompt that produced this skill).
- Periodically (e.g., at the start of a dev-cycle Phase 0 or after a wave that touched native code).

## Prerequisites (must be green before starting)

1. Working tree clean (`git status --porcelain` empty).
2. `python scripts/check_backlog.py` reports 0 issues.
3. Baseline `cargo test` and `cargo check --examples` pass.
4. `python scripts/check_all.py` passes (or note the exact failing checks).

## Step-by-Step Audit Workflow

1. **Inventory unsafe sites (all backends)**
   - Run: `python scripts/check_safety_comments.py` (scans every backend tree `crates/<name>/src/**/*.rs`).
   - Also run the three explicit forms:
     - `python scripts/check_safety_comments.py --backend cocoa`
     - `python scripts/check_safety_comments.py --backend win32`
     - `python scripts/check_safety_comments.py --backend gtk`
   - Every `unsafe {` or `unsafe impl` must be immediately preceded by a single-line `// SAFETY: <rationale>` (no blank line, no intervening attribute).
   - Fix: add the comment (never suppress). Re-run the checker until clean.
   - Record the exact command + output in the backlog row.

2. **Run the full hygiene matrix**
   - `python scripts/check_all.py`
   - This includes: backlog, book, mojibake, corruption, content-shrink, claims, example coverage, skill parity, customization lint, SAFETY comments, DX metrics.
   - Any failure becomes a P0/P1 row.

3. **Claims & evidence ledger**
   - `python scripts/check_claims.py`
   - Every `supported` row must have runtime-backed evidence (not just "we think it works").
   - Falsified or drifted claims → immediate B-nnn + ledger update.

4. **Provenance & integrity guards (B-884/B-888/B-895)**
   - `python scripts/check_corruption.py`
   - `python scripts/check_content_shrink.py`
   - If either flags files, run the repair tool once:
     - `python scripts/recover_worktree.py --auto`
   - Re-run both guards. Never commit while a writer is live.

5. **Core library surface (no secrets, no network, gated features)**
   - Grep the core + backends for `std::env::var`, `reqwest`, `ureq`, `tokio::net`, credential strings, hard-coded keys, etc. (none are allowed in core).
   - Verify feature gates: native backends must not compile without their feature; Mock must remain the default.
   - Run: `cargo test -p native-gui-core --all-features` and the per-backend cross-target checks that the host supports.

6. **Dependency & FFI hygiene**
   - `cargo tree -p native-gui --duplicates` (look for multiple versions of the same crate).
   - For any new `unsafe` or FFI call, ensure a matching contract test exists (see `crates/native-gui/tests/*_contracts.rs`).
   - Rebuild with the exact CI feature sets that the hygiene job uses.

7. **File remediation rows**
   - Every gap becomes a new row in `$NATIVE_GUI_PLANNING_DIR/backlog.md` (P0 for red CI/hygiene, P1 for missing evidence or SAFETY, P2 for documentation drift).
   - Use the same shape as earlier security-audit rows (search `$NATIVE_GUI_PLANNING_DIR/backlog.md` and `$NATIVE_GUI_PLANNING_DIR/backlog-archive.md` for "security audit").

8. **Close the audit**
   - Re-run `python scripts/check_all.py` and the three SAFETY invocations.
   - Write the date, scope, commands run and any new lessons in the backlog row's Notes / Result column and in the PR description. `memories/` is gitignored, so don't keep audit notes there.
   - Mark the backlog row `done` with the exact commands and exit codes.

## Quality Gates (must all be green to close)

- `check_safety_comments.py` (default + each `--backend`) → 0 violations.
- `check_all.py` → 27/27 (or the current total).
- `check_claims.py` → 0 issues.
- `check_corruption.py` and `check_content_shrink.py` → clean (or only known allow-listed items).
- `cargo test` (Mock) and the host-supported native `cargo check --features <backend>` pass.
- No new secrets, network, or unguarded FFI introduced.

## Common Decision Points

- **New unsafe block appears**: must have adjacent `// SAFETY:` before the PR can merge. If the rationale is complex, also add a contract test.
- **Checker reports a wrapped comment**: treat exactly like a missing comment; the rule is "the line immediately above `unsafe` must start with `// SAFETY:`".
- **Legacy single-file fallback vs crate tree**: the checker prefers the crate `src/` tree; the legacy path is only for pre-split layouts.
- **Host cannot compile a backend**: still run the checker on the sources that exist; note the cross-target verification gap in the row and leave the runtime evidence host-gated.
- **Live writer detected**: stop, wait for quiescence, then run the recover tool at most once. Never trade edits with a concurrent destructive session.

## Verification Commands (copy-paste)

```powershell
# Full matrix (Windows example)
python scripts/check_all.py
python scripts/check_safety_comments.py
python scripts/check_safety_comments.py --backend win32
python scripts/check_claims.py
python scripts/check_corruption.py
python scripts/check_content_shrink.py

cargo test
cargo check --examples
cargo check --features windows-backend --lib
```

On macOS/Linux substitute the appropriate `--backend` / feature flag.

## Related Customizations & Next Steps

- Keep `AGENTS.md` "Gotchas" and "Conventions" sections in sync with any new SAFETY or hygiene rule.
- After a large unsafe/FFI change, consider a follow-up `technical-review` scoped to the affected subsystem.
- The `screenshot-review` skill (Part A) decides which native evidence lanes are runnable on the current host.
- After every run, record the results in the backlog row and the PR description, not in a separate notes file.

## Example Prompts That Invoke This Skill

- "security audit the core library"
- "run the full SAFETY + hygiene sweep after the new tray FFI"
- "audit win32 unsafe sites and produce remediation rows"

This skill is workspace-scoped and produces a complete, evidence-backed remediation set plus an updated memory record. It never claims to have runtime evidence on a host that cannot execute the native backend.
