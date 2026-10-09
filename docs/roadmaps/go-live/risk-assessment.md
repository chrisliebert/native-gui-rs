# Native GUI Go-Live Risk Assessment

> **Status:** Planning baseline (2026-10-05) · **Scope:** the 8-phase go-live
> ([`go-live-plan.md`](go-live-plan.md)) and its cross-cutting workstreams.
>
> **Method:** each risk is scored for **Likelihood** (L) and **Impact** (I) on a
> 1–5 scale (5 = most likely / most severe). **Score = L × I.** Bands:
> **Critical ≥ 15**, **High 10–14**, **Medium 5–9**, **Low ≤ 4.** Every risk has an
> owner, a mitigation, and a kill/rollback criterion where one exists.

---

## 1. Risk register

| ID | Risk | L | I | Score | Band | Phase(s) | Owner |
|---|---|---|---|---|---|---|---|
| R-01 | **Private material leaks into a public repo** (book, defense archive, business docs, backlog ids, secrets) | 3 | 5 | 15 | **Critical** | 1–7 | maintainer |
| R-02 | **Irreversible `cargo publish` of a wrong/incomplete 1.0.0** (crates.io versions are immutable) | 2 | 5 | 10 | **High** | 8 | maintainer |
| R-03 | **Legal exposure from missing contributor terms or an unclear core-license/Premium boundary** | 3 | 4 | 12 | **High** | 7 | counsel + maintainer |
| R-04 | **Single-maintainer bus factor** — go-live + 5-year plans assume capacity that does not exist | 4 | 4 | 16 | **Critical** | all | maintainer |
| R-05 | **Overstated capability claims** (widget count drift, ADOPTERS internal examples, "production" wording) create trust/legal liability | 3 | 4 | 12 | **High** | 2, 7 | maintainer |
| R-06 | **Repo cutover breaks the private lab** (org submodule wiring, `[patch]`, CI, MCP backlog path) | 3 | 3 | 9 | **Medium** | 6 | maintainer |
| R-07 | **Public attack surface opens** (no `SECURITY.md`, no disclosure process, dependency supply chain) | 3 | 4 | 12 | **High** | 7 | maintainer |
| R-08 | **Export map misassignment** — a file lands in the wrong repo or is dropped, discovered after cutover | 3 | 3 | 9 | **Medium** | 3, 5 | maintainer |
| R-09 | **Version/changelog inconsistency** (0.1.1/Unreleased vs 1.0.0) ships to crates.io and README | 2 | 4 | 8 | **Medium** | 2, 8 | maintainer |
| R-10 | **Funding button 404s / Sponsors not onboarded** when repos go public | 2 | 2 | 4 | **Low** | 7 | maintainer |
| R-11 | **Announcement misfires** (stale press release, historical blog post, broken links) damages first impression | 2 | 3 | 6 | **Medium** | 7 | maintainer |
| R-12 | **Trial export passes but fresh clone fails** (environment-specific build, hidden path dep) | 2 | 3 | 6 | **Medium** | 5, 7 | maintainer |
| R-13 | **Book/defense-archive references survive in public docs** despite scrub (cross-links, generated files) | 2 | 5 | 10 | **High** | 2, 7 | maintainer |
| R-14 | **crates.io name squatting / typosquat** of `native-gui` or a backend crate name before publish | 1 | 4 | 4 | **Low** | 8 | maintainer |
| R-15 | **Scope creep during go-live** — feature work interleaved with the split destabilizes the green baseline | 3 | 3 | 9 | **Medium** | all | maintainer |

---

## 2. Critical and High risks — detail

### R-01 · Private material leaks into a public repo (Critical, 15)

**Why it matters:** the book is a possible commercial publication; the defense archive
contains adversarial review of the architecture; `docs/business/` contains pricing,
monetization research, and the EULA draft. A single leaked file is a competitive and
legal incident that cannot be un-published (GitHub caches, forks, search engines).

**Mitigations:**
- Phase 1 moves all private material under `private/` **before** any public repo is
  created (fresh snapshot commit, never filtered history — older revisions contain the
  references).
- Phase 2 installs `scripts/check_public_leaks.py` with four categories
  (`review-archive`, `business`, `book`, `backlog-id`) and wires it into CI so a
  regression fails the build.
- Phase 5 trial export leak-scans every exported repo (`leaks=0` required).
- Phase 7 fresh-clones each public repo and re-scans (`--scan-root`) before the
  visibility flip.
- Secret scan (`gitleaks detect --no-git`) in Phase 5 and Phase 7.

