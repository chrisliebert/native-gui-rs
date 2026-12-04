# Native GUI Blog

Technical updates, architectural deep-dives, and project announcements from Native GUI.

For current package, platform, and support status, see the [README](../README.md),
the [Screenshot Gallery](../docs/screenshot-gallery.md), and the
[Testing Matrix](../docs/quality/testing-matrix.md).

## Posts

| Date | Title | Tags |
|---|---|---|
| 2026-12-04 | [Launching Native GUI: Real Native Desktop Controls for Rust](posts/launching-native-gui.md) | announcement, architecture, testing |
| 2026-09-17 | [The Backend Trait Seam: How One Trait Powers Native Platforms](posts/the-backend-trait-seam.md) | architecture, deep-dive |
| 2026-09-17 | [Mock-First Testing: A Headless Oracle for Native GUIs](posts/mock-first-testing.md) | testing, deep-dive |

## About This Blog

These posts are plain Markdown files in `blog/posts/`. They follow the same evidence conventions as the rest of the project: no claim without evidence, no capability without a test level, and no promise without a boundary.

The blog is for announcements, release updates, and focused deep-dives.

## Contributing

To add a post, create a Markdown file in `blog/posts/` with the naming convention `slug.md` (e.g. `your-post-title.md`) and include YAML frontmatter:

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
