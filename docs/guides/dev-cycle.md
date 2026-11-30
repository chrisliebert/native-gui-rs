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
| 0. Preflight | Green baseline: `cargo test`, `cargo check --examples` with native features for this host, clippy, and core/backlog/safety/doc checkers | `screenshot-review`, `security-audit-core` | `## Development cycle (date)` section in [`backlog.md`](../backlog.md) |
| 1. Review | Adversarial technical review of work landed since the last record | `technical-review` | Record in [`defense/`](https://github.com/chrisliebert/the-native-contract/blob/main/native-gui-docs/defense/README.md) plus remediation rows |
| 2. Capture | Fresh, **serialized** screenshot run + `inspect_screenshots.py` delta scan for every lane this host can capture | `screenshot-review` | Refreshed PNGs and manifest |
| 3. Visual triage | Cross-platform 5-lane visual sweep of changed and peer captures | `screenshot-review` | Visual-defect rows |
| 4. Triage | Classify open rows as dispatchable or gated (needs another OS, CI, or a human) | — | Lane map and gated list |
| 5. Waves | Run concurrent agent lanes with disjoint file scopes; route widget/security work and claim rows first | `dispatch-wave` (`add-widget`, `screenshot-review`, `security-audit-core`) | Closed rows |
| 6. Gate | Re-verify between waves; a regression becomes a P0 row at the head of the next wave | `screenshot-review`, `security-audit-core` | Green tree |
| 7. Bug hunt & security | Independently inspect cycle changes; run core unsafe/hygiene audit and adversarial penetration testing | `screenshot-review`, `security-audit-core`, `pen-test` | Fixed findings or explicitly gated/open rows |
| 8. Closeout | Re-capture changed examples; update `CHANGELOG.md`, claims and README; run offline go-live readiness checks | `screenshot-review`, `go-live` | Docs & release checks in sync |
| 9. Re-examination | Optional short re-examination of the P0/P1 findings this cycle closed | `technical-review` | Confirmed fixes, or re-opened rows |
| 10. Fix blockers | Classify every recorded blocker as resolvable, stale, host/CI-gated or external; fix the fixable ones one at a time under the claim protocol and report the residue | `screenshot-review` | Dated blocker-audit notes; each remaining blocker with its closing host/CI lane |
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
- **Claims stay accurate.** Gated rows are listed with the host or CI lane that
  can close them. Capability status in docs and the book never runs ahead of the
  [claim-evidence ledger](../quality/claim-evidence-ledger.md).

## Related

- [`screenshot-review`](../../.github/skills/screenshot-review/SKILL.md),
  [`technical-review`](../../.agents/skills/technical-review/SKILL.md),
  [`dispatch-wave`](../../.github/skills/dispatch-wave/SKILL.md),
  [`add-widget`](../../.github/skills/add-widget/SKILL.md),
  [`security-audit-core`](../../.github/skills/security-audit-core/SKILL.md),
  [`pen-test`](../../.github/skills/pen-test/SKILL.md),
  [`go-live`](../../.github/skills/go-live/SKILL.md)
- [Testing matrix](../quality/testing-matrix.md) and the
  [screenshot gallery](../screenshot-gallery.md)
