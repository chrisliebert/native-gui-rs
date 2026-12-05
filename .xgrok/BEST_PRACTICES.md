# Best Practices (Project-Aware)

Stack signals: **Cargo**  
Languages: **Rust**

## For Humans + Grok
- Small, reviewable changes.
- Tests for non-trivial logic.
- Document public entrypoints and env vars in README.
- Keep AGENTS.md in sync when layout/commands change.

## Stack Notes



- `cargo fmt` / clippy mindset; no unwrap in production paths without reason.
