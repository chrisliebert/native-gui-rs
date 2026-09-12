# Marketing Launch Kit

This document provides ready-to-post copy and campaign structure to grow awareness, stars, and contributors.

## Positioning

Core statement:

native-gui-rs lets Rust developers write one widget API and build native desktop UIs on Windows and Linux, with a headless Mock backend for fast tests and CI. Cocoa is in development; Android and iOS are future v2+ hosts.

Differentiators:

- Native platform controls, not a webview shell.
- One shared widget graph and event model across the active desktop backends.
- Headless Mock backend for deterministic UI-flow tests in CI.
- Broad widget and example coverage, including a retained Canvas and Vulkan host surface.
- A public roadmap with explicit desktop, advanced-control, Canvas, and mobile workstreams.

## Audience segments

- Rust desktop developers deciding between native controls and webview-based stacks.
- Teams building internal tools that require native behavior and low overhead.
- OSS contributors who want impactful backend and API work.
- Sponsors seeking roadmap influence for production desktop use cases.

## Channel plan

Week 1:

- Publish refreshed README and roadmap doc.
- Share launch thread on X and LinkedIn.
- Post a technical launch note to Rust forums.

Week 2:

- Publish one deep dive (Mock backend testing or Vulkan canvas integration).
- Share before/after demo GIFs from examples.

Week 3:

- Contributor drive focused on macOS backend milestone.
- Sponsor outreach to teams using Rust for internal desktop tooling.

## Ready-to-use post copy

### X thread

Post 1:

We rebuilt native-gui-rs around a simple idea:
write one Rust UI API, ship true native widgets on each OS.

No webview shell.
No per-platform fork.

Post 2:

Current backends:
- Windows via Win32 (windows-rs)
- Linux via GTK4
- Headless Mock for fast test and CI

Post 3:

What this unlocks:
- native menus and dialogs
- shared event model
- shared widget graph
- deterministic tests in CI

Post 4:

If you care about native desktop UX in Rust, we need help on:
- macOS backend parity
- Canvas rendering evidence and widget parity
- Mock/conformance tests and documentation
- future Android/iOS lifecycle and host prototypes

Post 5:

Try it:
- cargo add native-gui-rs
- cargo run --example mock_demo

### LinkedIn

native-gui-rs is a Rust GUI library focused on real native desktop UX.

Instead of shipping a webview shell, it maps a shared widget API to platform-native controls on Windows and Linux, with a Mock backend for fast CI and test automation. macOS Cocoa is in development; mobile targets are planned separately because their lifecycle and packaging contracts differ from desktop.

If your team builds Rust desktop software and wants native behavior, lower overhead, and testable UI architecture, this project is worth evaluating.

Contributors are especially needed for macOS backend parity and advanced widget coverage.

## Sponsor outreach email

Subject: Native Rust GUI roadmap partnership

Hi <name>,

I maintain native-gui-rs, a Rust GUI library that provides a shared API mapped to native platform controls (Win32 and GTK4), plus a headless Mock backend for CI.

We are expanding backend parity and stability for production desktop teams. If your team depends on Rust desktop tooling, I would like to discuss a sponsorship or roadmap partnership focused on your priorities.

Possible sponsored scopes:
- macOS backend milestone
- widget parity and test coverage
- long-term API stabilization

If useful, I can share a concrete milestone plan with timelines and acceptance criteria.

Best,
<name>

## Proof points checklist

Keep these metrics current in README and release notes:

- Number of shared widgets.
- Number of runnable examples.
- Number of tests and CI status.
- Backend parity status table.

## Conversion goals

Primary:

- Increase stars and watchers.
- Increase unique contributors.

Secondary:

- Increase sponsor conversations.
- Increase successful first-run sessions from README quick start.
