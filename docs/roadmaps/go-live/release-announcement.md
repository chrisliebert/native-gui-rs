# Native GUI Release Announcement Plan

> **Status:** Planning baseline (2026-10-05) · **Trigger:** Phase 7 flip (repos public)
> and Phase 8 publish (1.0.0 on crates.io)
>
> **Sources:** [`press-release.md`](../../../docs/business/press-release.md),
> [`marketing-launch-kit.md`](../../../docs/business/marketing-launch-kit.md),
> [`launch-blog-post.md`](../../../docs/business/launch-blog-post.md),
> [`donations-and-sponsorship.md`](../../../docs/business/donations-and-sponsorship.md)
>
> **Principle:** announce **evidenced** capability only (risk R-05). Every claim in the
> announcement must be true of the public 1.0.0 release and backed by the repo or the
> claim-evidence ledger. Under-claim is always safer than over-claim at launch.

---

## 1. What is being announced

Two coupled events, announced as one story:

1. **native-gui is public** — the `native-gui`, `native-gui-apps`, `native-gui-tools`, and `native-gui-template` repos are
   live on GitHub under the organization selected and recorded for go-live.
2. **Native GUI 1.0.0 is on crates.io** — `cargo add native-gui` now works from the registry (the
   headline change from the current install-from-git instruction).

The narrative: *"Write once. Ship native. Test anywhere."* — a shared, backend-agnostic
widget API that compiles to genuine native controls on Windows (Win32), Linux (GTK4),
and macOS (Cocoa), plus a headless Mock backend for deterministic, display-free testing
in CI. State the license exactly as selected and verified in the public crate metadata.

---

## 2. Stale content that must be fixed before announcing

The existing assets predate go-live and contain references that will be **wrong or
broken** after the repo split. Fix these first (workstream 2.5):

| Asset | Problem | Fix |
|---|---|---|
| [`press-release.md`](../../../docs/business/press-release.md) line 11 | `cargo add native-gui --git https://github.com/chrisliebert/native-gui-rs --no-default-features` | Change to `cargo add native-gui` (crates.io) — the whole point of the launch |
| [`press-release.md`](../../../docs/business/press-release.md) line 18 | Links to `docs/screenshots` and `docs/business/native-gui-assurance.md` | Screenshots move to `native-gui-apps`; `docs/business/` is **private** (lab-only). Re-point to the public gallery in `native-gui-apps` and remove the Assurance link from the public press release (it is a private business doc) |
| [`press-release.md`](../../../docs/business/press-release.md) line 23 | "ADOPTERS.md (now includes internal tools and flagship examples)" | Reconcile with the honest `ADOPTERS.md` (workstream 2.3); do not list internal examples as external adopters |
| [`marketing-launch-kit.md`](../../../docs/business/marketing-launch-kit.md) | "canonical crate `native-gui` 1.0, the Native GUI library" (redundant/awkward); "0.67 MiB binary, 2.44 MiB private commit" | Clean the naming; verify the size figures against the current [`tools/size-probe`](../../../tools/size-probe) baseline before quoting them |
| [`launch-blog-post.md`](../../../docs/business/launch-blog-post.md) | Marked "Historical draft (2026-09-17)", predates native-gui branding | Rewrite as the current launch post, or write a fresh one (see §4) |
| [`blog/README.md`](../../../blog/README.md) + `blog/posts/` | September 2026 posts marked historical snapshots; `blog/` moves to `private/blog/` in Phase 1 | The public launch post should live in the **public** `native-gui` repo (or `native-gui-apps`), not the private `blog/` |

**Key constraint:** `docs/business/` is quarantined to the private lab in Phase 1. The
public announcement assets (press release, launch post, social copy) must therefore be
**re-authored into the public surface** (the `native-gui` repo or `native-gui-apps`), not linked from
the private business folder.

---

## 3. Channel plan (sequenced)

### T-0 (Phase 7 flip, repos public, crates not yet published)

- [ ] Verify all public links resolve (README, gallery, docs, `ADOPTERS.md`,
      `FUNDING.yml`).
- [ ] Confirm `SECURITY.md`, `CODE_OF_CONDUCT.md`, CLA, PR template are present
      (workstream 2.2).
- [ ] Stage the announcement copy (do not post yet — wait for crates.io).

### T+0 (Phase 8, 1.0.0 live on crates.io) — the launch moment

- [ ] **X/Twitter thread** (5 posts, from the marketing kit, updated):
      1. The idea: one Rust UI API, true native widgets per OS. No webview shell.
      2. Native targets: Win32, GTK4, Cocoa (in development), Mock for CI.
      3. What it unlocks: native menus/dialogs/controls, shared event model,
         deterministic CI tests, advanced controls roadmap.
      4. The ask: contributors for macOS parity, Canvas evidence, conformance tests;
         design partners / sponsors for the Advanced Controls roadmap.
      5. Try it: `cargo add native-gui` + a one-line example.
- [ ] **LinkedIn post** (from the marketing kit, updated): the native-desktop-UX
      positioning + the `cargo add native-gui` CTA + sponsor/contributor ask.
