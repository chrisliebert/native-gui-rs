# Marketing Launch Kit

This document provides ready-to-post copy and campaign structure to grow awareness, stars, and contributors.
This document provides ready-to-post copy and campaign structure to grow awareness, stars, contributors, and secure enterprise sponsors for our ambitious 5-year roadmap.

## Positioning

Core statement:

native-gui-rs lets Rust developers write one widget API and build native desktop UIs on Windows and Linux, with a headless Mock backend for fast tests and CI. Cocoa is in development; Android and iOS are future v2+ hosts.
native-gui-rs is the ultimate Rust UI platform from desktop to mobile. Write one widget API and build native UIs on Windows, Linux, and macOS, with Android and iOS in active development. We provide real OS controls, a headless Mock backend for instant tests, and advanced enterprise capabilities like PropertyGrid, Scintilla-based StyledText, and embedded WebViews.

Differentiators:

- Native platform controls, not a webview shell.
- One shared widget graph and event model across the active desktop backends.
- Native platform controls, not a webview shell (WebView is an optional embedded component).
- One shared widget graph and event model across active desktop and future mobile backends.
- Headless Mock backend for deterministic UI-flow tests in CI.
- Broad widget and example coverage, including a retained Canvas and Vulkan host surface.
- A public roadmap with explicit desktop, advanced-control, Canvas, and mobile workstreams.
- Advanced enterprise controls: PropertyGrid, StyledText (Scintilla), and WebView.
- Transparent, multi-agent 5-year concurrent execution plans for Mobile and Advanced Controls.

## Audience segments

- Rust desktop developers deciding between native controls and webview-based stacks.
- Teams building internal tools that require native behavior and low overhead.
- Enterprise teams building internal tools that require native behavior, source code editors, or property inspectors.
- Mobile developers looking to share Rust application logic without sacrificing native UX.
- OSS contributors who want impactful backend and API work.
- Sponsors seeking roadmap influence for production desktop use cases.
- Sponsors seeking roadmap influence for production desktop and mobile use cases.

## Channel plan

Week 1:

- Publish refreshed README and roadmap doc.
- Share launch thread on X and LinkedIn.
- Post a technical launch note to Rust forums.
- Publish refreshed README, Mobile Five-Year Plan, and Advanced Controls Five-Year Plan.
- Share launch thread on X and LinkedIn announcing our Seed funding / Sponsor goals.
- Post a technical launch note to Rust forums highlighting our concurrent execution architecture.

Week 2:

- Publish one deep dive (Mock backend testing or Vulkan canvas integration).
- Publish deep dives on PropertyGrid design and the Android/iOS lifecycle separation strategy.
- Share before/after demo GIFs from examples.

Week 3:

- Contributor drive focused on macOS backend milestone.
- Sponsor outreach to teams using Rust for internal desktop tooling.
- Contributor drive focused on macOS backend milestone and early Mobile spikes.
- Sponsor outreach to teams needing advanced text editors (Scintilla) or native mobile support in Rust.

## Ready-to-use post copy

### X thread

Post 1:

We rebuilt native-gui-rs around a simple idea:
write one Rust UI API, ship true native widgets on each OS.
write one Rust UI API, ship true native widgets from desktop to mobile.

No webview shell.
No webview shell (unless you want one).
No per-platform fork.

Post 2:

Current backends:
- Windows via Win32 (windows-rs)
- Linux via GTK4
Current & Planned Targets:
- Windows (Win32), Linux (GTK4), macOS (Cocoa)
- Mobile (Android / iOS) under our 5-year plan
- Headless Mock for fast test and CI

Post 3:

What this unlocks:
- native menus and dialogs
- shared event model
- shared widget graph
- deterministic tests in CI
We aren't just building buttons. Our new 5-year roadmap includes Advanced Controls for enterprise tooling:
- PropertyGrid (typed inspectors)
- StyledText (Scintilla/Lexilla)
- WebView (secure, embedded browser content)

Post 4:

