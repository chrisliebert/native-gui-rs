# Marketing Launch Kit

This document provides ready-to-post copy and campaign structure to grow awareness, stars, contributors, and secure enterprise sponsors for our native desktop workstation mission.

## Commercial service campaign: nrg Assurance

For the current proposed services model, use the dedicated
[Assurance offer](nrg-assurance.md),
[complete marketing kit](nrg-assurance-marketing-kit.md), and
[sales playbook](nrg-assurance-sales-playbook.md).
They provide website/pricing copy, outreach, FAQs, discovery, proposals, and
publication gates. The public core remains MIT; customers pay for scoped
assistance rather than commercial-use permission.

The [founder business plan](nrg-assurance-business-plan.md) covers pricing,
capacity, and business setup. The [donations runbook](donations-and-sponsorship.md)
covers voluntary support independently of paid services.
**Contact:** Chris Liebert,
[nrglife825@gmail.com](mailto:nrglife825@gmail.com).

This older project-awareness campaign is not an approved service catalog.
Recheck platform status and roadmap claims before reuse; planned controls are
not automatically shipped, and no support commitment arises from campaign copy.

## Positioning

Core statement:

nrg (canonical crate `nrg` 1.0, formerly native-gui-rs) lets Rust developers write one widget API and build genuine native desktop UIs on Windows and Linux, with macOS Cocoa in development and a headless Mock backend for fast tests and CI. Mobile targets (Android and iOS) are permanently excluded to maintain absolute dedication to desktop workstation perfection.

Differentiators:

- Genuine native platform controls (Win32 HWND, GTK4 GtkWidget, Cocoa NSView), not a webview wrapper.
- One shared widget graph and event model across native desktop backends.
- Headless Mock backend for deterministic UI-flow tests in CI without a display server.
- Broad widget and example coverage, including a retained Canvas and Vulkan host surface.
- Advanced enterprise desktop controls: PropertyGrid, StyledText (Scintilla), and optional WebView.
- Transparent, multi-agent 5-year concurrent execution plans for Canvas and Advanced Controls.

## Audience segments

- Rust desktop developers deciding between native controls and webview-based stacks.
- Enterprise teams building internal workstation tools that require native behavior, source code editors, or property inspectors.
- OSS contributors who want impactful backend and API work.
- Sponsors seeking roadmap influence for production desktop workstation use cases.

## Channel plan

Week 1:

- Publish refreshed README, gallery, and roadmap docs.
- Share launch thread on X and LinkedIn.
- Post a technical launch note to Rust forums.
- Announce desktop workstation dedication and enterprise sponsor goals.

Week 2:

- Publish one deep dive (Mock backend testing or Vulkan canvas integration).
- Publish deep dive on PropertyGrid design and retained Canvas architecture.
- Share before/after demo GIFs from examples.

Week 3:

- Contributor drive focused on macOS backend milestone.
- Sponsor outreach to teams using Rust for internal desktop tooling or needing advanced text editors (Scintilla).

## Ready-to-use post copy

### X thread

Post 1:

We built nrg (canonical crate `nrg` 1.0, formerly native-gui-rs) around a simple idea:
write one Rust UI API, ship true native widgets on each desktop OS.

No webview shell.
No custom GPU UI recreation.
Dedicated 100% to desktop workstation perfection.

Post 2:

Native Desktop Targets:
- Windows (Win32 via windows-rs)
- Linux (GTK4)
- macOS (Cocoa in active development)
- Headless Mock for instant tests and CI

Post 3:

What this unlocks:
- genuine native menus, dialogs, and controls
- shared event model and widget graph
- deterministic tests in CI without a display server
- advanced controls for enterprise tooling (PropertyGrid, Scintilla StyledText, optional WebView)

Post 4:

If you care about native desktop UX in Rust, we need help on:
- macOS backend parity
- Canvas rendering evidence and widget parity
- Mock/conformance tests and documentation

We are looking for Design Partners and Consortium Sponsors to accelerate our desktop workstation roadmap.

Post 5:

Try it:
Read the docs on GitHub and try the desktop core today:
- cargo add nrg
- cargo run --example mock_demo

### LinkedIn

nrg (canonical crate `nrg` 1.0, formerly native-gui-rs) is a Rust GUI library focused on genuine native desktop UX.

Instead of shipping a webview shell or a custom GPU renderer that breaks platform conventions, it maps a shared widget API to platform-native controls on Windows (Win32) and Linux (GTK4), with macOS Cocoa in development and a headless Mock backend for fast CI. Mobile targets are permanently excluded to preserve workstation perfection.

If your team builds Rust desktop software and wants native behavior, lower overhead (0.67 MiB binary, 2.44 MiB private commit), and testable UI architecture, this project is worth evaluating (`cargo add nrg`). We are opening slots for Consortium Sponsors and design partners to help steer the Advanced Controls roadmap.

Contributors are especially needed for macOS backend parity and advanced widget coverage.

## Sponsor outreach email

Subject: Native Rust GUI roadmap partnership (Desktop Workstation Focus)

Hi <name>,

I maintain nrg (canonical crate `nrg` 1.0, formerly native-gui-rs), a Rust GUI library that provides a shared API mapped to native platform controls (Win32, GTK4, Cocoa), plus a headless Mock backend for CI.

We are dedicated 100% to desktop workstation perfection, expanding backend parity, Canvas drawing, and delivering Advanced Enterprise Controls like PropertyGrid, Scintilla-backed StyledText, and secure WebViews.

If your team depends on Rust tooling and needs these capabilities, I would like to discuss a Consortium Sponsorship to accelerate the roadmap and ensure our APIs meet your production requirements.

Possible sponsored scopes:
- macOS backend milestone
- widget parity and test coverage
- long-term API stabilization
- Scintilla / Lexilla integration for code editors
- PropertyGrid typed inspection models

If useful, I can share our concurrent execution plan with timelines and acceptance criteria.

Best,
<name>

## Proof points checklist

Keep these metrics current in README and release notes:

- Number of shared widgets.
- Number of runnable examples.
- Number of tests and CI status across desktop platforms.
- Backend parity status table.
- Cross-platform capability manifests and parity matrices.

## Conversion goals

Primary:

- Increase stars and watchers.
- Increase unique contributors across native desktop backends.
- Secure Consortium Sponsors to fund engineering acceleration.

Secondary:

- Increase sponsor conversations.
- Increase successful first-run sessions from README quick start.
- Validate Advanced Control APIs with early pilot users.
