# Native GUI Blog

Technical updates, architectural deep-dives, and project announcements from Native GUI.

For current package, platform, and support status, see the [README](../README.md),
the [Screenshot Gallery](../docs/screenshot-gallery.md), and the
[Testing Matrix](../docs/quality/testing-matrix.md).

## Posts

| Date | Title | Tags |
|---|---|---|
| 2026-10-18 | [Launching Native GUI 1.0: Real Native Desktop Controls for Rust](posts/2026-10-18-launching-native-gui-1-0.md) | announcement, 1.0, native desktop |
| 2026-09-17 | [Introducing Native GUI](posts/2026-09-17-introducing-native-gui.md) | announcement, architecture |
| 2026-09-17 | [The Backend Trait Seam: How One Trait Powers Three Platforms](posts/2026-09-17-the-backend-trait-seam.md) | architecture, deep-dive |
| 2026-09-17 | [Mock-First Testing: A Headless Oracle for Native GUIs](posts/2026-09-17-mock-first-testing.md) | testing, deep-dive |
| 2026-09-17 | [State of the Project: What Ships, What Doesn't, What's Next](posts/2026-09-17-state-of-the-project.md) | progress, roadmap |

## About This Blog

These posts are plain Markdown files in `blog/posts/`. They follow the same honesty conventions as the rest of the project: no claim without evidence, no capability without a test level, and no promise without a boundary.

The project's technical book, [*The Native Contract*](../book/README.md), covers the architecture in depth. The blog is for announcements, release updates, and focused deep-dives.

## Contributing

To add a post, create a Markdown file in `blog/posts/` with the naming convention `YYYY-MM-DD-slug.md` and include YAML frontmatter:

```yaml
---
title: "Your Post Title"
date: 2026-10-18
author: "Your Name"
tags: [tag1, tag2]
summary: "A one-line summary for the index."
---
```

Then add a row to the table above.