**Kill/rollback:** if any leak is found after a repo is public, the repo is set back to
private immediately, the leak is fixed, and the flip is re-attempted. A public leak that
has been forked is treated as a P0 incident: assess what was exposed, rotate any
secrets, and notify counsel (see R-03).

---

### R-04 · Single-maintainer bus factor (Critical, 16)

**Why it matters:** the five-year plans explicitly state the scope requires ~4
engineering FTE-equivalents against ~1 available. Go-live itself is a multi-week,
multi-phase effort with irreversible external steps. If the maintainer is unavailable
mid-cutover, the lab and the public repos can be left in an inconsistent state.

**Mitigations:**
- The `go-live` skill is **resumable by design**: `go_live_status.py` detects the
  current phase from repo state, so any session (human or agent) can pick up where the
  last one stopped.
- Every external/irreversible step requires explicit confirmation in the current turn —
  nothing irreversible happens unattended.
- The state file (`private/go-live/state.json`) records checkpoints
  (`trial-export`, `final-scan`, `template-on-crates-io`) so progress is durable.
- Keep the monorepo green after every bounded chunk; commit each chunk so work is never
  lost in a dirty tree.

**Kill/rollback:** if capacity is insufficient to finish a phase safely, stop at the
last green checkpoint. The split is additive — an incomplete split is a private
monorepo, which is a safe state. Do not force a partial cutover.

---

### R-02 · Irreversible `cargo publish` of a wrong 1.0.0 (High, 10)

**Why it matters:** crates.io versions are immutable. A published 1.0.0 with a broken
build, a missing file (bad `include` list), or a wrong license cannot be retracted —
only yanked, which leaves a permanent scar on the version.

**Mitigations:**
- Phase 5 runs `cargo package --workspace` / `cargo publish --dry-run -p native-gui-core` in
  the trial export **before** any real publish.
- Phase 8 publishes in strict dependency order
  (`native-gui-core` → `native-gui-mock` → backends → `native-gui`), waiting for each to index, and checks
  docs.rs after.
- `cargo login` and each `cargo publish` require explicit confirmation with the exact
  command shown.
- Verify the `include` list in [`crates/native-gui/Cargo.toml`](../../../crates/native-gui/Cargo.toml)
  captures everything needed (and nothing private) before publish.

**Kill/rollback:** if a published crate is defective, `cargo yank` it (it remains
visible as yanked), fix, and publish a patch (1.0.1). Communicate the yank to early
adopters. Prevent, don't cure — the dry-run in Phase 5 is the control.

---

### R-03 · Legal exposure (High, 12)

**Why it matters:** there is no standalone CLA and the selected core-license terms and
the boundary with any later Premium offering must be clear. Offering Premium before
counsel resolves the EULA placeholders would expose the commercial offering to
avoidable legal uncertainty.

**Mitigations:**
- [`legal-review-package.md`](legal-review-package.md) is a gap checklist + drafts for
  **qualified counsel** to finalize — the maintainer does not self-opine on law.
- Before the Phase 7 flip, counsel reviews the public-launch items: CLA, selected core
  license and boundary, governance/disclosure files, trademark, privacy, and funding.
- EULA placeholders are not a public-launch gate; defer the Premium offering until
  counsel finalizes its commercial terms.
- The public `LICENSE` reflects the maintainer's recorded choice (MIT-only or
  `MIT OR Apache-2.0`); any Premium terms stay separate and are not required to use the
  open-source core.

**Kill/rollback:** if counsel cannot finalize commercial terms before the target date,
the repos can still go public under the selected, reviewed open-source license while
the Premium/EULA offering is deferred. The open-source launch does not depend on the
commercial contract being final.

---

### R-05 · Overstated capability claims (High, 12)

**Why it matters:** PRD says 26 widgets, README says 32; `ADOPTERS.md` lists internal
examples as "production apps"; the launch post is a historical draft. Overstating
capability to a public audience is a trust and (potentially) legal problem, and it
undermines the claim-evidence ledger discipline the project already maintains.

**Mitigations:**
- Reconcile the widget count so README, PRD, and the claim-evidence ledger agree
  (workstream 2.1).
- Relabel `ADOPTERS.md` entries honestly (first-party examples vs external adopters) or
  remove them (workstream 2.3).
- Refresh the press release and launch post from current, evidenced capability
  (workstream 2.5; [`release-announcement.md`](release-announcement.md)).
- The `check_claims.py` ledger discipline already requires `supported` rows to have
  runtime-backed evidence — extend that discipline to the public README.

