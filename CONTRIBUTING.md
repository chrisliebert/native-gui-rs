# Contributing to Native GUI

Thank you for helping improve native-gui.

## What to work on first

- Backend parity: implement or harden behavior that already exists on another backend.
- Widget parity: implement one shared widget across Mock, GTK, and Win32.
- Documentation: improve examples, tutorial clarity, and widget reference coverage.
- Tests: add Mock backend functional tests for new behavior.

## Good First Issues

If you're new to the project, look for issues tagged with the `good first issue` label on GitHub.
These are typically:
- Simple bug fixes or API cleanups
- Adding new properties to existing widgets (e.g., adding `set_text_color` to `Label`)
- Porting an existing widget from one backend to another
- Writing a new example in the `apps/native-gui-examples/examples/` directory

Leave a comment on the issue saying you'd like to work on it, and the maintainers will help guide you!

## Developer environment setup

Install Git, a stable Rust toolchain through [rustup](https://rustup.rs/), and
Python 3 for the repository's documentation and capture scripts. Include Rust's
`rustfmt` and `clippy` components; `cargo-nextest` is optional for Mock-only
testing, but required for process-isolated GTK tests:

```bash
rustup component add rustfmt clippy
cargo install cargo-nextest --locked
```

Default features compile only Mock. Native builds need the matching host
prerequisites below; installing screenshot tools is recommended for backend
development, but not required for Mock tests.

### Linux / GTK4

On Ubuntu/Debian, install the native build dependencies and the headless
review tools together:

```bash
sudo apt-get update
sudo apt-get install -y build-essential pkg-config libgtk-4-dev \
  libx11-dev libxtst-dev xvfb xauth xdotool imagemagick
```

Other distributions need the equivalent packages. GTK 4.14+ development headers
and `pkg-config` are needed to compile `gtk-backend`. Xvfb supplies an isolated X11
display, `xauth` supports `xvfb-run`, `xdotool` locates the app's window by PID
and drives interaction probes, and ImageMagick supplies the `import` screenshot
command. Prefer `xdotool` over the `wmctrl` fallback: `wmctrl` depends on a window
manager's client list, which a bare Xvfb session does not provide.

Check the commands, not just the package names:

```bash
pkg-config --modversion gtk4
command -v xvfb-run xauth xdotool import
cargo check --examples --features gtk-backend
```

If only `import-im6.q16` is available, repair the distribution's ImageMagick
alternatives/package configuration so `import` is on `PATH`. ImageMagick 7's
`magick` command alone does not satisfy the current scripts' `import` check.
The capture script also accepts `scrot`, but ImageMagick remains useful for
pixel probes and image comparisons.

Review one example without replacing the stored gallery image:

```bash
bash scripts/capture_linux_screenshots.sh --example gui_text_editor \
  --output-dir target/screenshot-review
```

The script always uses Xvfb, even from a graphical desktop, and captures the
example window rather than the desktop. Its Xvfb re-execution invokes the script
directly; if a checkout has lost its executable bit, restore it with
`chmod +x scripts/capture_linux_screenshots.sh` before running. This command
captures one example into a scratch directory without regenerating canonical
gallery metadata. Canonical capture runs do update the shared gallery;
coordinate ownership for those runs.

Use isolated GTK test processes:

```bash
xvfb-run -a cargo nextest run --profile ci --features gtk-backend -j 1
```

Serial `cargo test` threads are not sufficient for GTK's per-process thread
affinity. The capture continuation on this host uses a window manager inside
the owned Xvfb display; if bare Xvfb exposes no mapped window, follow the
capture runbook rather than capturing the whole display.

### Native unsafe review guard

Every native backend (Cocoa, GTK, Win32) requires an immediately adjacent,
operation-specific `// SAFETY:` rationale for unsafe blocks and impls. Explain
the relevant thread, handle/pointer lifetime and nullability invariants rather
than writing a generic assertion of safety. The bare invocation scans all three
backends and fails if any fails, which is exactly what CI runs:

```bash
python3 scripts/check_safety_comments.py            # Cocoa + GTK + Win32
python3 scripts/check_safety_comments.py --backend gtk
python3 scripts/check_safety_comments.py --self-test
```

Win32 also enables `unsafe_op_in_unsafe_fn`; cross-target review can promote
it to an error with `RUSTFLAGS='-Dunsafe_op_in_unsafe_fn' cargo check --target
x86_64-pc-windows-msvc --features windows-backend --lib --examples --tests`.
Passing annotations and compilation are not a soundness proof or Windows
runtime evidence.

### Windows / Win32

Install Visual Studio or Visual Studio Build Tools with the **Desktop development
with C++** workload and a Windows SDK. Use Rust's MSVC host toolchain (normally
`x86_64-pc-windows-msvc`, or the MSVC target matching your machine). No GTK or
ImageMagick installation is required for the Win32 lane.