- [ ] **Rust community:** post to the relevant Rust forum / subreddit (follow each
      community's self-promotion rules); link the crates.io page and the public repo.
- [ ] **crates.io:** confirm the `native-gui` crate page renders (description, README, license,
      repository link, docs.rs link).
- [ ] **Hacker News / Lobsters:** if appropriate, a "Show HN: native-gui — native desktop GUIs
      for Rust" post (time for the audience; be prepared to engage).

### Week 2

- [ ] One deep-dive post: **Mock backend testing** (the strongest differentiator) or
      **Vulkan canvas integration**.
- [ ] One deep-dive post: **PropertyGrid design** and the retained Canvas architecture.
- [ ] Before/after demo GIFs from the examples (from the public gallery in `native-gui-apps`).

### Week 3

- [ ] Contributor drive focused on the macOS backend milestone.
- [ ] Sponsor outreach to teams using Rust for internal desktop tooling or needing
      advanced text editors (Scintilla) — use the sponsor outreach email from the
      marketing kit.

---

## 4. Launch blog post (fresh, public)

Write a new launch post for the **public** surface (not the private `blog/`). Structure:

1. **The problem** — Rust desktop apps either ship a webview shell or hand-roll a GPU
   renderer; both break platform conventions (accessibility, IME, native menus,
   performance).
2. **The idea** — one shared, backend-agnostic widget API that compiles to genuine
   native controls per OS, plus a headless Mock backend for deterministic testing.
3. **The surprisingly powerful part** — the Mock backend: 100% reproducible tests of
   layouts, events, dialogs, data grids, canvas, and background jobs in standard CI,
   with no display server.
4. **The screenshot tour** — link the public gallery (in `native-gui-apps`).
5. **A small API with real leverage** — the `Ui`/`Backend` seam; a short code sample.
6. **What's in 1.0.0** — the evidenced capability set (widget count reconciled per
   workstream 2.1; backends and their maturity stated honestly).
7. **What's next** — the Advanced Controls roadmap (PropertyGrid, StyledText, optional
   WebView) and the WYSIWYG builder, framed as a public, community-driven effort.
8. **How to help** — contribute (macOS parity, Canvas, conformance tests), sponsor, or
   adopt.
9. **Install** — `cargo add native-gui`.

**Tone:** confident but honest. No "production-grade" claims that the evidence ledger
does not support. Name the macOS backend's actual status (in development / parity
evidence), not "shipped."

---

## 5. Proof points (verify before quoting)

From the marketing kit's proof-points checklist — confirm each is current and evidenced
before it appears in any announcement:

- [ ] Binary size (the kit cites 0.67 MiB / 2.44 MiB; verify against the current
      [`tools/size-probe`](../../../tools/size-probe) baseline).
- [ ] Widget count (reconciled per workstream 2.1 — PRD 26 vs README 32 drift).
- [ ] Backend maturity (Win32/GTK mature; Cocoa status stated honestly).
- [ ] Mock backend test coverage (the "100% reproducible" claim — back it with the test
      matrix).
- [ ] License statement matches the maintainer's recorded choice and the published crate metadata.
- [ ] `cargo add native-gui` works from crates.io (true after Phase 8).

---

## 6. Contact & funding

- **Contact:** the press release uses `https://github.com/chrisliebert/native-gui-rs/issues`. Confirm this is the
  intended public contact (vs a project domain) before launch; counsel to confirm the
  funding/sponsorship terms (see [`legal-review-package.md`](legal-review-package.md) §4).
- **Funding button:** verify GitHub Sponsors is onboarded so the button works on day
  one (risk R-10), or remove it.
- **Sponsor ask:** the marketing kit's "Consortium Sponsors / design partners" ask is
  appropriate for the commercial offering; keep it clearly separate from the open-source
  core license so
  the open-source launch is not read as a sales pitch.

---

## 7. Do-not-say list (risk R-05)

- Do not list internal examples as external "production adopters."
- Do not claim macOS/Cocoa is "shipped" or "GA" if it is in development.
- Do not quote the 5-year plan's advanced-control dates as commitments (they are
  capacity-gated; see [`five-year-outlook.md`](five-year-outlook.md)).
- Do not reference the book, the defense archive, or the private backlog in any public
  announcement (lab-only; risk R-01/R-13).
- Do not imply the Premium/EULA offering is required to use the library (the core is
  MIT; see [`legal-review-package.md`](legal-review-package.md) §1.3).

---

## 8. Sources

- [`docs/business/press-release.md`](../../../docs/business/press-release.md) — current press release (stale install + links).
- [`docs/business/marketing-launch-kit.md`](../../../docs/business/marketing-launch-kit.md) — positioning, audience, channel plan, ready-to-post copy.
- [`docs/business/launch-blog-post.md`](../../../docs/business/launch-blog-post.md) — historical draft (pre-branding).
- [`docs/business/donations-and-sponsorship.md`](../../../docs/business/donations-and-sponsorship.md) — funding setup.
- [`blog/README.md`](../../../blog/README.md) — blog index (moves to private in Phase 1).
- [`risk-assessment.md`](risk-assessment.md) — R-05 (overstated claims), R-10 (funding 404), R-11 (announcement misfires).
