# Notepad & Calculator — Defense Analysis and Remediation Plan

> [!NOTE]
> **Synthetic AI Adversarial Review Notice:** All "Doctoral Dissertations", "PhD Defenses", "Examination Boards", "Academic Bodies", and named "Professors" in this document are **fictional, synthetic evaluation personas created via AI system prompts**. They do not represent real human beings, accredited academic institutions, or genuine doctoral degree proceedings. This simulation is an internal AI engineering evaluation methodology (formalized in `.agents/skills/technical-review/SKILL.md`) designed to conduct rigorous, multi-perspective adversarial code audits and derive actionable backlog items.

**Date:** 2026-09-07
**Scope:** `apps/native-gui-examples/examples/gui_notepad.rs`, `apps/native-gui-examples/examples/gui_calculator.rs`, and their surrounding conventions
**Method:** defense-style critical review — every claim below is reproducible from source citations, a fresh build/test baseline, and the project's own contract documents (`prd.md`, `AGENTS.md`, `docs/quality/test-plan.md`).
**Status of this document:** analysis + plan only. Remediations are tracked as backlog items B-033–B-038, B-052, B-186 and B-187 (see §6); IDs were renumbered on 2026-09-07 after repeated collisions with concurrent file-manager sprint rows (which use B-039…B-049), and again on 2026-09-12 (R-01 B-039→B-186, R-03 B-050→B-187) to resolve renewed collisions with the file-manager FS-201/FS-304b rows, which retain B-039/B-050.

## 1. Verdict

Both examples compile and launch, but neither would survive a defense on functional or convention grounds:

- The **calculator performs no arithmetic** — its "engine" concatenates token strings and echoes `UNDO`, `SQR`, `SQRT`, and `=` literally into the display (N-01).
- The **notepad's menu bar is decorative** — six menu items are created and attached but never handled (N-02).
- **Neither app has a headless `mock_*` counterpart** or a backend-agnostic core, violating PRD §7.1 and the `AGENTS.md` app-example convention, so none of the app logic has automated coverage (N-03, N-04).

The examples are structurally sound (feature-gating, declarative tree, close callbacks, `set_layout_root` in the calculator) and the repo is green at L0/L1/L2. The failures are functional (what the apps actually do) and architectural (where the app logic lives).

## 2. Verified baseline (fresh, this session)

