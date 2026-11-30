# Go-Live Checklist

This document tracks final steps before making the `github.com/chrisliebert/native-gui-rs` repository public.

## Repository Settings
- [ ] Change visibility to **Public** (Settings → Danger Zone)
- [ ] Add topics: `rust`, `gui`, `native`, `win32`, `gtk4`, `cocoa`, `tui`, `wasm`, `desktop`
- [ ] Update repository description: "Native GUI library for Rust — genuine Win32, GTK4, and Cocoa controls with Mock, TUI, and Web backends. MIT licensed."
- [ ] Enable Discussions (optional, for community)
- [ ] Confirm branch protection on `main` (if desired)

## Content Polish
- [x] Scan for secrets, personal notes, or internal-only files (none found)
- [x] Removed internal notes (`memories/`, `.copilot-tracking/`)
- [x] Removed development scripts from `scratch/`
- [x] Added `scratch/`, `memories/`, `.copilot-tracking/` to `.gitignore`
- [ ] Remove remaining binary screenshot diffs under `scratch/gallery_diff/` (optional; already gitignored)
- [ ] Review README for clarity and first-impression quality
- [x] Ensure all screenshot links resolve (checked 2026-11-30: every image and relative link in the README and docs resolves)
- [ ] Confirm LICENSE is accurate and excludes the commercial book
- [ ] Verify CONTRIBUTING.md and issue/PR templates are ready

## After Public
- [ ] Post launch announcement (r/rust, Hacker News, Discord, Twitter/X)
- [ ] Monitor first issues and PRs
- [x] Add a `CODE_OF_CONDUCT.md` (in the repo root)
- [ ] Track stars/forks as social proof for the upcoming book

---

*Generated for the public launch of native-gui.*
