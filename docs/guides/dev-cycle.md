# Composite development cycle (`/dev-cycle`)

`/dev-cycle` is the agent workflow for one full review-and-burn-down loop in Native GUI.
It runs the project's quality skills in a fixed order and stops once no
dispatchable backlog rows remain for this host.

The procedure is defined in the skill file
[`.github/skills/dev-cycle/SKILL.md`](../../.github/skills/dev-cycle/SKILL.md),
which is mirrored in `.agents/skills/dev-cycle/`. This guide covers what a
maintainer should expect from a cycle and how to steer it.

## Phases

| Phase | What happens | Owning skill | Output |
|---|---|---|---|
| 0. Preflight | Green baseline: `cargo test`, `cargo check --examples` with native features for this host, clippy, and backlog/doc checkers | `test-matrix` | `## Development cycle (date)` section in [`backlog.md`](../backlog.md) |
| 1. Review | Adversarial defense examination of work landed since the last record | `phd-review` | Record in [`defense/`](../defense/README.md) plus remediation rows |
| 2. Capture | Fresh, **serialized** screenshot run for every lane this host can capture | capture scripts | Refreshed PNGs and manifest |
| 3. Gallery review | Visual sweep of the changed captures | `gallery-review` | Visual-defect rows |
| 4. Triage | Classify open rows as dispatchable or gated (needs another OS, CI, or a human) | — | Lane map and gated list |
| 5. Waves | Run concurrent agent lanes with disjoint file scopes; each lane claims its rows first | `dispatch-wave` | Closed rows |
| 6. Gate | Re-verify between waves; a regression becomes a P0 row at the head of the next wave | `test-matrix` | Green tree |
| 7. Bug hunt | Independently inspect cycle changes after the wave loop; claim and fix actionable regressions, add tests, and verify | Backlog + `test-matrix` | Fixed findings or explicitly gated/open rows |
| 8. Closeout | Re-capture changed examples; update `CHANGELOG.md`, the book, claims and README | `book-update` | Docs in sync |
| 9. Re-examination | Optional short re-examination of the P0/P1 findings this cycle closed | `phd-review` | Confirmed fixes, or re-opened rows |
| 10. Fix blockers | Classify every recorded blocker as resolvable, stale, host/CI-gated or external; fix the fixable ones one at a time under the claim protocol and report the residue | backlog + `test-matrix` | Dated blocker-audit notes; each remaining blocker with its closing host/CI lane |
| Report | The final report, including what the blocker pass fixed and what remains | — | Summary to the user |

Phases 5 and 6 repeat until one of these holds:

- the dispatchable set is empty;
- only gated rows remain;
- two consecutive waves close zero rows (a stall);
- the wave cap is reached (default 8).

Standalone `/dispatch-wave` instead defaults to a **rolling drain**: its lane
count is a concurrency ceiling, and it verifies completed lanes and refills
freed slots from the latest backlog while unrelated lanes continue. Newly
added rows and newly satisfied dependencies join that same run. For example,
with 10 slots and five accepted completions, up to five conflict-free replacement
batches can start without waiting for the remaining five agents. It has no
default batch cap and finishes only after final verification and a fresh backlog
scan find no host-dispatchable work. Gated or blocked rows remain explicitly
reported; a failed gate or handoff is a partial stop, not completion.

`/dev-cycle` explicitly invokes `/dispatch-wave single-batch` so its own
between-wave gates, wave cap, and stall limit remain effective.

## Invoking and steering

- `/dev-cycle` runs everything with defaults and does not ask for parameters.
- Arguments narrow the run, for example:
  - `/dev-cycle scope: Cocoa layout; 4 lanes; max 6 waves`
  - `/dev-cycle skip review`
  - `/dev-cycle waves only`
  - `/dev-cycle skip bug hunt` (explicit opt-out; the default is to run it)
- `/dev-cycle resume` reads the cycle section of the backlog and continues from
  the first incomplete phase.
- The coordinator never commits. You review the combined diff and commit
  when the cycle reports.

## Ground rules

- **The backlog is the source of truth.**
  - Lanes claim rows through `native-gui-mcp` (`backlog_claim`) before editing anything.
  - Liveness is judged by claims, not by session transcripts.
  - In `/dev-cycle`'s single-batch mode, rows added mid-cycle are triaged at the
    next wave boundary. Standalone `/dispatch-wave` triages them during the run
    and on every refill.
- **Closing a row follows the [agent verification contract](agent-verification-contract.md).**
  - Use the owning test target.
  - Never weaken an expected value to pass.
  - Claim a platform only with a native run.
  - Code fixed without a fresh picture stays `visual pending`.
- **Captures are serialized.**
  - Never run two capture runs at once.
  - Lanes never write into `docs/screenshots/`; the coordinator re-captures in Phase 8.
- **Lanes are isolated.**
  - Each lane has its own `CARGO_TARGET_DIR` and a disjoint file scope.
  - A scope stays reserved until its owner stops and verification passes.
    Different row claims never authorize simultaneous edits to the same files.
  - Rows that span lanes get a dedicated single-lane wave.
- **The coordinator's time matters.**
  - No long blind `sleep`s; waits are at most about 60 s each.
  - Between checks, the coordinator does lane-safe work: drafting the next
    wave's briefs, gating rows that are already done, and reviewing finished
    diffs.
- **Claims stay honest.** Gated rows are listed with the host or CI lane that
  can close them. Capability status in docs and the book never runs ahead of the
  [claim-evidence ledger](../quality/claim-evidence-ledger.md).

## Related

- [`phd-review`](../../.agents/skills/phd-review/SKILL.md),
  [`gallery-review`](../../.github/skills/gallery-review/SKILL.md),
  [`dispatch-wave`](../../.github/skills/dispatch-wave/SKILL.md),
  [`test-matrix`](../../.github/skills/test-matrix/SKILL.md),
  [`book-update`](../../.github/skills/book-update/SKILL.md)
- [Testing matrix](../quality/testing-matrix.md) and the
  [screenshot gallery](../screenshot-gallery.md)
