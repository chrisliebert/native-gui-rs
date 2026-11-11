# Agent verification contract

This is the contract for any agent (or human) who changes code, examples, captions, the book, or backlog status in this repository. It sits on top of `AGENTS.md`, the `backlog-dev` agent, and the `.agents/skills/` workflows (`dev-cycle`, `dispatch-wave`, `gallery-review`, `book-update`, `test-matrix`, `macos-verify`), and it does not replace them. Each section starts with a trigger. Apply a section only when its trigger fires. Small changes do not need every build on every platform.

It exists because rounds r6b–r9 of the book screenshot review kept finding the same procedural failures:
- rows marked `done` against the wrong test target;
- captions claiming platforms the picture contradicts;
- code fixes reported as visual fixes;
- a CSS change that shrank the whole printed book.

The [r9 intake in `docs/backlog.md`](../backlog.md) holds the evidence. Following this contract makes each of those failures visible before a row is closed. It does not guarantee that no regressions happen.

## 1. Inventory before you edit

**Trigger:** before the first edit for any row or request.

1. Write down the contracts the change can break:
   - platforms and backends: Mock, Win32, GTK4, Cocoa, Web, TUI;
   - the owning test targets (§2);
   - tests that cite a backlog ID in a comment (`git grep -n "B-nnnn"` for every ID the row names or the code comments cite);
   - book chapters (`book/meta/SOURCES.md`), captions, counts and claim-ledger rows that describe the surface.
2. Read every assertion near the code you will touch. A test comment such as `// B-1144 regression: all 6 columns fit within the right pane` is a contract, not an accident.
3. Shared helpers fan out. For example, `sqlite_explorer.rs` feeds both `mock_sqlite_explorer` and the showcase, and `examples/common/*` feeds `gui_*`, `mock_*` and showcase tours. List every consumer.

## 2. Reproduce on the owning test target

**Trigger:** any code or example change, and any claim that tests pass.

Plain `cargo test` and `cargo test -p <crate> <filter>` do **not** run tests that live inside `examples/*.rs`. Cargo only compiles examples in that mode. I verified this at `b9fca18d`:
- `cargo test -p native-gui-examples sqlite` passes, because it runs `tests/showcase_sqlite_scene_parity.rs` and `tests/showcase_tours.rs`;
- it never runs `mock_sqlite_explorer::tests::run_all_sqlite_explorer_checks`, which fails;
- only `--examples` or `--example <name>` lists that test.

| You changed | The owning target (run the whole target, not a filter) |
|---|---|
| `apps/native-gui-examples/examples/common/<app>*.rs` or `examples/{gui,mock}_<app>.rs` | `cargo test -p native-gui-examples --example mock_<app>`, plus every `tests/*.rs` that imports the module (`git grep -l <module> apps/native-gui-examples/tests`) |
| Several examples, or a shared helper | `cargo test -p native-gui-examples --examples` (CI runs `cargo test --examples`) and `cargo test -p native-gui-examples --all-targets --no-fail-fast` |
| A crate under `crates/` or `apps/` | `cargo test -p <crate> --all-targets`. Add the backend feature cells from the `test-matrix` skill on hosts that have the backend |
| Python under `scripts/` | that script's `--self-test` or `*_test.py`, then `python scripts/check_all.py` |

Rules:
- **Reproduce first.** For a defect fix, run the owning target before the fix and record the failure. If you cannot reproduce it, say so. Do not report a fix for something you never saw fail.
- **A filter that matched nothing is not a pass.** `0 passed; … N filtered out` means the test did not run.
- **Add a regression test** that fails before the fix and passes after it, in the owning target. Re-run the neighbouring tests in that target too, because they hold the contracts from §1.

## 3. Never weaken an expected value to go green

**Trigger:** a test, snapshot, visual baseline, threshold or audit count fails or would change.

1. Changing an asserted literal, snapshot, blessed baseline (`scripts/visual_regression.py --update`) or threshold is a **contract change**. It is allowed only when the row explicitly asks for it. When you make one, re-check every invariant that the old value protected.
   - Example: changing the asserted SQLite `id` width from 50 to 60 hides the failure, but the column floors then sum to 760 px against the 680 px B-1144 pane limit.
2. Re-blessing visual baselines follows [the Visual Regression Policy](../quality/visual-regression.md): a human looks at the image first, and you never lower a threshold to pass.
3. If the old value is wrong, write down why in the row, and keep or replace the invariant check (bounds, sums, fits-in-pane) in the same change.

## 4. Visual evidence

**Trigger:** a change to layout, widgets, labels, icons, captions or captures.

- **Inspect at actual size, before and after.** Compare the same frame from the same lane, and name the files.
  - Contact sheets are for triage only.
  - `update_screenshot_gallery.py --verify`, `visual_regression.py` PASS, `audit_visual_glitches.py` zeros and manifest counts are **coverage metadata**. They prove that files exist and still match a blessed hash. They do not prove the picture is correct.
- **Captures change only when asked.**
  - Write to the canonical `docs/screenshots/<lane>/` tree only when the user or the running workflow (for example `dev-cycle` Phase 2/8 without `skip captures`) asked for a recapture.
  - Otherwise capture into `target/` scratch (`gallery-review` Step 4).
  - Captures are always serialized.
- **Freshness and provenance.** A capture only shows the code that existed when it was taken. Record its lane, file, capture date, and the commit it was taken from. A source change after the capture means the picture is stale for that row.
- **Captions and counts are claims.**
  - Before writing "on all platforms", "Linux shows…" or "complete", open every pictured PNG it covers.
  - Derive counts from the generator (`python scripts/update_screenshot_gallery.py --stats`), never from prose.
  - "Complete" means N/N.
