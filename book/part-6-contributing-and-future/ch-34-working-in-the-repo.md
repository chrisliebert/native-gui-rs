# Chapter 34 — Working in the Repository

![Chapter 34 Illustration](../media/ch34-1792464323997-e464e59d.jpg)

> **The Assembly by the Lake**  
> *Beside a tranquil lake where a classical rotunda temple stands half-submerged in the evening tide, a fellowship of cloaked architects gathers in council. Spread out before them on the shoreline is an intricate map of branching river channels. Nearby on a pillar marked "34", an hourglass, a seal, and an iron key mark where collective bargains are struck beneath indifferent stars.*
>
> **The Engineering Reality**  
> A group of builders meets by the water with one shared map. Many people, and many automated agent sessions, work in this repository at the same time, and they need the same thing: rules everyone follows. This chapter covers them: how the crates are laid out, the hygiene checks (`check_all.py`), the test commands, the shared backlog where work is claimed before it starts, and the checklist every pull request has to pass.

Picture two people fixing the same bug on the same afternoon without knowing it.
Both finish. Both open pull requests. One of them wasted the day, and the merge is a
mess. Now picture that with a dozen contributors, some of them human and some of
them AI coding agents working in parallel. That is the problem this chapter solves.

This chapter is for people about to change the codebase. It covers the conventions
that keep a project with many contributors and many *agents* navigable, the
checklist a change must pass, and the shared **backlog** (the project's to-do list
in `docs/backlog.md`) with its rule that you claim an item before you start, so
parallel sessions do not step on each other. Most of it is portable to any serious Rust project; all of it
is binding here.

**In this chapter:**

- The ten conventions, each with its rationale.
- The backlog protocol: statuses, claiming, and the checker.
- The PR checklist and what reviewers look for.
- Doc-first, examples discipline, and the improvement loop.
- Skills as encoded process (including the one that maintains this book).
- Concurrency: how multiple sessions work one repository.

## Prepare your host

Start with the [developer environment setup](../../CONTRIBUTING.md#developer-environment-setup).
Every host needs Git, Rust, and Python 3 for the repository scripts. Default
features use Mock, so native toolkit and screenshot dependencies are unnecessary
for the first `cargo test`.

For GTK4 development on Ubuntu/Debian, install the recommended build and capture
packages:

```bash
sudo apt-get install -y build-essential pkg-config libgtk-4-dev \
  libx11-dev libxtst-dev xvfb xauth xdotool imagemagick
```

Xvfb gives you an isolated X11 display; `xdotool` finds the app window by PID
without a window manager; ImageMagick provides `import` for window-scoped images.
Check `command -v xvfb-run xauth xdotool import` before capture: a package being
installed does not guarantee the command alias exists. Prefer `xdotool` to the
`wmctrl` fallback in bare Xvfb, where no window manager publishes a client list.

On Windows, install MSVC Build Tools with the Desktop development with C++
workload and a Windows SDK. On macOS, install Xcode Command Line Tools and use
your architecture's native Rust target. The Cocoa capture lane uses built-in
`screencapture` and `osascript`; it needs a graphical session and the appropriate
Screen Recording permissions, not Xvfb.

> **Platform note.** A native build, a native runtime check, and a screenshot are
> different evidence. Win32 and Cocoa capture require logged-in desktops; GTK
> capture uses isolated Xvfb. Serialize capture runs across shared sessions.
> Even a scratch capture can regenerate shared manifest/gallery metadata.

## The conventions

`AGENTS.md` and `CONTRIBUTING.md` are the authorities; here they are, each with the
reason it exists.

1. **Mock first, then parity.** New behavior must work on Mock and at least one
   native lane; a widget is "done" at Mock + GTK4 + Win32 + Cocoa parity. *Why:* the Mock
   layer is the semantic oracle; parity without a reference lane is guesswork.
2. **The `Ui::set_*` pattern.** Look up the spec, validate the kind, update the
   field, forward to the backend; the backend repeats the guard. *Why:* one
   validation shape makes a hundred methods reviewable, and typed refusals replace
   silent no-ops (Chapter 5).
3. **Additive changes.** Prefer new `WidgetKind` variants and `WidgetSpec` metadata
   over per-backend APIs; keep the public surface small and shared. *Why:* every
   added public primitive multiplies across four desktop parity lanes (and outward to Web and TUI) and the book.
4. **Native examples plus headless tests.** One `gui_widget_<name>` example per
   capability; headless coverage lives in tests and walkthroughs. *Why:* examples
   are the runnable documentation; tests are the proof; conflating them produces
   either flaky tests or undocumented examples.
5. **Platform work lives in the library, never in examples.** No `#[cfg(target_os)]`
   workarounds inside application code. *Why:* every example hacks around a gap
   multiplies the gap; the library absorbs the fix once (Chapter 29 is the case
   study).
6. **App examples share a backend-agnostic core** in
   `apps/native-gui-examples/examples/common/`, with thin
   `gui_*` and `mock_*` entry points. *Why:* it is the only structure that keeps
   app logic testable and the examples representative of real library usage (Part V).
7. **Examples must compile with default features.** CI runs `cargo check
   --examples` with no features; native code is feature-gated behind fallback
   `main`s. *Why:* the default-features build is the cheapest universal gate.
8. **The improvement loop.** Treat every example/doc edit as an API audit: fix gaps
   in the library when you can, file backlog rows when you cannot. *Why:* this is
   where most of the library's real features came from (`set_layout_root`,
   `app_data_dir`, context menus…).