**Kill/rollback:** if a claim cannot be evidenced, remove it from the public surface.
Under-claiming is always safer than over-claiming at launch.

---

### R-07 · Public attack surface opens (High, 12)

**Why it matters:** a public repo with no `SECURITY.md` and no disclosure process
invites uncoordinated disclosure of any vulnerability found. The dependency tree
(windows-rs, gtk4-rs, objc2, taffy, etc.) is also a supply-chain surface.

**Mitigations:**
- Create `SECURITY.md` (vulnerability disclosure: contact, scope, response SLA) before
  the Phase 7 flip (workstream 2.2).
- Run a secret scan in Phase 5 and Phase 7.
- Keep the dependency set minimal and feature-gated (backends off by default) — the
  existing design already limits the default attack surface to the Mock backend.
- Pin and review dependencies; the `package-allowlist` script
  ([`scripts/check_package_allowlist.py`](../../../scripts/check_package_allowlist.py))
  already constrains the set.

**Kill/rollback:** if a credible vulnerability is reported post-launch, follow the
`SECURITY.md` process: triage, fix in the lab, publish a patch, and disclose per the
SLA. The private lab is the safe place to develop the fix.

---

### R-13 · Book/defense references survive scrub (High, 10)

**Why it matters:** the book and defense archive are referenced pervasively (cross-links
in decisions, roadmaps, the claim ledger, generated files). A single surviving link in
a public file defeats the privacy of the book and the review archive.

**Mitigations:**
- The `book` and `review-archive` leak categories in `check_public_leaks.py` catch
  links, titles, and defense-archive wording.
- Phase 2 works from `--verbose` output, highest-count files first, so the densest
  references are scrubbed first.
- Phase 7 fresh-clone re-scan is the final gate before the flip.

**Kill/rollback:** any surviving reference found post-flip is a P0: set the repo
private, scrub, re-scan, re-flip.

---

## 3. Medium and Low risks — summary

| ID | Risk | Mitigation (summary) |
|---|---|---|
| R-06 | Cutover breaks the lab | Re-run export at final HEAD; verify submodule + `[patch]` + CI + MCP backlog path in the lab before declaring Phase 6 done; the lab is private so a break is contained. |
| R-08 | Export map misassignment | `go_live_status.py` fails on any unassigned/ambiguous file; Phase 5 trial export builds every repo so a dropped file breaks the build. |
| R-09 | Version/changelog inconsistency | Reconcile to 1.0.0 in workstream 2.1 before the Phase 2 overlay and the Phase 8 publish; `cargo publish --dry-run` surfaces version issues. |
| R-10 | Funding button 404s | Verify Sponsors onboarding or remove `FUNDING.yml` before the flip (workstream 2.3). |
| R-11 | Announcement misfires | Refresh press release + launch post from current evidence; review README/LICENSE/links in Phase 7; sequence channels in [`release-announcement.md`](release-announcement.md). |
| R-12 | Trial passes, fresh clone fails | Phase 7 fresh-clones each repo to a temp dir and re-runs the full check set — this is the control for environment-specific failures. |
| R-14 | Crate name squatting | Check `https://crates.io/api/v1/crates/<name>` for all six crate names before Phase 8; if squatted, resolve before publish (crates.io has a name-reclaim process for legitimate owners). |
| R-15 | Scope creep during go-live | The skill enforces **one bounded chunk per invocation** and a green baseline after each; feature work is deferred to the backlog, not interleaved with the split. |

---

## 4. Residual risk and acceptance

After the mitigations above, the residual risk profile is:

- **R-01 (leak)** and **R-13 (book reference)** are reduced to Low by the layered
  leak-guard + trial-export + fresh-clone gates. Residual: a reference in a generated
  or binary file the scanner does not read — accepted, monitored by the CI leak guard.
- **R-02 (publish)** is reduced to Low by the dry-run + ordered publish + confirmation
  gates. Residual: an undiscovered packaging defect — accepted, mitigated by yank +
  patch.
- **R-03 (legal)** is transferred to counsel. Residual: counsel availability —
  accepted, with the fallback of launching under the selected open-source core license
  without the Premium offering.
- **R-04 (bus factor)** is the dominant residual risk. It is **accepted** because the
  work is resumable, checkpointed, and additive; the safe state at any interruption is
  a private monorepo.

**Acceptance criterion for go-live:** no Critical or High risk is open and unmitigated
at the Phase 7 flip; all Critical/High risks have their mitigations verified by the
phase's exit criteria.
