## Summary

<!-- Briefly describe what this PR changes and why. Reference any issue or backlog ID (e.g. `B-123`). -->

## Scope & Affected Backends

- [ ] Core (`native-gui-core` / `native-gui`)
- [ ] Mock / E2E (`native-gui-mock`)
- [ ] Windows (`native-gui-win32`)
- [ ] Linux (`native-gui-gtk`)
- [ ] macOS (`native-gui-cocoa`)
- [ ] Web (`native-gui-web`)
- [ ] TUI (`native-gui-tui`)
- [ ] Docs / Examples / Tooling

## Verification Checklist

- [ ] `cargo test` and `cargo test --doc` pass locally
- [ ] `cargo test -p native-gui-examples --examples` passes locally
- [ ] `cargo clippy --all-targets -- -D warnings` passes with zero warnings
- [ ] `python3 scripts/check_all.py` passes
- [ ] Cross-compile / native checks run for modified backends (note any `compile-only` or un-run platform cells honestly below)
- [ ] Screenshots / visual regression updated if UI layout or visuals changed (inspect before/after PNGs)

## Platform Testing Notes

- **Linux (GTK4):**
- **Windows (Win32):**
- **macOS (Cocoa):**
- **Web / TUI:**