| Check | Result |
|---|---|
| `cargo check --examples` (default features) | PASS |
| `cargo check --examples --features gtk-backend` | PASS |
| `cargo test` | PASS — 53 lib + 6 functional + 1 doc test |
| L3 native smoke (xvfb) | **not runnable locally** — `xvfb-run` absent; deferred to CI/scripting |
| `apps/native-gui-examples/examples/mock_notepad.rs`, `apps/native-gui-examples/examples/mock_calculator.rs` | **do not exist** |
| References to notepad/calculator in `tests/` or `src/` test modules | **none** |
| `gui_notepad` in README or any `scripts/` file | **absent** (calculator is in 4 run scripts and README's app-demo section) |

L0–L2 green confirms the compile gates work (B-001/B-002/B-013 are genuinely done). It also proves the automated suite exercises **zero** notepad/calculator behavior.

## 3. Findings

Severity: **Critical** = the example misrepresents library capability or fails its core purpose; **High** = user-visible defect or hard convention/PRD violation; **Medium** = quality or parity gap; **Low** = hygiene.

### N-01 (Critical) — The calculator computes nothing

`CalculatorState::press` (`apps/native-gui-examples/examples/gui_calculator.rs`, lines 56–63) only clears on `"C"` and otherwise does `self.display.push_str(token)`. The keypad maps `x²→"SQR"`, `√→"SQRT"`, `Undo→"UNDO"`, `=→"="` (lines 144–147). Consequences, all reproducible by reading the code:

- Pressing `2 + 3 =` yields the display text `"2+3="` — no evaluation.
- Pressing `x²` prints the literal characters `SQR` into the display; `√` prints `SQRT`; Undo prints `UNDO` and is not an undo of anything.

There is no parser, evaluator, or operand stack anywhere in the file. The example's raison d'être — demonstrating a real app on the library — is fake, and a reviewer comparing the README's "App-style demo" claim against the behavior will find the demo cannot perform `1+1`.

### N-02 (High) — Notepad's menu bar is inert

`apps/native-gui-examples/examples/gui_notepad.rs` creates and attaches File (New/Open/Save/Exit) and Edit (Copy/Paste) menus (lines 93–107), but the dispatch match (lines 124–149) handles only `WindowResized`, `TextChanged`, `SelectionChanged`, and `Clicked`. There is **no `UiEvent::MenuItemSelected` arm**, so every menu item is dead. Specifically:

- Exit does not quit (users can only close via the window decoration).
- Open/Save/New do nothing (only the toolbar button opens files).
- This contradicts the PRD GH-010 contract that menu items "report selection through shared events" and silently misleads any user who reaches for the menus.

### N-03 (High) — No headless counterparts; PRD pairing metric violated

PRD §7.1: "Every `gui_*` example has a matching `mock_*` counterpart." `AGENTS.md`: "App examples share a backend-agnostic core in `apps/native-gui-examples/examples/common/` … with thin native (`gui_*`) and headless (`mock_*`) entry points." Precedents exist and are recent: `gui_todo_board`/`mock_todo_board` (B-010) and `gui_file_manager`/`mock_file_manager` (B-023). Notepad and calculator ship native-only. (Note: `docs/quality/test-plan.md` line 31 claims mock binaries were removed, which is stale relative to these precedents and PRD §7.1 — worth fixing in B-038.)

### N-04 (High) — App logic is untestable by construction

All state, layout, and event-handling logic for both apps is inline inside `fn main` behind the gtk/windows `#[cfg]` gate, with a fallback `main` for default features. Consequently:

- `CalculatorState` has zero unit tests, and cannot have any while it lives there (it is never compiled under default features).
- The notepad load/save state machine has zero tests.
- No L1/L2 test in the suite touches these apps (verified by grep — no matches in `tests/` or `src/` test modules).

The suite's green 53+6 tests cannot catch N-01 or N-02, by design.

### N-05 (High) — Notepad blocks the UI thread on file I/O

`fs::read_to_string` and `fs::write` run inline inside the event-dispatch loop (`gui_notepad.rs` lines 159–187). A large file or slow/network filesystem freezes the window. This violates PRD §8.3 ("rendering and event handling must not block the UI thread") and GH-016 §10.16 ("non-blocking network and disk examples keep the UI responsive").

### N-06 (Medium) — Notepad cannot create or save-as

Save writes only to the previously opened path; with no open file it prints to stdout (line 182). "New" does nothing. There is no dirty-state tracking, so closing the window discards edits silently (no unsaved-changes prompt). `AlertDialog` (GH-007) is never used.

### N-07 (Medium) — User feedback via stdout/stderr; calculator display abuse

Notepad reports load/save outcomes via `println!`/`eprintln!` only. The calculator repurposes its **display label** for system messages: "Copied!", "Empty Paste!", "Calc v1.0" (About), "Scientific Mode" — destroying the user's current expression. Both apps have no status label and no real About dialog.

### N-08 (Medium) — Calculator clipboard is fake

Copy/Paste operate on `my_clipboard`, an app-local `String` (lines 213–241), not the OS clipboard. GH-008 documents `Ui::copy_to_clipboard`/`Ui::paste_from_clipboard`, which the calculator ignores — paste does nothing for users who copied elsewhere, and copy puts nothing on the system clipboard.

### N-09 (Medium) — Notepad missed the `set_layout_root` refactor

B-013 migrated calculator, `gui_event_dispatch`, and `gui_declarative_demo` to library-managed resize. Notepad still carries manual `WindowResized` → `compute_layout` plumbing (`gui_notepad.rs` lines 127–131, 155–157).

### N-10 (Low) — Duplicated poll loop

Both apps implement the same `dispatch_events` + 16 ms sleep busy loop — the exact pattern B-014 exists to remove.

### N-11 (Low) — Docs/scripts coverage gaps

`gui_notepad` appears in no README section and no run script; `docs/quality/testing-matrix.md` tracks only the 29 `gui_widget_*` examples, so app examples have no matrix cell at all. GH-018's "docs, examples, parity gates in sync" applies.

### N-12 (Low) — Hygiene

`add_button_row`'s `width` parameter is actually a flex weight; both apps swallow `set_text` results with `let _ =`; error paths are `eprintln!` only.

## 4. What holds up under scrutiny

- **Feature gating is correct** (B-002 verified): both compile under default and gtk-backend with proper fallback mains.
- **Canonical API usage**: `FileChooserDialog` usage matches `gui_widget_file_chooser_dialog.rs`; declarative builders (`Window`, `Container`, `Button`, `Label`, `TextArea`) are used idiomatically; `platform_backend::make_backend` is shared.
- **Window lifecycle** is wired: `on_window_close` sets the quit flag in both.
- **Calculator resize** already uses `set_layout_root` (B-013) — evidence the team pattern works.
- The examples are small, readable, and contain no platform-specific hacks (AGENTS.md respected).

## 5. Anticipated defense questions

**Q: "`cargo check --examples` passes — isn't everything fine?"**
A: L0 only type-checks. It cannot detect that `=` is concatenated rather than evaluated, that menu items are never dispatched, or that no mock pair exists. Green L0/L1/L2 with zero coverage of these apps is the point of N-04.

**Q: "Are app examples really required to have mock pairs?"**
A: Yes, by two independent authorities: PRD §7.1 (a success metric) and `AGENTS.md` (the documented convention for app-style examples). Todo-board and file-manager pairs are the in-repo precedent.

**Q: "Isn't a toy calculator acceptable for a demo?"**
A: A demo that appends `SQR` to the display when the user presses `x²` is a defect a reviewer will see in 10 seconds. Demos are marketing for the library's capability (PRD §6 narrative); a calculator that cannot add is the opposite of that.

## 6. Remediation plan

Ordered by dependency; each maps to a backlog item filed this session.

| # | Action | Severity addressed | Backlog |
|---|---|---|---|
| R-01 | Extract backend-agnostic cores: `apps/native-gui-examples/examples/common/notepad_core.rs` (document model: path, dirty flag, actions incl. menu semantics) and `apps/native-gui-examples/examples/common/calculator_core.rs` (expression state machine), mirroring `common/todo_board.rs`; thin native mains consume them | N-03, N-04 | B-186 |
| R-02 | Implement a real calculator engine in the core (digit entry, operators, `x²`/`√`/`%`, clear, undo) with pure unit tests; tokens never reach the display raw | N-01 | B-033 |
| R-03 | Create `apps/native-gui-examples/examples/mock_notepad.rs` + `apps/native-gui-examples/examples/mock_calculator.rs` headless walkthroughs on `MockBackend` (default features, CI-runnable) covering: open→edit→save round-trip, menu dispatch, calculator keypad→display sequences | N-03, N-04 | B-187 |
| R-04 | Wire notepad menus: `MenuItemSelected` → New/Open/Save/Exit/Copy/Paste (Exit quits; Open reuses the chooser flow) | N-02 | B-034 |
| R-05 | Notepad file-flow hardening: New/Save As, dirty tracking + unsaved-changes `AlertDialog` prompt, status label replacing stdout/stderr, bounded/off-thread I/O per GH-016 | N-05, N-06, N-07 | B-035 |
| R-06 | Calculator UX: `Ui::copy_to_clipboard`/`paste_from_clipboard` (GH-008), real About dialog, transient messages moved out of the display | N-07, N-08 | B-036 |
| R-07 | Notepad → `Ui::set_layout_root`, drop manual resize plumbing | N-09 | B-037 |
| R-08 | Docs/scripts sync: `gui_notepad` into README + run scripts, app-example rows in `docs/quality/testing-matrix.md`, fix the stale test-plan claim; adopt the B-014 runner when it lands | N-11, N-12 | B-038 |

Dependencies and cross-links: R-05's off-thread I/O is easiest once the GH-016 async bridge exists, but a bounded synchronous read with a status label is acceptable interim; B-014 (event-loop helper) is a dependency only for R-08's cleanup. B-019 (`app_data_dir`) should be adopted by the notepad core if any persistence is added.

## 7. Verification protocol (applies to every remediation)

1. `cargo check --examples` and `cargo check --examples --features gtk-backend` — PASS, no new warnings.
2. `cargo test` — new core unit tests visible in the lib/integration counts; the two mock walkthroughs run under default features.
3. `cargo run --example mock_notepad` and `cargo run --example mock_calculator` — exit 0 headless.
4. L3: `bash scripts/run_widget_examples_headless.sh` once `xvfb-run` is available (and CI); Win32 compile verified by the Windows CI job.
5. Doc sync check: `grep -r "gui_notepad" README.md scripts/ docs/quality/testing-matrix.md` returns matches in all three.
