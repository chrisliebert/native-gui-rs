# Security Policy

## Supported Versions

| Version | Supported |
|---|---|
| `1.0.x` | Yes |
| `< 1.0` | No |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues, pull requests, or discussions.

Instead, please report suspected vulnerabilities privately:

1. Use [GitHub Security Advisories](https://github.com/chrisliebert/native-gui-rs/security/advisories/new) ("Report a vulnerability") on this repository, **or**
2. If you cannot use GitHub Security Advisories, contact the maintainer privately via the repository owner's GitHub profile (`@chrisliebert`).

Please include:
- Affected crate(s), backend(s) (`win32`, `gtk`, `cocoa`, `web`, `tui`, `mock`), and version/commit
- OS and architecture
- Minimal reproduction steps or proof-of-concept

We aim to acknowledge reports within 72 hours and provide an initial remediation assessment or advisory timeline within 7 business days.

## Safety & Architecture Notes

- Default-feature builds of the core library (`native-gui-core`) contain zero `unsafe` blocks and zero third-party runtime dependencies; the only `unsafe` calls in core are two `// SAFETY:`-documented `raw-window-handle` interop calls in `crates/native-gui-core/src/window_handle.rs` behind the opt-in `raw-window-handle` feature.
- Every `unsafe` block and trait implementation in the platform backends (`native-gui-win32`, `native-gui-gtk`, `native-gui-cocoa`) carries an explicit `// SAFETY:` invariant comment verified in CI (`scripts/check_safety_comments.py`).
- See [`docs/quality/safety-evidence.md`](docs/quality/safety-evidence.md) for Miri, sanitizer, and boundary verification notes.
