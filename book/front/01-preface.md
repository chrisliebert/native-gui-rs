# Preface

## The problem this book solves

Every Rust desktop developer eventually faces the same decision: how do you put a
window on the screen?

The easy answer of the last decade has been to embed a browser. You write the
interface once in HTML and CSS, wrap it in a native shell, and ship it everywhere. It
works — until you measure it. Your "native" application now starts a browser engine,
carries a renderer and a JavaScript runtime, inherits a web platform's security
surface, and looks like a web page wearing a desktop costume. Chapter 1 examines that
trade in both directions, including where the webview actually wins, because a book that only
argues one side is not worth your time.

The hard answer is to use the operating system's own controls. Every desktop platform
ships decades of work in its UI toolkit: real buttons that screen readers can
describe, real text boxes that work with input methods (the IME tools people use to
type Chinese, Japanese, Korean, and many other languages), real menus that follow the
platform's conventions. Using them means your application behaves the way users of
that platform expect, because it *is* that platform's interface technology. The hard
part has always been the plumbing: three toolkits, three idioms, three sets of
events — and the maintenance burden of keeping them in step.

Native GUI is an attempt to make the hard answer practical. It provides a single
shared widget and event model for Rust, and compiles it down to genuine OS controls on
each platform:

- **Win32** controls on Windows, through `windows-rs`;
- **GTK4** controls on Linux, through `gtk4-rs`;
- **Cocoa/AppKit** on macOS, through modern `objc2`;
- and a headless **Mock** backend that implements the same contract in memory, so the
  widget tree, its events, and whole application flows can be tested in CI without a
  screen at all.

Two more lanes sit beside those: a **Web** backend that compiles to WebAssembly and
builds real HTML form controls in a browser (not a webview inside a desktop shell),
and a **terminal lane (TUI)** that draws the same widgets as a grid of text cells.
Both are useful, both are younger than the desktop lanes, and Chapter 41 is candid
about what they can and cannot do yet.

This book is the complete guide to that library: how to build applications with it,
how each backend is implemented, how the project proves its quality, and where the
road ahead leads.

## Who this book is for

You should read this book if you:

- are building a desktop application in Rust and want native controls rather than a
  webview or a custom-drawn lookalike;
- contribute to Native GUI — especially to a backend — and need the full picture
  of the contract you are implementing;
- own quality, release, or review responsibilities for cross-platform desktop
  software and want to understand the evidence system behind the project;
- are evaluating GUI strategies and want a concrete, source-grounded case study of
  native-first architecture.

The book assumes you can read Rust at an intermediate level: generics, traits, and
`Result`-based error handling should be familiar. It does not assume any prior GUI
experience, and it does not assume any of the three native toolkits.

## What this book is not

- **Not a replacement for the API reference.** `docs/reference/widget-reference.md` in the
  repository remains the terse, exhaustive reference. This book explains, motivates,
  and connects; the reference lists.
- **Not marketing.** The project has marketing material — `README.md`,
  `docs/business/launch-blog-post.md` — and this book is not part of it. Every capability is
  described with its real status, including the gaps.
- **Not frozen.** The library is young and moving quickly. This manuscript is
  maintained in the same repository as the code, revised alongside it, and versioned
  against it. The tracked version is printed on the title page.

## How the book is organized

Six parts, in a deliberate order:

- **Part I — Foundations** explains why native controls are worth the effort, where
  the library sits among Rust GUI options, and how a first application is built. It
  ends with the two chapters everything else builds on: the architecture and the
  widget model.
- **Part II — Building Applications** is the application developer's part: bootstrap,
  state, events, menus, dialogs, theming, data widgets, canvas, background work,
  persistence, packaging, and accessibility. Each chapter teaches through the
  repository's real examples.
- **Part III — The Backends** opens the seam (the `Backend` trait — the line between
  your app's code and each platform's code). It covers the contract itself, one
  chapter each for Mock, Win32, GTK4, and Cocoa, the parity system, a full
  walkthrough of porting a widget across every backend, the error types, and the
  two non-desktop lanes: Web (WebAssembly) and the terminal (TUI). The terminal lane
  is still in development, but its screenshot set already covers all 76 examples; the
  Web lane covers 75 of 76.
- **Part IV — Quality and Operations** documents the evidence: the test matrix, the
  screenshot system, benchmarks, a field guide to cross-platform pitfalls, the
  advanced-controls program, debugging, and security.