9. **The book stays current.** User-visible changes update the chapters that own the
   touched files, the outline, and the polish log, via the `book-update` skill.
   *Why:* documentation that is not maintained in the same session as the code is
   documentation that is wrong by Friday (this very chapter is maintained this way).
10. **Release messaging stays accurate.** `CHANGELOG.md` reflects real work; `README`
    claims match the matrix. *Why:* the project's credibility is its product.

## The backlog protocol

`docs/backlog.md` is the single shared work queue — used by humans and by concurrent
agent sessions (Chapter 35's workstreams assume it). The protocol, compressed:

- **Rows have 8 columns** (`ID | Priority | Item | Source | Status | Claimed by |
  Plan | Notes / Result`) and one of three statuses: `open`, `claimed`, `done`.
- **Claim before working.** Pick the highest-priority `open` row; set it `claimed`
  with your name + UTC timestamp and a short plan; verify the edit saved. Never
  edit another session's `claimed` row; a claim untouched for 24 h may be taken over
  with a note.
- **One item at a time.** Mark `done` (with verification evidence in
  `Notes / Result`) before claiming the next.
- **History is additive.** Never delete rows; renumbering happens only through
  documented hygiene (this repository's own `B-030` row records a full renumbering
  with a mapping — the retired-ID list at the top of the file is that history).
- **New items carry their source** (the failing run, review, or doc that justifies
  them). IDs are assigned in filing order; the file's table is not sorted — priority
  decides, not position.
- **Hygiene is automated.** `python scripts/check_backlog.py` validates the table
  (cell counts, unique IDs, valid status/priority, single contiguous table, claim
  freshness, resolved references); `--fix` repairs malformed rows. The checker has
  its own fixture tests (`check_backlog_test.py`).
- **Content loss is guarded twice.** `scripts/check_corruption.py` fails on the
  placeholder idioms a truncated write leaves behind (a promise that the original
  content survives, an ellipsis-only `// ...`). `scripts/check_content_shrink.py`
  covers the case that guard cannot see: a commit that deletes most of a file and
  replaces it with plausible prose. It scans the newest commit for tracked text
  files that lost more than half their lines with no rename and no matching
  rewrite, reporting already-triaged history from
  `scripts/content-shrink-allowlist.txt` as `known`. A finding from either guard is
  a **P0**: repair by reading the good bytes from the revision that predates the
  corrupting commit and writing the file back — never patch the stub.
  `python scripts/recover_worktree.py --auto` performs exactly that repair: it
  resolves each flagged file's last healthy revision, restores it (including
  damage that has already been committed), and re-runs both guards. When the
  damage is still being produced by a live session, the cycle does not trade
  blows with it — it probes for liveness, records a `P0` with the exact restore
  command, escalates, and repairs once the writer is quiet.
- **Size is guarded too.** The same shrink checker compares the working tree and
  the index against HEAD, so content lost in uncommitted work is caught as well
  as damage inside commits (reviewed exceptions live in
  `scripts/worktree-shrink-allowlist.txt`). Because the active backlog renders one
  giant row per item, `python scripts/archive_backlog_done.py` moves the completed
  tail into `docs/archive/backlog-archive.md`; `check_backlog.py` warns once more
  than 60 completed rows are active or a cell passes 1,200 characters.

The backlog is not bureaucracy; it is the project's memory and its concurrency
control in one file. When something is deferred, the deferral gets a row *with the
reason* — which is why this book can cite evidence for nearly every claim it makes.

The workflow those rules encode, as one picture:

