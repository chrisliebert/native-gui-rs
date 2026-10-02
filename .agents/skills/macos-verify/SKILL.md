---
name: macos-verify
description: 'Verify macOS/Cocoa changes in native-gui-rs from any host, including Windows and Linux without a Mac. Use for checking Cocoa backend work before CI: cross-compiling with `cargo check --target aarch64-apple-darwin` (lib, examples, and tests all run off-Mac since B-452), interpreting deprecation-warning noise, which cells are CI-only (MATRIX-006/MATRIX-007, mock-macos, cocoa-macos), or answering "does my macOS change compile / what can I not verify locally".'
argument-hint: '(none — runs the macOS verification lanes)'
---

# Verify macOS (Cocoa) Work From Any Host

Runs every macOS verification lane that is possible without a Mac, states honestly what remains unverified, and names the CI cell that will cover the rest. **Do not ask the user questions — run, report, and flag gaps.**

Use `docs/backlog.md` for active/claimable work and `docs/archive/backlog-archive.md` for completed history only; never infer that an archived row is open. ObjC2 modernization is the first strategic Cocoa priority after active P0 blockers. For dependency selection or migration work, use [macos-dev](../macos-dev/SKILL.md) and verify current upstream releases rather than relying on version notes below.

## What is and is not verifiable off-Mac

| Lane | Off-Mac (Windows/Linux) | macOS host | CI (`macos-latest`) |
|---|---|---|---|
| Type-check Cocoa lib | ✅ cross-target `cargo check` | ✅ | ✅ |
| Type-check examples/tests | ✅ cross-target `cargo check` (B-452) | ✅ | ✅ |
| Mock test suite | ✅ host | ✅ | ✅ (`mock-macos`) |
| Linking/frameworks | ❌ | ✅ | ✅ |
| Runtime behavior/events/layout | ❌ | ✅ | ⚠️ headless bridge tests only (no windows) |
| Screenshots (L4) | ❌ | ✅ `scripts/capture_macos_screenshots.sh` | — |

Never report "works on macOS" from a compile check — say "type-checks for `aarch64-apple-darwin`; runtime unverified".

## Step 1 — Ensure the cross target exists

```powershell
rustup target list --installed          # expect aarch64-apple-darwin
rustup target add aarch64-apple-darwin  # if missing
# optional Intel parity: rustup target add x86_64-apple-darwin
```

## Step 2 — Cross-check the library (the core lane)

```powershell
cargo check --target aarch64-apple-darwin --lib --features cocoa-backend
cargo check --target aarch64-apple-darwin --lib           # default features
```

- Compiles the `#[cfg(target_os = "macos")]` module (`src/backend/macos_cocoa.rs`) and all macOS-gated deps without linking — that is why it works from Windows (re-verified 2026-09-18 on `aarch64-pc-windows-msvc`, rustc 1.94.1, exit 0; repeat runs are cached and finish in ~1s).
- Catches: type errors, missing/renamed AppKit methods, trait-impl gaps, use-after-move in the backend code.
- Misses: link errors (frameworks), Objective-C runtime issues, anything behind `NSApplication` at runtime.

**PowerShell exit-code tip (verified):** piping cargo output through `Select-Object` can mask the real exit code in tool wrappers — append `; Write-Host "EXIT=$LASTEXITCODE"` to read cargo's true result, and remember `2>$null` hides errors (never use it when diagnosing).

## Step 3 — Cross-check the examples and tests (works off-Mac; B-452 resolved)

```powershell
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
cargo check --target aarch64-apple-darwin --tests --features cocoa-backend
```

**Fixed by B-452 (2026-09-18):** Criterion moved behind the optional `bench`
feature, so the `--examples`/`--tests` dependency graphs no longer pull `alloca`
(its build script compiled a C shim and needed a Darwin `cc`, exit 101 off-Mac).
Both lanes now run on Windows/Linux hosts; linking and runtime stay Mac/CI
(`cocoa-macos`) concerns. If the `platform_backend.rs` macOS arm is missing,
examples fall back to non-native `main()`s and the check still passes — inspect
the change rather than trusting it alone.

## Step 4 — Host regression suite (always)

```powershell
cargo test            # or: cargo nextest run --profile ci
cargo check --examples
```

Mock behavior is the shared contract; a Cocoa change must never alter it. Follow the `test-matrix` skill for platform-specific GTK/Win32 cells when shared code changed.

## Step 5 — Lint gate

```powershell
cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings
```

**Historical verification (2026-09-18; re-run on the current tree):** the lane passed with B-177/B-452's lint workaround. `macos_cocoa.rs` scopes `#![allow(deprecated)]` for legacy bindings and `Cargo.toml` declares the upstream `cargo-clippy` cfg value. This only suppresses lint noise; it is not an ObjC2 migration. Keep the warning workaround only as needed while completing the higher-priority migration. Re-verify after dependency or lint changes.

When reading cross-target output, separate noise from signal:
- Known noise: residual `cocoa`/`objc` deprecation warnings outside `macos_cocoa.rs` (its module-scoped allow covers only that file). The `sel_impl` `unexpected_cfgs` noise is suppressed by the `Cargo.toml` check-cfg entry — if it reappears, the lints table was probably removed.
- New non-noise warnings/errors: real findings, fix them.

## Step 6 — CI cells that remain authoritative

- `mock-macos`: `cargo nextest run --profile ci`; `cargo check --examples`; clippy (default features) on `macos-latest`.
- `cocoa-macos` (`MATRIX-007`, L0–L2 headless): `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo test --features cocoa-backend` (headless unit/bridge suite + doctests, B-463); `cargo check --examples --features cocoa-backend`; clippy.
- L4 visuals: `bash scripts/capture_macos_screenshots.sh` — macOS host only, requires the Cocoa backend to render real windows first.
- Screenshot-lane verification (Mac only): `python scripts/crop_macos_screenshots.py` audits which assets are tight vs defective (needs `pillow`+`numpy`); the hardened `scripts/capture_macos_screenshots.sh` validates every new PNG against the window bounds (`sips`, 1x/2x, 3% tolerance) and deletes mismatches; finish with `python scripts/update_screenshot_gallery.py --verify`. The 18 known-defective assets and the re-capture loop live in `docs/platforms/macos.md` section 6.

## Report format

End with a table plus explicit unverified items:

| Lane | Command | Result |
|---|---|---|
| Cross-target lib | `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` | pass/fail |
| Cross-target examples | `cargo check --target aarch64-apple-darwin --examples --features cocoa-backend` | pass off-Mac (B-452) |
| Cross-target tests | `cargo check --target aarch64-apple-darwin --tests --features cocoa-backend` | pass off-Mac (B-452) |
| Host tests | `cargo test` | pass/fail |
| Host examples | `cargo check --examples` | pass/fail |
| Cross clippy (-D warnings) | `cargo clippy --target aarch64-apple-darwin --all-targets --features cocoa-backend -- -D warnings` | pass (B-177) |

Then: **Unverified:** linking, runtime events/layout, VoiceOver — covered only by a live macOS host or the `cocoa-macos` CI cell. **Next action:** one line.