From a PowerShell session with Cargo available:

```powershell
cargo check --examples --features windows-backend
powershell -ExecutionPolicy Bypass -File scripts/capture_windows_screenshots.ps1 -Example gui_text_editor -OutputDir target\screenshot-review
```

The capture script uses Windows Forms/System.Drawing and native window discovery.
Run it in a logged-in, unlocked desktop session; a cross-compile or a service
session is not native screenshot evidence. Keep `-OutputDir` repository-relative,
and close example windows before rebuilding their executables.

### macOS / Cocoa

Install Xcode Command Line Tools and use Rust's native macOS host toolchain:
`aarch64-apple-darwin` on Apple Silicon or `x86_64-apple-darwin` on Intel.

```bash
xcode-select --install
xcrun --show-sdk-path
cargo check --examples --features cocoa-backend
bash scripts/capture_macos_screenshots.sh --example gui_text_editor \
  --output-dir target/screenshot-review
```

Native capture requires a logged-in graphical session and macOS's built-in
`screencapture` and `osascript` tools. Grant Screen Recording permission to the
terminal/editor running capture when prompted; the System Events fallback may
also require Accessibility permission. ImageMagick and Xvfb are not required
for Cocoa captures. Follow the [macOS host setup and runbook](docs/platforms/macos.md#contributor-runbook)
for lane-specific verification and permissions.

For all three platforms, serialize screenshot runs with other contributors and
sessions. See the [testing matrix](docs/quality/testing-matrix.md) for the
verification lanes and the [screenshot gallery](docs/screenshot-gallery.md) for
stored evidence.

## Development workflow

1. Open or reference an issue describing scope and expected behavior.
2. If introducing a widget or cross-platform API, update the [widget expansion roadmap](docs/roadmaps/widget-expansion-roadmap.md) first.
3. Implement behavior in at least Mock plus one native backend, then complete parity.
4. Add or update examples under apps/native-gui-examples/examples/.
5. Add tests under tests/ and run cargo test.
6. Update README.md and docs/ when user-facing behavior changes.
7. For user-visible changes, update the book (`book/`) via the `book-update` skill:
   the chapters that own the touched files (`book/meta/SOURCES.md`), the page counts
   in `book/meta/OUTLINE.md`, and a `book/meta/polish-log.md` entry.
8. For a full review-and-burn-down loop driven by agents, see the
   [development cycle guide](docs/guides/dev-cycle.md) (`/dev-cycle`).

## The widget model is closed — extend it on purpose

`WidgetKind` (`crates/native-gui-core/src/widgets.rs`) is a deliberately closed enum — 31 variants today,
listed in `ALL_KINDS` — and the Mock oracle is only sound because that set is finite
and known (the book's Closed-World Soundness Theorem, Chapter 5). Adding or extending
a widget does not break that assumption; bypassing the model does.

- **Adding a widget is a model change, not a per-backend patch.** Add the variant and
  its metadata first (`WidgetSpec`, the `WidgetProperty` applicability rows, and the
  `ALL_KINDS` entry), then implement Mock and the native lanes — see
  `docs/roadmaps/widget-expansion-roadmap.md` and the `add-widget` skill. The property table
  tests and the `functional_all_widget_kinds_create_attach_show` Mock sweep walk
  `ALL_KINDS`, so a kind added there is immediately covered instead of silently stale.
  New APIs also need the `gui_widget_*`/`mock_widget_*` example pair that
  `scripts/check_example_coverage.py` enforces.
- **Custom controls compose from existing primitives.** Because the Mock backend can
  only exhaustively prove property layout, interaction routing, and cross-platform
  equivalence over known kinds, application-visible custom controls must be expressed
  in shared-model terms — `Canvas` scenes plus `Container`s and the existing widgets —
  not with FFI-injected custom HWNDs, GObjects, or NSViews. Lane-specific handles have
  no Mock analogue, so they silently leave the proven envelope.
- **The escape hatch is explicit and non-portable.** When a control genuinely cannot
  be expressed in the portable model, use the advanced-control substrate
  (`crates/native-gui-core/src/advanced.rs`, Chapter 28): the `host_advanced_control` hook, its capability
  records, and feature-gated extension traits such as `PropertyGridBackend`. These are
  opt-in and typed — a lane without the family returns
  `GuiError::UnsupportedCapability` rather than approximating — and the book documents
  them as explicitly non-portable. Prefer them over quietly diverging per lane.

## Backend work

Touching the Win32, GTK4, or Cocoa backends? Start with
`docs/guides/backend-development.md` for the internal architecture, unsafe FFI
boundary rules, per-platform quirks, and the verification lanes — including the
cross-compile checks you can run without a Mac.

- **Keep the trait inventory current.** Adding, removing, or renaming a
  `Backend` method updates the inventory doc comment in
  `crates/native-gui-core/src/ui.rs` (item count and method-group table) in the same
  commit; the maintenance one-liner there prints the expected count.

## Local validation

Run commands from the repository root. Default features enable only Mock;
passing these checks does not compile a native backend.

```bash
cargo test
cargo check --examples
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
```

If installed, `cargo nextest run --profile ci` is an alternative test runner.
For backend changes, add the matching feature to your checks and tests:

| Host | Feature | Native button smoke |
|---|---|---|
| Windows | `windows-backend` | `cargo run --features windows-backend --example gui_widget_button` |
| Linux | `gtk-backend` | `cargo run --features gtk-backend --example gui_widget_button` |
| macOS | `cocoa-backend` | `cargo run --features cocoa-backend --example gui_widget_button` |

Native examples open windows and need the host toolkit and display. On Linux,
`bash scripts/run_widget_examples_headless.sh` supplies the Xvfb smoke lane.
Serialize screenshot captures across all sessions sharing the display.

Validate documentation and repository hygiene without a Rust build:

```bash
python scripts/check_backlog.py
python scripts/check_backlog_test.py
python scripts/check_example_coverage.py
python scripts/check_book.py
python scripts/check_book.py --self-test
python scripts/check_mojibake.py
python scripts/check_claims.py
```

Use your configured Python interpreter (`python3` on hosts without a `python`
alias). For documentation-only changes, run the relevant checkers rather than
unrelated native builds; validate any changed commands or examples separately.

`cargo test` compiles examples but does not run the `#[test]`s inside
`examples/*.rs`. After changing an example or `examples/common/*`, also run
`cargo test -p native-gui-examples --examples` (CI runs `cargo test --examples`).

## Code style

- Keep public API additions small and backend-agnostic.
- Prefer additive changes over breaking changes.
- Keep examples focused on one capability per file.
- Keep docs and behavior in sync.

## Pull request checklist

- [ ] Scope is documented and linked to an issue.
- [ ] Tests added or updated.
- [ ] Agent-authored changes follow the [agent verification contract](docs/guides/agent-verification-contract.md):
  - owning test target run, with counts;
  - no expected value weakened to pass;
  - platforms reported as runtime-verified, compile-only or not run;
  - visual claims backed by actual-size frames.
- [ ] Native and Mock examples updated when relevant.
- [ ] New or changed `gui_*` windows follow the [resize guidelines](docs/guides/resize-guidelines.md) (layout root, flex-grow content, no clipping when shrunk).
- [ ] New kinds/properties follow the closed widget model (`ALL_KINDS`, `WidgetSpec`,
      applicability rows) with the Mock sweep green.
- [ ] Documentation updated.
- [ ] Book updated for user-visible changes (book-update skill; `python scripts/check_book.py` passes).
- [ ] cargo nextest run --profile ci passes locally.
- [ ] python scripts/check_backlog.py, python scripts/check_backlog_test.py, and python scripts/check_example_coverage.py pass.

## Community and sponsorship

If your company depends on Native GUI, consider sponsoring maintenance and roadmap work. See docs/business/marketing-launch-kit.md for sponsor messaging and positioning collateral.