```mermaid
flowchart TB
    subgraph TIER1 ["1. Scoping & Implementation"]
        direction LR
        A["Pick highest-priority<br/>open row"] --> B["Claim: status +<br/>name + plan"]
        B --> C{"New<br/>capability?"}
        C -- yes --> D["Doc-first: roadmap<br/>& reference"]
        C -- no --> E["Mock implementation +<br/>unit & functional tests"]
        D --> E
        E --> F["Native lane parity<br/>behind feature gates"]
    end

    subgraph TIER2 ["2. Verification & Closeout"]
        direction LR
        G["Headless walkthrough<br/>app pair scenarios"] --> H["Named gates: tests,<br/>examples, clippy, hygiene"]
        H --> I["Docs, README, CHANGELOG,<br/>book chapter sync"]
        I --> J["Mark row done with<br/>evidence, then loop"]
    end

    TIER1 --> TIER2
```

*Figure 34.1: The change workflow every backlog row follows — claim before work,
doc-first for new capability, the Mock oracle before native parity, named gates,
same-session documentation sync, and an evidence-bearing close (this chapter's
conventions, compressed).*

## The PR checklist

The shape of a mergeable change:

- [ ] Behavior implemented Mock-first with the lane parity the capability requires.
- [ ] Guards and typed errors in every layer (no silent no-ops).
- [ ] Example updated or added; `cargo check --examples` (default features) passes.
- [ ] Tests: unit (positive + negative), functional where applicable, and the
      every-kind canary updated for new kinds.
- [ ] The example-coverage checker passes
      (`python scripts/check_example_coverage.py`).
- [ ] The DX acceptance metrics hold (`python scripts/check_dx_metrics.py --run`):
      the starter template renders onto the prelude, builds with default features,
      and runs on the Mock backend, and the tutorial's first sample stays inside
      its line budget.
- [ ] Docs synced: widget reference, README table, roadmap status; backlog row
      updated to `done` with the evidence.