- **Part V — Case Studies** follows complete applications from requirements to
  shipped example: a file manager, a paint program, a photo gallery, a WYSIWYG
  builder, and a migration guide from webview and legacy-toolkit approaches.
- **Part VI — Contributing and the Future** covers the working conventions of the
  repository and the project's roadmap.

Appendices collect the quick-reference material: the widget table, the event catalog,
the platform matrix, a glossary, further reading, the book's own maintenance process,
a complete screenshot atlas, worked answers to every **Try it** exercise, a one-page
cheat sheet, and an index.

## How this manuscript is built

This book is a living document:

1. **It lives in the repository** under `book/`, so any change to the library and its
   documentation can carry the corresponding book change in the same review.
2. **Every chapter owns a set of source files.** `book/meta/SOURCES.md` maps each
   chapter to the `crates/`, `examples/` (under `apps/native-gui-examples/examples/`), and `docs/` files it documents. When those
   files change visibly, the chapter is updated.
3. **A style guide keeps many sessions coherent.** `book/meta/STYLE.md` fixes the
   voice, terminology, sample rules, and chapter structure; `book/meta/OUTLINE.md`
   tracks the page targets and current progress.
4. **Every significant revision is logged** in `book/meta/polish-log.md`. The first
   draft was followed by twenty recorded polish passes; maintenance updates have
   continued the log ever since, newest first.
5. **A dedicated skill drives maintenance.** Contributors and agent sessions update
   the book through the `book-update` workflow, which finds the chapters affected by
   a change, applies the style rules, and records the revision.

You are reading a snapshot of that process. The first edition was planned at about
five hundred pages and has grown a little past that; `meta/OUTLINE.md` shows exactly
where the manuscript stands at any moment.

## Conventions used in this book

- Code samples are Rust at the library's current API. Samples that are fragments
  rather than complete programs say so and end with a `// ...` marker.
- Commands are shown with the platform or feature flag they require, for example
  `cargo run --features gtk-backend --example gui_widget_button`.
- **Platform note** callouts mark behavior that differs between backends, with the
  reason.
- **Honesty** callouts mark capabilities that are partial, Mock-only, or still in
  development, with a pointer to the tracking item in `docs/backlog.md`.
- Backlog references appear as `B-nnn`, the ID scheme used by the repository's shared
  backlog; `MATRIX-nnn` refers to the platform matrix rows in
  `docs/quality/testing-matrix.md`. The full code lookup lives in
  [How to Read This Book](02-reading-paths.md).

## Getting the code

The book describes the Native GUI source repository:

```bash
git clone https://github.com/chrisliebert/native-gui-rs
cd native-gui-rs
cargo test                      # Mock-lane test suite — no display needed
cargo check --examples          # type-check every example
```

To run a real window, enable your platform's backend feature:

```bash
cargo run --features gtk-backend --example gui_widget_button       # Linux
cargo run --features windows-backend --example gui_widget_button   # Windows
cargo run --features cocoa-backend --example gui_widget_button     # macOS
```

Everything else the book references — the test suite, the examples (located under
`apps/native-gui-examples/examples/`), the backlog, the
planning documents — is in that tree.

## About the Author

**Chris Liebert** is a systems architect, software engineer, and open-source craftsman based in Portland, Oregon, where he lives with his lovely wife. With over fifteen years in the software industry, Chris has developed an enduring passion for high-performance software engineering, operating system internals, lifetime learning, the Rust programming language, and crafting responsive user interfaces accompanied by thorough, honest technical documentation.

Native GUI was primarily inspired by the timeless cross-platform design philosophy of wxWidgets—bringing genuine native operating system controls together under an idiomatic, modern abstraction without the overhead of an embedded browser or the visual compromise of custom-rendered canvas approximations.

Outside of engineering, Chris pursues continuous self-improvement and enjoys immersing himself in the natural world. He loves building things with his hands, playing the drums, landscaping, smoking barbecue meats, trading stocks, enabling others, and actively serving his local community.

## A closing note

Cross-platform GUI work has a long tradition of overselling. "Write once, run
anywhere" has usually meant "debug never, ship everywhere, apologize quietly." This
project's answer is not a bigger promise but a smaller, verifiable one: a shared model
with a fixed contract, a headless backend that makes conformance testable, and a
matrix that records — per widget, per platform, per evidence level — what actually
works.

This book follows the same rule. Where the library is complete, the book is concrete.
Where it is incomplete, the book says so — and tells you where the work is tracked.

— *Chris Liebert*

**Next:** [How to Read This Book](02-reading-paths.md) →