- **Native layout assumptions.** Before you reserve space or add decoration, check what each backend actually owns:
  - Who owns the menu bar or toolbar: the window frame or the content host (B-1413/B-1404 class).
  - Whether `set_icon` already draws a glyph: never also embed the glyph in the label (B-1440 class).
  - What insets the native control adds, such as cell spacing and borders (B-1404 class).

## 5. Platform honesty

**Trigger:** any statement that something works, renders, or is fixed on a platform.

- Only a native runtime run or capture on that platform verifies it. Cross-target `cargo check` (`macos-verify`) proves compilation only. Code reading is a hypothesis.
- Mock behaviour is not native semantics. For capability claims, check the real native property on each backend.
  - Example: a MultiSelect that renders a single-select `NSCollectionView` or an HTML `<select>` without `multiple` is not multi-select (B-1437/B-1438).
- An unavailable platform is reported as `not run (<reason>)` or `compile-only`, never as a pass. That is a valid result. It does not block a change whose acceptance does not need that platform. It does block any row whose acceptance names that platform's runtime or pixels.

## 6. Flaky and masked failures

**Trigger:** a test that fails and then passes on rerun, or a nextest result marked `FLAKY`. `.config/nextest.toml` sets `retries = 1` for the `ci` profile, so a single green run can hide a failure.

- Record the failure, then run the test in a loop to measure it, for example `for i in $(seq 50); do cargo test -p native-gui-examples --example mock_log_viewer test_worker_verified_spawn -q || echo FAIL $i; done`.
- File or extend a backlog row with the rate (B-1443 class).
- Never add retries, sleeps or longer timeouts to make it pass without a root cause.

## 7. Book print and PDF changes

**Trigger:** any change to print CSS or HTML transforms in `scripts/build_book_pdf.py`, to book images or tables, or to wide content.

Chrome scales the **whole document** down when any element is wider than the page. On main, B-1417's `word-break` change printed the book at about 84%, and on paper the page-count drop looked like an improvement (B-1436).

1. Build before and after: `python scripts/build_book_pdf.py -o target/book-before.pdf --keep-html` (and the same for `book-after.pdf`).
2. Compare:
   - the page count, and explain any change of more than a few pages;
   - the dominant body font size (10.5 pt) and the code size;
   - the cover is still full-bleed on page 1;
   - no heading or plate title is stranded at a page bottom;
   - no prose word is split mid-word;
   - the body word count is unchanged unless content changed.
   Use PyMuPDF or `pdftotext`. Run the post-build layout checker: `python scripts/check_book_pdf_layout.py <pdf> --html <compiled.html>` (verifies full-bleed cover ±1.5 pt, dominant body font 10.0–11.0 pt, and 0 stranded headings; B-1436 / B-1446).
3. View the changed pages, and a page before and after each change, at actual size.
4. Run `python scripts/check_book.py` as well. It reads Markdown, not the PDF.

## 8. Status reflects acceptance

**Trigger:** setting a backlog row to `done`, reopening one, or writing `Notes / Result`.

- `done` means every acceptance criterion in the row holds, with evidence recorded in this session.
- If the code is fixed but the row's acceptance needs a picture or a platform run that has not happened, choose one of two options:
  - keep the row `open` with `code fixed <hash>; visual pending <lane>`; or
  - split the recapture or runtime half into a new row (next free ID), and close only the code half.
- Write the evidence state with one of these phrases:
  - `confirmed fixed (pictured, <file>, <commit>)`
  - `code fixed, visual pending`
  - `compile-only`
  - `not run (<reason>)`
  - `hypothesis`
- Reopen rather than edit history. Append dated notes and keep earlier claims.

## 9. Repository state and other people's work

**Trigger:** before starting, before pushing, and before merging.

- `git fetch` and read the `main` commits that touch your scope (`git log --oneline HEAD..origin/main -- <paths>`). Re-run the owning targets after you take them in.
- Work in your own branch or worktree.
  - Never stash, reset, restore, clean or force-push someone else's work.
  - `dev-cycle` and the lane brief forbid git writes entirely.
- Never push to `main`. Merge `main` into a pushed branch rather than rebasing it.
- Merging a PR, tagging and publishing need the owner's explicit request.
- Re-read the highest `B-` ID on `main` **and** on open PRs before filing new rows.

## 10. Stop and report instead of closing

Stop, leave the row `open` or released, and report when any of these hold:
- the owning target fails for reasons you cannot fix in scope;
- passing would need a weakened expectation (§3);
- the acceptance needs a platform or recapture you cannot run (§5), unless it can be split (§8);
- the PDF scale, cover or page count changed unexpectedly (§7);
- `main` moved under your scope and the merged tree has not been re-verified.

## 11. Done report

Every completion report, row result or PR body includes:

- **Rows:** IDs and the status each was set to, with the acceptance criterion each one meets.
- **Changed paths.**
- **Commands:** each exact command with `passed / failed / ignored` counts and the target name. Write `not run (<reason>)` where a command was not run.
- **Platforms:** for each one, `runtime-verified`, `compile-only`, `not run`, or `hypothesis`.
- **Visual evidence:** before and after files, lane, capture date, source commit, and whether the frame was viewed at actual size. Otherwise `code fixed, visual pending`.
- **Book or PDF (when §7 applies):** pages before and after, body size, cover, and stranded titles.
- **Flaky or residual:** anything that failed once, was skipped, or stays open, with its row ID.
- **Repo state:** base commit, commits from `main` taken in, and confirmation that no unrelated work was touched.