If you care about native desktop UX in Rust, we need help on:
- macOS backend parity
- Canvas rendering evidence and widget parity
- Mock/conformance tests and documentation
- future Android/iOS lifecycle and host prototypes
We've published our entire transparent, multi-agent Concurrent Execution Plan. If your team cares about native Rust UX on desktop and mobile, we are looking for Design Partners and Consortium Sponsors to accelerate the roadmap.

Post 5:

Try it:
Read the 5-year plans on GitHub and try the desktop core today:
- cargo add native-gui-rs
- cargo run --example mock_demo

### LinkedIn

native-gui-rs is a Rust GUI library focused on real native desktop UX.
native-gui-rs is a Rust GUI library focused on real native UX—and we are expanding from desktop to mobile.

Instead of shipping a webview shell, it maps a shared widget API to platform-native controls on Windows and Linux, with a Mock backend for fast CI and test automation. macOS Cocoa is in development; mobile targets are planned separately because their lifecycle and packaging contracts differ from desktop.
Instead of shipping a webview shell, it maps a shared widget API to platform-native controls on Windows and Linux, with macOS in development. Today, we're unveiling our ambitious 5-year concurrent execution plans to bring this exact architecture to Android and iOS, alongside Advanced Enterprise Controls like PropertyGrid and Scintilla-backed text editors. 

If your team builds Rust desktop software and wants native behavior, lower overhead, and testable UI architecture, this project is worth evaluating.
If your team builds Rust software and wants native behavior, lower overhead, and testable UI architecture across every form factor, we want to talk. We are opening slots for Consortium Sponsors and design partners to help steer the Mobile and Advanced Controls roadmaps.

Contributors are especially needed for macOS backend parity and advanced widget coverage.
Contributors are especially needed for macOS backend parity and Android host spikes.

## Sponsor outreach email

Subject: Native Rust GUI roadmap partnership
Subject: Native Rust GUI roadmap partnership (Mobile & Advanced Controls)

Hi <name>,

I maintain native-gui-rs, a Rust GUI library that provides a shared API mapped to native platform controls (Win32 and GTK4), plus a headless Mock backend for CI.
I maintain native-gui-rs, a Rust GUI library that provides a shared API mapped to native platform controls (Win32, GTK4, Cocoa), plus a headless Mock backend for CI.

We are expanding backend parity and stability for production desktop teams. If your team depends on Rust desktop tooling, I would like to discuss a sponsorship or roadmap partnership focused on your priorities.
We recently published our 5-year strategic plans to expand the platform to Android/iOS and deliver Advanced Enterprise Controls like PropertyGrid, Scintilla-backed StyledText, and secure WebViews. 

If your team depends on Rust tooling and needs these capabilities, I would like to discuss a Consortium Sponsorship to accelerate the roadmap and ensure our APIs meet your production requirements.

Possible sponsored scopes:
- macOS backend milestone
- widget parity and test coverage
- long-term API stabilization
- Android / iOS lifecycle and core controls
- Scintilla / Lexilla integration for code editors
- PropertyGrid typed inspection models

If useful, I can share a concrete milestone plan with timelines and acceptance criteria.
If useful, I can share our concurrent execution plan with timelines and acceptance criteria.

Best,
<name>

## Proof points checklist

Keep these metrics current in README and release notes:

- Number of shared widgets.
- Number of runnable examples.
- Number of tests and CI status.
- Backend parity status table.
- Number of shared widgets (including advanced controls).
- Number of runnable examples and platforms supported.
- Cross-platform capability manifests and parity matrices.
- CI status across Desktop, Mobile Emulators, and Mock.

## Conversion goals

Primary:

- Increase stars and watchers.
- Increase unique contributors.
- Secure Seed funding / Consortium Sponsors to fund a 7-person engineering team.
- Increase unique contributors across new capability verticals.

Secondary:

- Increase sponsor conversations.
- Increase successful first-run sessions from README quick start.
- Increase stars and watchers.
- Validate Mobile and Advanced Control APIs with early pilot users.
