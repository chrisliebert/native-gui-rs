# Scintilla/Lexilla provider and packaging spike (ST-001)

Status: **spike closed** (B-078 close-out 2026-09-29) — integration-path comparison, per-lane
findings, recommendation, and go/no-go decision verified against codebase (empty `styled-text`
feature, no `StyledText` widget). Conditional GO for vendored Win32/Cocoa Scintilla 5.6.6 + Lexilla 5.5.3
prototype; NO-GO for all-lane bundled Scintilla (GTK4 provider split). Experiments E1–E3/E5–E6 pass
to implementation rows B-079..B-083. Nothing here stabilizes a public API, no dependency has been added,
and `styled-text` stays an empty placeholder feature.
Source of intent: `docs/roadmaps/advanced-controls-five-year-plan.md` Bet 3 and the Year 1
provider gate, the StyledText manifest S1-S18, and `docs/quality/advanced-controls-test-plan.md`
§8 (StyledText cases) and §13 (performance fixture).
Architecture contract: `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002) — the
independent `styled-text` feature, the `StyledTextBackend` extension trait, the single
defaulted `host_advanced_control` hook, `EngineInfo` version reporting, and the no-silent-no-op
capability rules.
Evidence tiers: **T1** = repository code/config read directly; **T3** = upstream published
documentation consulted 2026-09-25 (§10); **T6** = must be proven empirically on the target
platform before a packaging decision is final. Anything without a T1/T3 backing is marked
`[UNVERIFIED]`.

## 1. Decision summary

1. **The integration is not killed, but the single-provider, all-lane bundling assumed by the
   provider gate does not survive contact with the facts.** Scintilla's GTK platform layer
   supports GTK 2.24 and GTK 3.x only (T3). The library's Linux lane is GTK4 (`gtk4-rs`, T1),
   so a bundled Scintilla cannot host in the GTK lane today and no upstream GTK4 support is on
   record.
2. **Go (conditional)** — proceed to a bounded prototype of the **vendored, digest-pinned
   Scintilla 5.6.6 + Lexilla 5.5.3 provider on Win32 and Cocoa only**, behind `styled-text`,
   measured by experiments E1–E3 and the IME/accessibility smoke tests E5–E6 (§8).
3. **No-go (today)** for "bundled Scintilla is the StyledText engine on all three native
   lanes". The Linux/GTK4 provider decision is split into its own follow-up: a second
   `StyledTextBackend` implementation (leading candidate: GtkSourceView 5 via the maintained
   `sourceview5` crate, T3) or an explicitly capability-gated absence of `styled-text` on the
   GTK lane. Either way the capability record must say so — never a silent no-op.
4. **Path P1 wins the comparison**: vendor upstream release archives in-tree (a private
   `scintilla-sys`-style crate with a `build.rs`/`cc` shim and a hash-pinned manifest), rather
   than depending on the crates.io `scintilla-sys` binding set (P2) or shipping only an
   external adapter (P3). P2's bindings are raw, single-maintainer, and were 16 months behind
   upstream at consultation (5.5.7 vs 5.6.6, T3); P3 remains the required fallback if the
   experiments fail.
5. **Reproducible builds are expected to be achievable on Win32 and Cocoa** (C++17 sources
   with per-platform build definitions, static linking supported on Windows per T3), but the
   proof is E1/E2/E7: clean, offline, hash-verified builds on each lane.
6. **Event translation has a clear mapping surface** (notification set → `UiEvent`, §4.3); raw
   `SCI_*` messages, pointers, and aliases stay out of the portable tier as B-077 requires.
7. **Licensing is workable but needs deliberate SBOM handling**: Scintilla/Lexilla ship a
   permissive Historical Permission Notice and Disclaimer (HPND)-style licence (Copyright
   1998–2021 Neil Hodgson, T3). Licence-detection tooling may misidentify it; the vendored
   crate must carry explicit `license` metadata and ship the upstream notice.
8. **Upstream update process is viable but asymmetric**: Lexilla is a live GitHub project with
   multi-platform CI (T3); Scintilla publishes release archives only — the `ScintillaOrg`
   GitHub organisation lists no Scintilla repository and the long-lived community mirror
   (`mirror/scintilla`) was last pushed 2024-09-27 (T3). The vendoring script and the S18
   provider-update runbook must be built around release archives plus digests, not an assumed
   upstream Git flow.

## 2. Problem and current state

The StyledText programme (B-077; groups S1–S18) commits to an editor-class control whose
editing, lexing, folding, diagnostics, completion, and multi-selection behavior is provided by
a proven engine rather than a from-scratch implementation (plan §6, declined item 3). B-078 is
the provider gate: before any document API is written (B-079 onward) the project must know
*which* engine integration is reproducible, embeddable, licensable, and maintainable on each
native lane.

Current repository state (T1):

- `Cargo.toml` declares `styled-text` and `webview` as empty placeholder features next to the
  landed `property-grid` family; `advanced-controls` aggregates all three.
- `crates/native-gui-core/src/advanced.rs` (ADV-002b skeleton) already carries `AdvancedFamily::StyledText`,
  `EngineInfo`, `AdvancedHostCapabilities`, `OperationId`, and `DecisionToken`; the Mock/Win32
  `host_advanced_control` arms answer the family as unsupported until a provider lands.
- The existing `TextArea` maps to native multi-line editors (GTK `TextView`, Win32 EDIT,
  Cocoa `NSTextView`) and stays the right control for plain text; StyledText adds the engine
  capabilities (S6–S16) no native text box provides.

## 3. Candidate integration paths

| Path | Shape | What it gives us | Main risks |
|---|---|---|---|
| **P1 — vendored upstream sources** | Private crate (e.g. `scintilla-sys`) containing digest-pinned Scintilla + Lexilla sources; `build.rs` compiles with the `cc` crate; hand-written raw FFI + a bounded safe wrapper in `src/styled_text/` behind `styled-text` | Full control of version, patches, and build flags; one update mechanism; no third-party binding churn | We own the build glue on three platforms; C++ toolchain and CI cost; patch maintenance if upstream stalls |
| **P2 — crates.io `scintilla-sys` bindings** | Depend on `scintilla-sys` (raw bindings, `snuk182/scintilla-sys-rs`; 5.5.7, last published 2025-04-22, T3) and write the safe layer in-tree | Faster start; binding shape exists as reference | 16 months behind upstream 5.6.6 at consultation; single maintainer; no safe wrapper crate exists (crates.io search returns only the raw crate); mixing its bundled sources with our pinned versions for windows/gtk/cocoa defines is unlikely to be supported `[UNVERIFIED]` |
| **P3 — external adapter only** | A separate crate outside this repository implementing the Rust-owned document API against Scintilla; the library ships nothing | Zero dependency/supply-chain risk inside the library; the row's kill-criterion fallback | Adopters take a second dependency; no parity evidence for the portable tier; the manifest S1–S18 can never be claimed by the library alone |
| **P4 — write an engine** | Hand-written text layout/lexing/folding | Total control | Explicitly declined by the plan (§6 item 3); five years is insufficient for mature IME/accessibility |

P1 is recommended because the packaging spike's core question is exactly the thing P2 cannot
give us — a pinned, reproducible, per-lane build under our control — and because the update
process (release archives + digests, §4.6) is simpler to automate honestly than to trust a
lagging third-party bundle.

## 4. Cross-cutting evaluation

### 4.1 Reproducible pinned builds

- Scintilla 5.6.6 and Lexilla 5.5.3 are current upstream releases at consultation (T3);
  Lexilla is built as either shared or static library and Scintilla supports static linking on
  Windows with `Scintilla_RegisterClasses` (T3).
- Build requirements: C++17 compiler (MSVC 2017.5+/GCC 7.1+ documented), per-platform build
  definitions included upstream (T3). The `cc` crate can drive the compilation of the needed
  translation units; the GTK lane is out of scope (§5.2).
- Pinning plan (to be proven by E7): vendor sources under a private crate, record SHA-256
  digests in a manifest checked by CI, compile with explicit defines (`WIN32`/`SCI_LEXER` for
  Windows, Cocoa defines for macOS), and fail the build if the vendored tree hash changes
  without a manifest bump. No network access and no system Scintilla may be consulted at build
  time.
- The repository's existing standards apply: dependencies behind an independent feature
  (`styled-text`), default features free of engine weight, Mock conformance never requiring
  the engine.

### 4.2 Child-window embedding

- Win32: Scintilla *is* a Windows control — register the class (`Scintilla_RegisterClasses`),
  create a child window under the lane's host HWND, and drive it with messages or the direct
  function pointer (`SCI_GETDIRECTFUNCTION`/`SCI_GETDIRECTPOINTER`) for hot paths (T3). The
  existing Win32 lane already owns a message pump and subclasses child windows (T1, e.g. the
  DataGrid class and `WM_BRIDGED_*` bridging), so the embedding pattern matches the codebase.
- Cocoa: Scintilla builds with Cocoa/AppKit and exposes `ScintillaView` with notifications via
  `ScintillaNotificationProtocol` (T3). The Cocoa lane already hosts custom `NSView`s; the
  integration is a view placed in the layout tree.
- GTK4: **no path today.** Scintilla's GTK port documents GTK 2.24/3.x support (T3); GTK3
  widgets cannot be hosted inside a GTK4 widget tree, and running two GTK majors in one
  process is not a supportable design for a widget library. See §5.2 for options.

### 4.3 Event translation

Scintilla notifies through one channel per platform — `WM_NOTIFY` carrying `SCNotification` on
Win32, the `sci-notify` signal on GTK, `ScintillaNotificationProtocol` on Cocoa (T3) — and all
three carry the same notification vocabulary. The translation seam maps notifications (never
raw messages) onto `UiEvent`-family data for the `StyledTextBackend` facade:

| Notification (T3) | Portable meaning |
|---|---|
| `SCN_MODIFIED` (+ `SC_MOD_*` mask) | text/style/marker modification with ranges and undo direction |
| `SCN_UPDATEUI` (+ `SC_UPDATE_*` bits) | selection/caret/scroll/content invalidations (coalesced) |
| `SCN_STYLENEEDED` | style-needed request (incremental styling entry point) |
| `SCN_SAVEPOINTREACHED` / `SCN_SAVEPOINTLEFT` | diry-state transitions (clean/dirty) |
| `SCN_CHARADDED` (+ `characterSource`: direct/tentative/IME result) | typed input and IME intermediates |
| `SCN_MARGINCLICK`, `SCN_INDICATORCLICK`/`RELEASE`, `SCN_HOTSPOT*`, `SCN_CALLTIPCLICK` | pointer affordances for margins/indicators/hotspots |
| `SCN_AUTOCSELECTION` / `SCN_USERLISTSELECTION` / `SCN_AUTOCCOMPLETED` | completion and user-list selection events |
| `SCN_FOCUSIN` / `SCN_FOCUSOUT`, `SCN_ZOOM` | focus and zoom state |

Rules: dispatching happens on the lane's UI thread only; bursts are coalesced before they
reach application callbacks (the plan's batching rules); the portable layer never exposes
`wParam`/`lParam`-style raw payloads.

### 4.4 Engine and version reporting

`EngineInfo` is fed from compile-time constants of the vendored release (Scintilla's version
macros; Lexilla's release) plus runtime lexer identity through `SCI_GETLEXERLANGUAGE` and
Lexilla's `ILexer5::GetName`/`GetIdentifier` (T3). The capability record then distinguishes:
engine present + `styled-text` compiled (normal), engine absent (typed
`UnsupportedCapability` — never fatal), and portable Mock execution without any engine (the
headless tier the conformance plan depends on).

### 4.5 Licensing and SBOM

- The Scintilla/Lexilla/SciTE licence is a permissive HPND-style notice: use, copy, modify,
  and distribute for any purpose without fee, provided the copyright and permission notice
  appear; Copyright 1998–2021 Neil Hodgson (T3). It is compatible with the project's MIT
  licensing, but it is not the MIT text and common scanners may report `NOASSERTION`.
- Consequences: the vendored crate carries explicit licence metadata and a copy of the
  upstream notice; the repository SBOM/release-notice tooling lists the vendored components
  with version and digest; the S18 release checklist (B-083) gains a "provider licence
  notice" item. The project's claim-evidence ledger rule applies: no support claim for
  StyledText before this packaging evidence exists.

### 4.6 Upstream update process

- Lexilla: live GitHub project (`ScintillaOrg/lexilla`, active within a day of consultation)
  with Linux/Win32/macOS CI workflows (T3) — normal upstream tracking.
- Scintilla: release archives (zip/tgz) from scintilla.org; the `ScintillaOrg` GitHub org has
  no Scintilla repo and the community mirror was last pushed 2024-09-27 (T3). Therefore the
  update runbook re-vendors from release archives, verifies digests, and runs the conformance
  lanes; no `git submodule`/`git pull` assumptions.
- Cadence: the plan's rule stands — two missed upstream upgrade windows trigger an
  alternative-provider spike. Define "window" in the S18 runbook as a quarterly review that
  misses an upstream release containing security-relevant or behavior-affecting changes.
- Practical risk: the single upstream maintainer history (T3) — a stall is a realistic
  scenario; digests plus vendored sources mean a stall hurts freshness, not buildability.

### 4.7 IME and accessibility gates (the row's kill criteria)

- IME: Scintilla documents IME interaction modes (`SCI_SETIMEINTERACTION`, windowed/inline),
  inline IME across the documented platforms, and retrieve-surrounding/reconversion/delete-
  surrounding support with tentative-input character sources (T3). Credible, but must be
  smoke-tested per lane (E5).
- Accessibility: Scintilla states that GTK and Cocoa implement the platform accessibility
  APIs sufficiently for screen readers while **Win32 uses system-caret manipulation to help
  screen readers** (T3). That is a materially weaker Win32 story and turns the Win32
  accessibility experiment (E6, NVDA) into a gate item: if NVDA cannot read and navigate a
  document meaningfully, the Win32 bundled integration is killed or explicitly
  capability-gated, per the row's instruction to publish an external adapter instead.
- The project's own accessibility evidence conventions apply (B-333 screen-reader audit;
  CAP-001 role model): the portable StyledText role maps to `AccessibleRole::TextArea`
  today; the engine's internal a11y tree is the lane's responsibility to expose.

## 5. Per-lane findings

### 5.1 Win32

Feasible and best-trodden. Static linking, class registration, child-window hosting, direct
function calls for hot paths, `WM_NOTIFY`-based events, `WM_DPICHANGED`/`WM_SETTINGCHANGE`
forwarding requirements, and DirectWrite vs GDI technologies are all documented upstream (T3).
Open integration items for the experiments: DPI scaling forwarding, theme/font selection,
accessibility (caret-based), and clipboard (the lane already owns clipboard helpers, T1).

### 5.2 GTK4 — the blocking lane

- Scintilla's GTK layer supports GTK 2.24 and GTK 3.x (glib 2.22+), with the GTK3 build
  selected by a define (T3). The repository's GTK lane is gtk4-rs (T1).
- Options considered:
  1. **Upstream GTK4 port** — does not exist and is not announced (T3). Not a plan.
  2. **GTK3 child process / out-of-process hosting** — rejected: the portable API promises a
     widget in the application's window; cross-process composition adds a protocol, focus,
     and accessibility split that no manifest group covers.
  3. **Second provider behind the same trait** — viable: GtkSourceView 5 is the GTK4-native
     source-editing widget (GNOME), with maintained Rust bindings (`sourceview5` 0.11.x,
     updated 2026-07-23, T3) and GTK4-native input/accessibility behavior; capability
     differences (folding, multi-caret, markers) become capability-gated results, which the
     ADV-002 rules allow but the S-manifest requires honest labeling for.
  4. **Capability-gated absence** — `styled-text` reports unsupported on the GTK lane with a
     typed error and documentation; acceptable only if the product accepts a Linux gap, which
     the plan's "no advanced family GA before four-backend parity" rule makes a real cost.
- Recommendation: open a **provider-alternative spike (GTK4 half)** as its own row; do not
  block the Win32/Cocoa prototype work on it, and do not claim StyledText parity until it
  resolves.

### 5.3 Cocoa

Feasible at desk level. Scintilla builds with Cocoa; `ScintillaView` + notification protocol
are documented (T3); accessibility is stated to be screen-reader-sufficient (T3); IME support
documented (T3). Blockers to disprove in experiments: C++/ObjC++ build under the repo's
macOS toolchain, memory-management interop with the existing `objc`/`cocoa` dependency, and
retina/HiDPI handling. Mac runtime evidence stays Mac-gated (B-200-class constraint, T1).

## 6. Recommendation and go/no-go

- **Go (conditional)** for the vendored provider prototype on Win32 + Cocoa: build the
  private `scintilla-sys`-style crate and the minimal host + `SCN_UPDATEUI`/`SCN_MODIFIED`
  bridge inside a spike branch, with E1–E3 and E5–E6 as the pass/fail evidence. Keep every
  artifact behind `styled-text`; stabilize nothing.
- **No-go** for treating bundled Scintilla as the engine of record on the GTK4 lane; the
  Linux provider gets its own spike (candidates in §5.2), and until it lands the capability
  record reports `styled-text` unsupported there with `UnsupportedCapability`, never a no-op.
- **Fallback armed**: if E1–E3 fail (build reproducibility on either prototype lane, or
  child embedding, or event bridging), stop the bundled integration and publish the external
  adapter route (P3) with the same Rust-owned API on top of a community binding choice.
- Kill line carried from the row: a failed IME or accessibility path on a prototype lane kills
  bundling for that lane behind the external-adapter outcome — no silent downgrades.

## 7. Residual risks

| Risk | Why it matters | Mitigation |
|---|---|---|
| Upstream GTK4 gap persists | Linux parity impossible with Scintilla | Second-provider spike; capability honesty in the meantime |
| Win32 screen-reader support is caret-based | a11y gate failure candidate | E6 before any code stabilization; document outcome; B-333 audit |
| Single-maintainer upstream stall | Update lag on a security-relevant engine | Digest-pinned vendoring keeps builds reproducible; alternative-provider spike trigger stands |
| C++ toolchain burden on three lanes | CI complexity | Prototype builds on the two authorized lanes first; no toolchain on default features |
| Licence auto-detection noise | SBOM/legal review friction | Explicit metadata + shipped notice (§4.5) |
| Scope creep into the document API | B-079 must own the portable contract | This spike defines seams only; no public API changes |

## 8. Experiments required before the provider is integrated

Each experiment is pass/fail, runs on its own lane, and records raw output in the row that
executes it. E1–E3 gate the Win32/Cocoa prototype; E5–E6 gate the row's kill criteria; E7 is
required before the feature can be advertised; E9 may be deferred to B-083 with a note.

| # | Experiment | Lane | Pass condition |
|---|---|---|---|
| E1 | Vendored Scintilla+Lexilla build from a clean checkout (offline, hash-verified) | Win32 | Builds with no network and no system Scintilla; produced lib loads and registers the class |
| E2 | Same vendored build; `ScintillaView` embedded in a host window; set/get text | Cocoa (Mac) | Renders, accepts text, round-trips content through the wrapper |
| E3 | Event bridge: first `SCN_UPDATEUI`/`SCN_MODIFIED` reach a `UiEvent`-shaped callback; raw messages absent from app code | Win32 + Cocoa | Events arrive on the UI thread, coalesced, with no raw payload leakage |
| E4 | DPI/theme integration: `WM_DPICHANGED`/`WM_SETTINGCHANGE` forwarding, font/theme selection | Win32 | Text scales and recolors with the lane's theme without artifacts (advisory) |
| E5 | IME smoke: CJK input, tentative-input and IME-result events observed | Win32 + Cocoa | Candidate/composition works; tentative vs committed input distinguishable |
| E6 | Screen-reader smoke: NVDA (Win32, caret-based) and VoiceOver (Cocoa) read and navigate a small document | Win32 + Cocoa | Announced text/selection navigation is usable; failure kills bundling on that lane |
| E7 | Reproducible CI build: manifest hash check + build on the two prototype lanes | Win32 + Mac CI | CI fails on any vendor-tree drift; two clean runs produce equivalent binaries (flags documented) |
| E8 | GTK4 provider decision input: GtkSourceView 5 desk prototype against the S-manifest | GTK4 | A written mapping of S1–S18 to provider features with explicit gaps (feeds the split row) |
| E9 | Performance smoke on the 5 MiB/200,000-line fixture (test-plan §13 budgets) | Win32 + Cocoa | Load ≤ 2 s, edit-to-paint p95 ≤ 50 ms, style-request p95 ≤ 100 ms, RSS ≤ 10× input excluding engine binary (or defer with a note to B-083) |
| E10 | Licence/SBOM dry run for a vendored build | CI | SBOM entry + shipped notice produced by the release tooling |

## 9. Open questions

1. Does the product accept a per-lane provider split (Scintilla on Win32/Cocoa, a second
   engine on GTK4), or must StyledText wait for one engine? This is a capacity/product call
   above this spike — the split must not be invented silently by an implementation row.
2. How much of S16 (multiple carets, rectangular selection, virtual space) can a second
   provider honour? Defer those capability-gated groups per the plan's Y3 Q3 rule if needed.
3. Where does the C++ build live in CI (a dedicated job vs the backend lanes)? Owned by the
   eventual `scintilla-sys` packaging row.
4. Does vendoring Scintilla sources into the repository's release tarballs (source
   distribution weight, ~5–10 MB) conflict with any packaging goal? `[UNVERIFIED]` — check at
   the packaging row.

## 10. Sources

Repository (T1, read 2026-09-25): `Cargo.toml` (feature placeholders), `crates/native-gui-core/src/advanced.rs`
(ADV-002b substrate), `crates/native-gui-core/src/ui.rs`/`crates/native-gui-win32/src/lib.rs` (hosting and event-bridge
patterns), `crates/native-gui-gtk/src/lib.rs` (GTK4 lane), `docs/roadmaps/advanced-controls-five-year-plan.md`
(Bet 3, Y1 gates), `docs/quality/advanced-controls-test-plan.md` (§8, §13),
`docs/spikes/advanced-control-architecture-rfc.md` (ADV-002).

Upstream (T3, consulted 2026-09-25):

- Scintilla documentation — platform layers, notifications, IME, accessibility, direct
  access, static linking, GTK 2.24/3.x support, and build requirements:
  <https://www.scintilla.org/ScintillaDoc.html> (last edited 22 July 2026).
- Scintilla downloads — release 5.6.6 archive naming and source formats:
  <https://www.scintilla.org/ScintillaDownload.html>.
- Lexilla — release 5.5.3, C++17, platform/build notes, GitHub project:
  <https://www.scintilla.org/Lexilla.html>, <https://github.com/ScintillaOrg/lexilla>.
- Licence text: <https://www.scintilla.org/License.txt>.
- crates.io `scintilla-sys` 5.5.7 metadata: <https://crates.io/crates/scintilla-sys>.
- crates.io `sourceview5` 0.11.2 metadata: <https://crates.io/crates/sourceview5>.
- GitHub `ScintillaOrg` organisation listing (only `lexilla`) and `mirror/scintilla` commit
  activity: <https://github.com/ScintillaOrg>, <https://github.com/mirror/scintilla>.
