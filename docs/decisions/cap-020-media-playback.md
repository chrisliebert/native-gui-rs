# CAP-020 decision: optional media playback provider

- **Backlog row:** B-173 (CAP-020), lane L12 of the 2026-09-25 wave
- **Status:** decision recorded 2026-09-25 - **defer**: no provider is committed, no codec or
  media dependency enters any feature set, and the `mediaplayer` class stays unported. A bounded
  evaluation surface and explicit kill criteria are recorded below so a future spike starts from
  evidence, not from scratch. Implementation may only start through the revisit gate in section 7.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`mediaplayer`, `sound` rows),
  `docs/audits/gtk-sample-audit.md`, `docs/audits/qt-sample-audit.md`,
  an internal research catalog of the upstream wxWidgets samples (2026-09-12; no longer kept in the repo),
  `docs/backlog.md` (B-160, B-163, B-173), `crates/native-gui-core/src/advanced.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/events.rs`,
  `crates/native-gui-core/src/async_ui.rs`, `ADOPTERS.md`.

## 1. Problem statement

The wxWidgets `mediaplayer` sample covers opening local/remote media, backend choice,
play/pause/stop, seek, volume, playback rate, native controls, events, and video sizing through
`wxMediaCtrl`, with codec/runtime behavior differing across DirectShow/WMP, GStreamer, and
macOS backends. The audit keeps it **API first** ("Needs an optional media provider, lifecycle,
codecs/capabilities, async events, and native hosting contract") with the row condition:
*"Evaluation with kill criteria; no baseline codecs."*

This row must evaluate, **against documented demand**, a bounded media surface - load, play,
pause, seek, position, duration, errors, native hosting, and codec/capability reporting - and
state explicit kill criteria for ever entering implementation.

## 2. Demand assessment (evidence)

- **No in-repo demand.** Nothing in `src/` or `apps/native-gui-examples/examples/` plays, decodes, or references media:
  the only "media" tokens in the library are stock icon ids (`IconRole::Play` ->
  `"media-playback-start"`, `crates/native-gui-core/src/artprov.rs`). No example has a media workflow; the file
  manager's type glyphs merely *label* audio/video files.
- **No adopters at all.** `ADOPTERS.md` records "None yet" for the whole project. There is no
  named user of any backend asking for playback.
- **Three external audits all park it behind the same row.** `mediaplayer`/Video Player/Multimedia
  Player are **API first** in `docs/audits/wxwidgets-sample-audit.md`, `docs/audits/gtk-sample-audit.md`, and
  `docs/audits/qt-sample-audit.md`, each pointing at B-173 as the unblocking condition.
- **The upstream catalog research already recommends deferral.** The 2026-09-12 research note
  classifies "Native media player (`mediaplayer`, `sound`)" as *Defer*: "codec/runtime
  distribution and backend mismatch are disproportionate to the current product focus."
- **Capacity context.** The five-year plan funds PropertyGrid, StyledText, and optionally
  WebView at 14.0 engineer-years against 3.5 available; media is in no bet, no manifest, and no
  adoption lane. `sound` (B-160) is a separate, similarly unstarted capability.

**Assessment:** documented demand is **zero**. Every available signal (adopters, examples,
audits, research) points at defer, with the sample families remaining honestly unported.

## 3. The bounded surface (what a future spike would be allowed to build)

Exactly the row's terms, no more:

- **Session lifecycle:** open (local path or URI) -> loaded -> play / pause / stop; seek;
  position and duration queries; periodic position/duration notifications as events; typed
  error reporting (load failure, decode/runtime failure, unsupported operation). Volume, rate,
  and remote streaming are explicitly outside the bounded tier (rate/volume are the first
  candidates for a later extension; streaming drags in networking policy).
- **Native hosting:** video output requires a native child surface or overlay (the same class of
  problem `VulkanCanvas` solves for rendering: `WidgetKind::VulkanCanvas`,
  `VulkanCanvasHandle`, and the optional-family pattern in `crates/native-gui-core/src/advanced.rs`). Audio-only needs
  no hosting surface. A video claim without a proven child-surface path on GTK/Win32/Cocoa is
  out of bounds.
- **Codec and capability reporting:** runtime availability, provider name/version, and
  best-effort supported-container/codec reporting, with the typed
  `GuiError::UnsupportedCapability` fallback (`crates/native-gui-core/src/error.rs`) when no provider is present.
  No silent no-ops; no bundled codecs.
- **Mock playback state machine** (the row's own condition): a deterministic Mock provider
  (idle/loaded/playing/paused/ended/error; command handling; synthetic clocked position) so the
  contract, events, and error paths are testable headlessly before any native work.
- **Dependencies to integrate:** periodic position updates need either the provider's own event
  bridge or the timer/interval contract that does not exist yet (B-163, CAP-010); async
  plumbing would reuse `UiProxy` (B-149) and the `UiEvent` model.

## 4. Provider options and trade-offs (the "evaluation first" content)

| Option | Shape | Pros | Cons / costs to document |
|---|---|---|---|
| **A. Per-platform system engines** | Media Foundation (Win32), GStreamer (Linux, if present at runtime), AVFoundation (Cocoa), each behind backend capability detection. | No shipped codecs; codec/patent posture handled by the host OS; no new Cargo dependencies. | Three implementations and three threading/event models; GStreamer may be absent on Linux systems (capability errors, support matrix burden); video surface integration differs per platform; "backend choice" becomes an implicit user-facing variable. |
| **B. External cross-platform provider** | One optional dependency family (e.g. an mpv/FFmpeg/GStreamer binding) behind a feature such as `media-playback`. | One implementation; better behavioral parity; faster to prototype. | Heavy optional dependency (binary size, build time, C toolchain); **license and redistribution terms must be documented per configuration** (dynamically linked LGPL vs GPL components, patent-pool exposure for common video codecs remains a distributor concern); SBOM/security surface (demuxers are historically a vulnerability hotspot); violates the "no base-feature dependency growth" spirit if the gate slips. |
| **C. Audio-only bounded slice** | Pure audio playback on a small Rust stack (decode + output crates) as the first increment; no video hosting. | Smallest honest slice; no child-surface problem; deterministic Mock state machine maps directly; most of the bounded events (play/pause/seek/position/duration/errors) exercised. | Still a new optional dependency family; codec/patent review still required; does not satisfy "media player" expectations (no video); may not match how adopters actually want it used. |
| **D. Defer (recommended)** | No implementation; keep this evaluation, surface, and gates on record. | Honest given zero demand; protects capacity and the default-feature/SBOM story; leaves every door open. | The `mediaplayer` family stays unported and the gap must be stated in docs; adopters with a near-term need must integrate a player themselves (outside the library). |

**Costs that the evaluation must document before any acceptance** (per the row): for each
candidate provider - exact license of each distributable configuration, redistribution and
notice obligations, patent posture, platform availability/runtime detection story, packaging
and update process, binary-size/build-time impact, and the fallback behavior when the provider
is missing at runtime.

## 5. Recommendation

**Option D - defer now.** No provider is selected, no feature is created, and nothing is added
to `Cargo.toml`. The bounded surface in section 3 stands as the *maximum* scope any future
spike may propose. If the revisit gate (section 7) passes, the smallest honest sequence is:

1. **Mock playback state machine + events + Mock capability fixture** (no dependency), proving
   the contract, error paths, and testability.
2. **Audio-only slice (Option C)** behind a new optional feature, on one native backend paired
   with Mock evidence first (Mock-first parity convention), then the remaining native backends.
3. **Video hosting (Option A or B)** only after a per-platform child-surface spike proves
   embedding on all three native backends; if any platform cannot be proven, the result is
   audio-only and the video claim is dropped - never "video on two platforms and a no-op on the
   third".

## 6. Consequences

- The `mediaplayer` family (and the gtk/qt "video player" audit entries) stay **API first /
  deferred**; examples must not fake playback with timers or external shell-outs.
- No change to default features, SBOM, or build times; the Year-2 "no base-feature dependency
  growth" gate is untouched.
- The `sound` notification-audio slice remains B-160's separate scope; this decision neither
  merges nor blocks it. Boundary: B-160 is fire-and-forget notification audio; B-173 is
  controlled, seekable playback with position state.
- Adopters needing playback today integrate a player crate in application code; the library
  neither supports nor opposes that, and no library row is opened to accommodate it.

## 7. Revisit gate and kill criteria

**Revisit gate (all required before any implementation row may be filed):**

1. **Demand:** at least three written adopter use cases for playback, including at least one
   repository adopter or named production application; and at least one of them requires the
   bounded surface rather than a single "play this file" call.
2. **Provider:** at least one provider option (A/B/C) passes a documented license/redistribution
   review for GTK/Win32/Cocoa and remains an *optional* feature with no default dependencies.
3. **Capacity:** a rebaseline under the B-068 gate funds the spike without displacing the
   committed PropertyGrid/StyledText/WebView plan.
4. **Platform path:** for any video scope, a child-surface embedding path is demonstrated (or
   is demonstrably within the existing `VulkanCanvas`-class hosting pattern) on all three
   native backends.

**Kill criteria (if a spike ever starts):**

- **Kill if** the license/redistribution review cannot clear every required platform for the
  chosen provider.
- **Kill if** runtime availability cannot be honestly reported (typed `UnsupportedCapability`,
  no silent no-ops) or the provider cannot be kept out of default features.
- **Kill the video half** (keep audio-only) if any native backend fails child-surface embedding
  by the spike's midpoint; **kill the whole effort** if the Mock state machine cannot express
  the lifecycle and error contract deterministically.
- **Kill if** the spike assumes responsibility for bundled codecs, streaming/DRM, or subtitle
  ecosystems - all outside the bounded tier.
- **Pause if** position updates require the B-163 timer contract first; sequence, do not
  improvise a timer inside the media provider.

**Acceptance criteria for this record:** this document exists and is referenced from the B-173
result row; the audit rows remain accurate without edits (their entry condition - an evaluation
with kill criteria - is now satisfied by a "defer with explicit gates" answer); no dependency,
feature, or example is added by this decision.

## 8. Open questions

1. **Real adopter demand** - none exists; the next review should test whether a player is a
   "wanted demo" or an actual application requirement (the distinction matters: a demo can be
   satisfied externally; an application need must be funded).
2. **Scope of "remote"** - the wx sample opens remote media; a bounded tier that allows URIs
   pulls in networking/caching policy. Assume local-first until proven otherwise.
3. **Cocoa lane** - AVFoundation integration belongs to the unsettled Cocoa runtime state
   (MATRIX-007); no media work should precede Cocoa readiness.
4. **Interaction with B-160** - if notification sound (B-160) is ever funded, evaluate whether
   a shared audio-output foundation should exist or the two stay independent.

## 9. References

- `docs/audits/wxwidgets-sample-audit.md` - `mediaplayer` and `sound` rows; "Capabilities newly
  tracked" entry for B-173.
- Internal wxWidgets upstream samples research catalog (2026-09-12; no longer kept in the repo) -
  `mediaplayer` sample scope; Defer recommendation (line 257).
- `docs/audits/gtk-sample-audit.md`, `docs/audits/qt-sample-audit.md` - video/multimedia player entries.
- `docs/backlog.md` - B-160 (notification sound), B-163 (timers/motion), B-149 (UiProxy).
- `crates/native-gui-core/src/advanced.rs` (optional family pattern), `crates/native-gui-core/src/error.rs` (`UnsupportedCapability`),
  `crates/native-gui-core/src/async_ui.rs` (proxy), `crates/native-gui-core/src/events.rs` (`UiEvent` vocabulary).
- Precedent for hosting a native engine child surface: `WidgetKind::VulkanCanvas` +
  `VulkanCanvasHandle` (`crates/native-gui-core/src/widgets.rs`) and the `host_advanced_control` family contract.
