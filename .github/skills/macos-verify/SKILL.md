---
name: macos-verify
description: 'Verify macOS/Cocoa changes in native-gui-rs from any host, including Windows and Linux without a Mac. Use for checking Cocoa backend work before CI: cross-compiling with `cargo check --target aarch64-apple-darwin`, `--examples --features cocoa-backend`, interpreting deprecation-warning noise, knowing which cells are CI-only (MATRIX-006/MATRIX-007, mock-macos, cocoa-macos), or answering "does my macOS change compile / what can I not verify locally".'
argument-hint: '(none — runs the macOS verification lanes)'
---

# Verify macOS (Cocoa) Work From Any Host

Runs every macOS verification lane that is possible without a Mac, states honestly what remains unverified, and names the CI cell that will cover the rest. **Do not ask the user questions — run, report, and flag gaps.**

## What is and is not verifiable off-Mac

| Lane | Off-Mac (Windows/Linux) | macOS host | CI (`macos-latest`) |
|---|---|---|---|
| Type-check Cocoa lib | ✅ cross-target `cargo check` | ✅ | ✅ |
| Type-check examples | ✅ cross-target `cargo check --examples` | ✅ | ✅ |
| Mock test suite | ✅ host | ✅ | ✅ (`mock-macos`) |
| Linking/frameworks | ❌ | ✅ | ✅ |
| Runtime behavior/events/layout | ❌ | ✅ | ⚠️ compile-only today |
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

- Compiles the `#[cfg(target_os = "macos")]` module (`src/backend/macos_cocoa.rs`) and all macOS-gated deps without linking — that is why it works from Windows (verified on `aarch64-pc-windows-msvc`, exit 0; repeat runs are cached and finish in ~1s).
- Catches: type errors, missing/renamed AppKit methods, trait-impl gaps, use-after-move in the backend code.
- Misses: link errors (frameworks), Objective-C runtime issues, anything behind `NSApplication` at runtime.

**PowerShell exit-code tip (verified):** piping cargo output through `Select-Object` can mask the real exit code in tool wrappers — append `; Write-Host "EXIT=$LASTEXITCODE"` to read cargo's true result, and remember `2>$null` hides errors (never use it when diagnosing).

## Step 3 — Cross-check the examples

```powershell
cargo check --target aarch64-apple-darwin --examples --features cocoa-backend
```

Mirrors the CI `cocoa-macos` "Check examples" step. If the `platform_backend.rs` macOS arm is missing, examples fall back to non-native `main()`s and this still passes — inspect the change rather than trusting the check alone.

## Step 4 — Host regression suite (always)

```powershell
cargo test            # or: cargo nextest run --profile ci
cargo check --examples
```

Mock behavior is the shared contract; a Cocoa change must never alter it. Follow the `test-matrix` skill for platform-specific GTK/Win32 cells when shared code changed.

## Step 5 — Lint awareness (informational, not a gate yet)

```powershell
cargo clippy --target aarch64-apple-darwin --lib --features cocoa-backend
```

**Verified 2026-09-12 (post-B-178):** the module-scoped `#![allow(deprecated)]` removed the 174 deprecation errors. The lane still fails on ~12 upstream `objc` `sel_impl` `unexpected_cfgs` diagnostics — re-verified locally: `-D warnings` → exit 101 (12 errors), `-D warnings -A unexpected_cfgs` → exit 0. Tracker: backlog B-177. Treat cross-clippy as informational until CI adopts the flag or the objc2 migration lands.

**Update 2026-09-12 19:27 UTC (B-178 landed):** `macos_cocoa.rs` now scopes `#![allow(deprecated)]`, so the 174-error deprecation wall is gone from the `-D warnings` lane; what remains is ~12 `unexpected_cfgs` diagnostics from `objc` 0.2's `sel_impl!` expansion (upstream macro span). Adding `-A unexpected_cfgs` after `--` makes the lane exit 0 (measured): `cargo clippy --target aarch64-apple-darwin --lib --features cocoa-backend -- -D warnings -A unexpected_cfgs`. CI decision tracked in B-177.

When reading cross-target output, separate noise from signal:
- Known noise: `objc` `sel_impl` `unexpected_cfgs` diagnostics from macro expansion (B-177), plus any residual `cocoa`/`objc` deprecation warnings outside `macos_cocoa.rs` (its module-scoped allow covers only that file).
- New non-noise warnings/errors: real findings, fix them.

## Step 6 — CI cells that remain authoritative

- `mock-macos`: `cargo nextest run --profile ci`; `cargo check --examples`; clippy (default features) on `macos-latest`.
- `cocoa-macos` (`MATRIX-007`, compile-only L0): `cargo nextest run --profile ci --no-default-features --features cocoa-backend`; `cargo check --examples --features cocoa-backend`; clippy.
- L4 visuals: `bash scripts/capture_macos_screenshots.sh` — macOS host only, requires the Cocoa backend to render real windows first.

## Report format

End with a table plus explicit unverified items:

| Lane | Command | Result |
|---|---|---|
| Cross-target lib | `cargo check --target aarch64-apple-darwin --lib --features cocoa-backend` | pass/fail |
| Cross-target examples | `cargo check --target aarch64-apple-darwin --examples --features cocoa-backend` | pass/fail |
| Host tests | `cargo test` | pass/fail |
| Host examples | `cargo check --examples` | pass/fail |
| Cross clippy (-D warnings) | `cargo clippy --target aarch64-apple-darwin --lib --features cocoa-backend -- -D warnings` | fails on upstream `objc` `unexpected_cfgs`; exits 0 with `-A unexpected_cfgs` (B-177) |

Then: **Unverified:** linking, runtime events/layout, VoiceOver — covered only by a live macOS host or the `cocoa-macos` CI cell. **Next action:** one line.
