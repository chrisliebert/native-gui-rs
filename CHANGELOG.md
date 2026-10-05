# Changelog

All notable changes to this project are documented in this file. Format based on Keep a Changelog.

## [Unreleased]

### Added (Marketing & Adoption)
- Comprehensive marketing refresh: updated README.md with hero, competitive comparison table, GitHub Sponsors badge, and direct links to new assets.
- Populated ADOPTERS.md with initial internal production usage (nrg Builder, Paint, CSV Editor).
- New public one-pager `docs/why-nrg.md` and `docs/success-stories.md`.
- Refreshed press-release.md, launch-blog-post.md, donations-and-sponsorship.md, marketing-launch-kit.md, business/README.md, tutorial.md.
- Created `docs/marketing/social-threads.md` with ready-to-post Twitter/LinkedIn threads and email sequence.
- Updated business and docs navigation to highlight adoption, Assurance, and social proof.
- All changes pass `python scripts/check_all.py` (backlog, mojibake, corruption, claims, skill parity, book, etc.).

### Fixed
- Restored the WYSIWYG builder application (B-884): commit `9c14dea` had replaced the real bodies of `apps/nrg-builder/src/main.rs` (615 to 15 lines), `apps/nrg-examples/examples/gui_wysiwyg_editor.rs` (1664 to 13), `apps/nrg-examples/examples/mock_wysiwyg_editor.rs` (973 to 17) and `book/part-5-case-studies/ch-32-wysiwyg-builder.md` (385 to 12) with stubs that claimed the logic had moved into a reusable `nrg_builder` library — no logic was moved anywhere, and the added `apps/nrg-builder/src/lib.rs` did not compile (9x E0433 `taffy`), so `cargo test` and `cargo check --examples` both exited 101. The sources are restored from the pre-corruption revision and the orphan lib target is gone; the intended library extraction is tracked as B-886 and the gutted book chapter as B-885.
- Skill-tree drift (B-849): `.agents/skills/` (the runtime-discovered copy) and `.github/skills/` (the mirror) are now byte-identical again.

(Previous entries omitted for brevity — full history available in git log.)
