# 2026-12-05 stripped-profile size run (Windows 11 on ARM64)

Raw output for the stripped-executable sizes that
[v1-startup-and-binary-size-benchmarks.md](../../v1-startup-and-binary-size-benchmarks.md)
and [benchmark-results.md](../../benchmark-results.md) quote.

- **Run:** 2026-12-05, about 11:30-11:50 AM PST (19:30-19:50 UTC)
- **Host:** Snapdragon X Elite X1E78100, Windows 11 ARM64 (build 26300). Background
  processes were not logged; executable sizes do not depend on load.
- **Toolchain and source:** Rust 1.94.1, commit `6686a7cb`, scripts run from Git Bash.

| File | Command |
|---|---|
| `measure_binary_size.txt` | `bash scripts/measure_binary_size.sh` (default `release` profile, not stripped) |
| `profile_sizes.txt` | `cargo build --profile release-small --example gui_widget_window --features windows-backend`, then the same with `--profile release-fast` |
| `size_probe.txt` | `tools/size-probe/measure.py --profile all` (the script behind `tools/size-probe/measure.sh`) |
| `measure_memory.txt` | `bash scripts/measure_memory.sh` (prints `private_bytes=` on Windows) |

`release-small` and `release-fast` both set `lto = "fat"`, `codegen-units = 1`,
`panic = "abort"` and `strip = true`; they differ in `opt-level` (`s` and `3`).
`release-fast` is the profile shown in section 4.4 of the size audit.

Cargo's `Compiling`, `Finished` and `Running` progress lines were removed from the
logs; nothing else was changed.