- [ ] Book updated for user-visible changes (`book-update` skill).
- [ ] PR text states the evidence rung you actually ran (Chapter 22's grammar).
- [ ] CI green; the PR names anything CI covers that you could not run locally.

Reviewers in this project look for five things, in order: *guards* (can this call
silently do nothing?), *tests* (does the negative path exist?), *parity* (which lanes
are claimed, with what evidence?), *examples* (does the claimed capability have a
runnable demonstration?), and *documentation truth* (does any sentence overstate the
matrix?). Style debates come last; architecture debates cite the roadmap.

## Skills: encoded process

### Package-aware MCP verification

The [`native-gui-mcp` server](../../tools/mcp/README.md) exposes backlog coordination,
verification planning, bounded execution and pure authoring helpers. Its
workspace-path migration (B-1065) reads examples from
`apps/native-gui-examples/examples/`, discovers the E2E driver in `crates/native-gui-mock/`
and reference suites in `apps/native-gui-examples/tests/`, and routes changes by their
actual crate or app paths. Retired root `src/`, `examples/` and `tests/`
directories are not fallback resources. A missing source returns an I/O error,
not an empty success-shaped catalog.

Choose a package explicitly when reproducing a tool's output. The shared Mock
lane includes `native-gui-core`, which is outside the workspace's default members;
example execution selects `native-gui-examples`. These commands mirror the server's
documented lanes:

```bash
cargo test -p native-gui-core -p native-gui-mock -p native-gui -p native-gui-examples
cargo run -p native-gui-examples --example mock_text_editor
cargo test -p native-gui-mock --features e2e --lib
cargo test -p native-gui-examples --features e2e --test e2e_reference_suites
```

`verification_plan` reports host availability; it does not execute a lane.
`example_run` accepts only validated `mock_*` examples and never opens an
interactive native window. Native lanes select the backend package as well
as the facade. Package-aware dispatch preserves the runner's existing command
allowlist, timeout, output caps and path guards. A dependency build failure
still fails the tool; it is not proof that the requested scenario ran.

The repository encodes recurring workflows as skills, each a short document an
agent or human follows. `.agents/skills/` is the runtime-discovered copy and
`.github/skills/` is its mirror; the two must stay byte-identical, which
`scripts/check_skill_parity.py` enforces in CI (`--fix` re-syncs the mirror).

| Skill | For |
|---|---|
| `add-widget` | The nine-step widget porting flow (Chapter 23) |
| `test-matrix` | Choosing what to run on the current host (Chapter 24) |
| `cocoa-backend` | macOS lane work (Chapter 21) |
| `macos-verify` | Cross-target verification from any host (Chapter 21) |
| `macos-dev` | Planning and executing native macOS/Cocoa work |
| `gallery-review` | The screenshot review loop (Chapter 25) |
| `book-update` | Maintaining this book (Appendix F) |
| `dispatch-wave` | Rolling backlog drain: verify finished lanes and refill free slots while unrelated agents continue |
| `dev-cycle` | The composite loop: review, capture, gallery triage, then backlog waves until only host-gated rows remain |
| `phd-review` | Adversarial architecture review that files remediation rows |
| `pen-test` | Adversarial input/IPC injection, fuzzing, resource-exhaustion chaos, and exploit-prevention audits (Chapter 40) |
| `security-audit-core` | Focused security, hygiene, and integrity audit of core and backends (SAFETY comments, FFI boundaries, zero-network) |
| `go-live` | Driving monorepo split into public core/apps/tools/template crates and publication readiness |

The pattern is worth copying wholesale: when a workflow has more than three steps and
gets repeated, write it down where the tooling will find it. A skill is cheaper than
a wiki page and is read at the moment of need.

## Concurrency: many sessions, one repository

This project is developed by multiple concurrent sessions (human and automated),
which is why several conventions look over-engineered until you understand this
context:

- The **backlog claiming protocol** prevents double-work and conflicting claims.
- **Additive edits** (append rows, update your own status) avoid the merge conflicts
  that rewriting shared files creates.
- **Same-session book updates** keep prose near the change that invalidated it.
- **Explicit evidence tiers** let a session that cannot run a lane hand off cleanly
  ("compile-verified here; needs the Windows CI cell") instead of leaving a mystery.

With [`dispatch-wave`](../../.github/skills/dispatch-wave/SKILL.md), you set a
concurrency ceiling, not a fixed total number of batches. The coordinator rescans
the live backlog as lanes finish, verifies each completed batch, and fills free
slots with conflict-free work while unrelated agents continue. Newly filed rows
and newly satisfied dependencies participate in the same run. Ten slots with five
verified completions can accept five replacement batches without a whole-wave
barrier.

Row claims and file ownership solve different problems. A lane reserves every
file it needs, including tests and book updates, until its owner stops and its
verification passes. Two agents with different row claims still cannot edit the
same file. Cross-cutting work waits for its combined scopes to become free; the
coordinator stops refilling those scopes so it gets a turn. Final gates and a fresh
backlog scan must find no dispatchable work before the drain reports success.
Host-gated rows and unresolved blockers are listed explicitly, not called done.

The [`dev-cycle` guide](../../docs/guides/dev-cycle.md) describes the deliberate
exception: that composite workflow requests `dispatch-wave single-batch` and
keeps its own repo-wide gate, cap, and stall accounting between waves.

If you contribute alongside an agent session: follow the same protocol, claim rows
the same way, and expect your PR review to ask for the same evidence. The protocol
does not care who (or what) holds the claim — only that one holder owns one row.

## Summary

- There are ten conventions, each with its reason. The two everything else rests on
  are "build it in Mock first, then reach parity" and "platform work belongs in the
  library, not in apps."
- The backlog is the coordination core: claim before work, one item at a time,
  additive history, sourced rows, automated hygiene.
- The PR checklist turns the conventions into a merge gate; reviewers check guards,
  negative tests, evidence tiers, examples, and documentation truth — in that order.
- Workflows are encoded as skills at the point of need; the same device maintains
  this book.
- Working in parallel is planned for, not hoped for: claim the item, add to history
  instead of rewriting it, update the docs in the same session, and hand off with
  the evidence written down.

## Try it

1. Run the hygiene checker (`python scripts/check_backlog.py`) and then read three
   `done` rows end to end. Note the evidence format — this is the standard your own
   project's issue tracker aspires to.
2. Take a small real desire ("my app needs X"), file it as a properly sourced
   backlog row with a plan, claim it, and complete it through the checklist. The
   enforced ritual is the training.
3. Read `.github/skills/test-matrix/SKILL.md` and run the decision procedure for your
   host. Compare the prescribed actions to what you would have run by instinct; note
   the gap.

*Sources:* `AGENTS.md`, `CONTRIBUTING.md`, `docs/backlog.md`,
`docs/guides/dev-cycle.md`,
`tools/mcp/README.md`, `tools/mcp/src/lib.rs`, `tools/mcp/src/verify.rs`,
`tools/mcp/src/authoring.rs`,
`scripts/check_backlog.py`, `scripts/check_corruption.py`,
`scripts/check_content_shrink.py`, `scripts/check_example_coverage.py`,
`scripts/check_dx_metrics.py`, `.github/skills/*`, `.github/workflows/ci.yml`.

**Next:** [Chapter 35 — The Road Ahead](ch-35-road-ahead.md) →
