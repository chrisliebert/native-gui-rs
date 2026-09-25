# MOB-005 — Mobile conformance and CI substrate

| Field | Value |
|---|---|
| Item | B-106 (MOB-005) — mobile conformance and CI substrate |
| Status | **Design half complete — 2026-09-25. Implementation half NOT started** (no substrate code, no CI jobs, no checkers; the harness rows below are the implementation units). Device jobs are declared but cannot run until B-105 executes and the host rows land. |
| Lane | L5 mobile design (wave 2026-09-25) |
| Implements | `docs/platforms/mobile-platform-five-year-plan.md` section 2 (MOB-C01-C12, portability rules), section 3 Bet 4 (conformance/distribution), section 4 (continuous quality), section 8 (quarterly gates and evidence) |
| Depends on | B-103/[013](013-mobile-application-rfc.md) (boundary), B-104/[014](014-mobile-semantic-profile.md) (tier vocabulary), B-133/[002](002-lifecycle-state-machine.md) (F1–F11), B-134/[003](003-desktop-runner-split.md) (fixtures), B-135/[004](004-viewport-and-units.md) (V1–V10), B-136/[005](005-capability-contract.md) (IDs, documentation format, snapshot fixture), B-137/[006](006-resource-handles.md) (R1–R10), B-138/[007](007-ui-thread-proxy.md) (S-001–S-014), B-139/[008](008-host-bridge-abi.md) (golden vectors, A1–A12, Q6), B-140/[009](009-mock-mobile-host.md) (`MockMobileHost`), B-141/[010](010-android-host-plan.md) (device matrix D1–D7), B-142/[011](011-ios-host-plan.md) (device matrix D1–D8), B-143/[012](012-conformance-manifest.md) (the registry this substrate executes) |
| Related rows | B-105 (findings intake; execution pending), B-107–B-117 (the rows the gates unblock), B-588 (docs reorg), existing repo substrates: `docs/quality/testing-matrix.md` (planned MOBILE-001/002 cells), `docs/quality/test-plan.md` §"future mobile profile", `.github/workflows/ci.yml`, `scripts/check_*.py` conventions |

> **Status discipline.** This document designs the machinery that *earns* support
> claims; it makes none. Until the substrate runs and evidence exists, every tier
> stays `Unsupported` (005 D8) and the mobile matrix cells stay
> **Planned** (`docs/quality/testing-matrix.md` lines 64–71).

---

## 1. Scope and required outcomes

The row requires, in order: a **Mock lifecycle simulator**; **versioned
capability fixtures**; **backend contract suites**; **event-order and
late-callback tests**; **restoration and property tests**; **Android emulator
and iOS simulator jobs**; a **physical-device evidence format**; **package
smoke tests**; **accessibility checks**; **diagnostics**; a **dependency
inventory**; and a **semantic support matrix**. Its acceptance rule:
*a mobile capability counts as portable only when the same required scenario
passes on Mock, Android, and iOS; adapted behavior gets explicit assertions;
unsupported behavior returns `GuiError::UnsupportedCapability`.*

**Non-goals:** no host code (B-108…B-115), no tier movement, no claim
statements, no ADR-level API changes, no new runtime dependencies (the
substrate must run in the default-feature CI lane), no modifications to the
landed 001–014 contracts — the substrate compiles their fixtures, and gaps go
back as rows.

| Row requirement | Design section | Implementation artifact (when built) |
|---|---|---|
| Mock lifecycle simulator | §4 | `tests/mobile_conformance/` (Rust, default features) on `MockMobileHost` |
| Versioned capability fixtures | §5 | `tests/fixtures/mobile/capabilities/**` + drift check |
| Backend contract suites | §6 | three-layer suite: substrate (Rust), bridge (golden vectors), host (Kotlin/Swift) |
| Event-order and late-callback tests | §7 | per-group test modules named by scenario ID |
| Restoration and property tests | §8 | `c02_restoration.rs` + seeded property runner |
| Android emulator and iOS simulator jobs | §9 | `mobile-android`, `mobile-ios` CI jobs |
| Physical-device evidence format | §10 | `docs/quality/mobile-evidence/**` records per 012 §4 |
| Package smoke tests | §11 | `mobile-package` job + sample-app smoke scripts |
| Accessibility checks | §12 | Mock/device assertions + gated screen-reader checklist runs |
| Diagnostics | §13 | per-run diagnostics snapshots and failure reports |
| Dependency inventory | §14 | `target/mobile-deps/**` + `cargo metadata` assertions |
| Semantic support matrix | §15 | generated `docs/mobile-conformance.md` (promotion of 012 §6) |

## 2. Decisions

| # | Decision | Rationale |
|---|----------|-----------|
| D1 | **One registry, three implementations, zero paraphrases.** Every `MOB-S-Cnn-nn` from [012](012-conformance-manifest.md) is implemented once per platform: Rust `tests/mobile_conformance/cNN_group.rs`, Kotlin `ConformanceCnnTest.kt`, Swift `ConformanceCnnTests.swift`, one test function per ID named after the ID. `scripts/check_mobile_conformance.py` fails when an ID has fewer than three implementations or an implementation has no registry row. | 012 §5 froze the one-to-one mapping; machines must hold it, or the manifest drifts into prose. |
| D2 | **The Mock simulator is 009's `MockMobileHost`** — the substrate writes no second harness. Test files consume `boot/rotate/background/deliver/pump/run_script/assert_*` exactly as designed. | 009 already froze the fixture mapping, invariants I1–I6, and the script report; re-inventing it would fork the oracle. |
| D3 | **Capability fixtures are versioned JSON snapshots** produced by `PlatformCapabilities` serialization (005 D9): one file per profile revision, checked in, diffable, and regenerated only by the tier-movement change that needs it. | Snapshots make tier drift and ID edits fail loudly; JSON is already a dependency (`serde_json`). |
| D4 | **Evidence is one JSON record per scenario × platform × run** (012 §4 schema), written by CI and by device runs, aggregated into gate reports; the semantic support matrix is *generated from evidence*. | The plan's "claim only with scenario + evidence" rule needs a machine-checkable link from tier to record. |
| D5 | **Tier movement is atomic with its evidence** (005 D8/D9): the same change moves the tier in `docs/mobile-conformance.md`, attaches the record, and updates the snapshot fixture. | Prevents "claim now, test later" — the exact over-claim the plan's Recommendation 3 forbids. |
| D6 | **Portability is a three-platform conjunction:** a row asserts `Portable` only when the required scenario passed on Mock **and** Android **and** iOS; `Adapted` adds an explicit assertion of the adaptation summary; `Unsupported` asserts the exact `GuiError::UnsupportedCapability(<id>)` refusal. | Row acceptance text; 012 §3. |
| D7 | **CI topology: four new jobs.** `mobile-mock` (default features, no SDKs — required as soon as the substrate lands); `mobile-android` and `mobile-ios` (declared now, advisory until host rows land, then required for every row that claims a tier); `mobile-package` (artifact assembly + smoke; required at beta/GA gates). Existing jobs (`test`, `hygiene`) keep ownership of their lanes. | Reuses the repo's CI patterns (`docs/quality/testing-matrix.md`, `.github/workflows/ci.yml`) without rewriting them. |
| D8 | **Restoration determinism is asserted structurally**, via the rebuild-trace diff protocol of `mob-004` §7 plus 009 invariants, never by screenshots. | "Cannot restore deterministically" is the B-105 kill criterion; the test must be able to fail on a trace diff. |
| D9 | **Property tests are dependency-free seeded generators** (LCG + prefix-truncation shrinking). No `proptest`/`quickcheck` addition without a reviewed need. | The repo keeps dev-dependencies lean (AGENTS.md) and the state space (widget ops × lifecycle ops) is small enough for a 64-bit seed. |
| D10 | **Device matrices are consumed verbatim** from 010 §11 (D1–D7) and 011 §11 (D1–D8); device evidence records commit under `docs/quality/mobile-evidence/` with toolchain/device/date/hash fields; a screenshot or video accompanies a device scenario but is never the pass signal (012 §4.1). | Keeps one device vocabulary, avoids parallel matrices. |
| D11 | **Dependency inventory is generated per artifact** (`cargo metadata` for the two target graphs, Gradle `dependencies` for the AAR, `Package.resolved` for the Apple package) and checked for completeness; MOB-C12's "dependency inventory" gate reads these files. | 012 C12 scenarios and B-111/B-116 release docs both need the same inventory. |
| D12 | **Accessibility is split into automatable and gated halves.** Automatable: accessible name/role presence in outbound records and platform accessibility-tree queries; gated: TalkBack/VoiceOver judgement runs recorded as checklist + video evidence. CI never marks a screen-reader scenario `pass` by itself. | Honest automation boundary; avoids claiming a screen reader was exercised when it was not. |
| D13 | **The support matrix is generated** by `scripts/update_mobile_conformance.py` from registry + fixtures + evidence (`--verify` fails on drift); hand-editing the generated table is forbidden outside generation. | Mirrors the proven gallery/visual-regression pattern (`scripts/update_screenshot_gallery.py --verify`). |
| D14 | **B-105 findings are an input, not a prerequisite for this design.** The intake contract is `mob-004` §13; device jobs stay advisory until the spike executes; nothing in the substrate hard-codes spike results. | The row states "consumes findings from B-105"; the design defines the intake fields so findings land in known places. |

## 3. Substrate architecture

```mermaid
flowchart TB
    subgraph CI_default [default-feature CI - no SDKs]
        MM[mobile-mock job] --> RC[Rust conformance modules]
        RC --> MH[MockMobileHost - 009]
        RC --> FX[capability + golden-vector fixtures]
        CHK[checkers: boundaries, conformance, mojibake] --> MM
    end
    subgraph CI_android [mobile-android job - ubuntu + NDK + emulator]
        AAR[AAR build via cargo ndk + Gradle] --> KT[Kotlin unit tests - decoder golden vectors]
        AAR --> AT[connectedAndroidTest - ConformanceCnnTest.kt]
        NM[nm allowlist + 16 KB page check]
    end
    subgraph CI_ios [mobile-ios job - macOS + Xcode simulator]
        XCF[XCFramework build] --> SW[Swift tests - ConformanceCnnTests.swift]
        NM2[nm -gU allowlist]
    end
    subgraph Device [device evidence lane - manual, gated]
        DEV[physical devices D1-D8 per 010/011] --> REC[JSON records + logs + video]
    end
    REC --> AGG[aggregate: gate report + generated docs/mobile-conformance.md]
    AT --> AGG
    SW --> AGG
    RC --> AGG
```

Three truths this architecture encodes:

1. **Most of the contract is testable without any mobile SDK.** Lifecycle,
   restoration, viewport, capability, resource, and proxy scenarios run in
   default-feature CI against `MockMobileHost`. That is the row's "Mock
   lifecycle simulator" and the first gate tranche — it must be cheap and
   required.
2. **Host suites assert the same observables through the same bridge.** Android
   and iOS tests drive `NgrsRuntime` only; they assert on outbound batch
   content (decoded with the shared golden-vector rules), on the rebuild trace,
   and on diagnostics — never on "it looks right".
3. **Device evidence is data, not prose.** Records feed the aggregation step
   that renders the support matrix, so a claim and its evidence cannot drift
   apart.

## 4. Mock lifecycle simulator adoption (S1)

- **Files:** `tests/mobile_conformance/` with one module per group — the exact
  naming from 012 §5: `c01_lifecycle.rs`, `c02_restoration.rs`,
  `c03_viewport.rs`, `c04_controls.rs`, `c05_text_ime.rs`,
  `c06_collections.rs`, `c07_resources.rs`, `c08_commands.rs`,
  `c09_threading.rs`, `c10_accessibility.rs`, `c11_input_graphics.rs`,
  `c12_distribution.rs`. A `mod.rs` holds shared helpers (profile builders,
  evidence writers, assertion fns).
- **Driver:** `MockMobileHost` (009) with both profiles (`MockPlatform::Android`,
  `MockPlatform::Ios`); scenarios whose registry row names both profiles run
  twice in the same test, so "Mock parity with each host's future behavior" is
  encoded in the oracle, not left to the device run.
- **Execution model:** default features; the `mobile-mock` job runs the
  `mobile_conformance` test binaries (nextest, `ci` profile) so no platform
  SDK is needed; each test writes its 012 §4
  evidence record to `target/conformance/mock/<scenario>.json` (and the
  diagnostics snapshot from `ScriptReport`, §13).
- **Adoption rule:** a scenario is added to `mobile-mock` by implementing its
  registry row — never by writing an ad-hoc test and backfilling the manifest
  (D1 checker).

## 5. Versioned capability fixtures (S2)

Paths (new, owned by the implementation row):

| Path | Content |
|---|---|
| `tests/fixtures/mobile/capabilities/mock-phone-v1.json` | Full `PlatformCapabilities` snapshot for the Mock phone profile: `schema_version`, every `CapabilityId`, tier + reason, adapted summaries, device profile |
| `tests/fixtures/mobile/capabilities/mock-tablet-v1.json` | Tablet profile (size classes differ; same ID set) |
| `tests/fixtures/mobile/capabilities/README.md` | Regeneration command + the tier-movement rule (one short file, not a second spec) |

Rules:

1. Snapshot text is generated (`PlatformCapabilities` serde output), never
   hand-typed; the test asserts `fixture == serialize(current)` and fails with a
   diff on drift.
2. A new `CapabilityId` requires: the constant (005 §3), a registry row in the
   manifest (012 §9.3), at least one scenario, and a fixture regen — all in one
   change.
3. Fixture files are versioned by content (`-v1`), not by date; a schema change
   bumps `CAPABILITY_SCHEMA_VERSION` (005 D1) and adds a new file rather than
   editing the old one.
4. Refusal payloads are pinned too: the fixture test asserts
   `GuiError::UnsupportedCapability(id)` for every `Unsupported` id through
   `assert_unsupported_capability` (009 §8.4), which also proves no portable
   state changed.

## 6. Backend contract suites (S3)

Three layers, one contract:

| Layer | Where | What it pins | Runs |
|---|---|---|---|
| Substrate suite | `tests/mobile_conformance/**` (Rust) | Lifecycle tables, restoration, viewport math, capability refusals, proxy semantics — against the 009 simulator, on both profiles | `mobile-mock` (required) |
| Bridge suite | `tests/data/mobile_abi/v1/*.bin` golden vectors + Rust decode tests + Kotlin/Swift decoder unit tests | The 008 wire format: header, framing, every spike-subset opcode, malformed/limit/fail-closed cases, ABI version handshake | `mobile-mock` (Rust half) + `mobile-android`/`mobile-ios` (host halves) |
| Host suite | `ConformanceCnnTest.kt` / `ConformanceCnnTests.swift` | The device-observable half per 012 rows: attach/rebuild traces, click → text update, insets, IME, documents, accessibility names | `mobile-android` / `mobile-ios` |

Contract-suite mechanics:

1. **Same action vocabulary.** Host tests perform steps by calling the frozen
   runtime API (`attach/resume/suspend/detach/terminate/deliver/pump/
   setViewport`) and by synthesizing native interaction (press the button,
   type text); they do not reach into library internals. Mock tests perform the
   same steps through `MockMobileHost` (009 §8.2-§8.5).
2. **Same observable vocabulary.** Every assertion is one of: an event vector
   (exact order), a diagnostics counter, a rebuild-trace equality, an outbound
   batch record (decoded), or a typed error. No "does not crash" tests.
3. **Golden vectors are generated once and consumed three times** (Rust
   encode/decode, Kotlin decode, Swift decode); regeneration is a scripted,
   reviewed act (008 §10.2), and a divergence fails the host job with the
   offending vector printed.
4. **Negative space is part of the suite:** stale tokens, off-main-thread calls,
   unknown opcodes, malformed UTF-8, oversized batches, and every
   `Unsupported` capability — each must produce its typed refusal.

## 7. Event-order and late-callback tests (S4)

Anchors: 002 §5 (26-row transition table) + F1–F11; 007 §6-§9 + S-001–S-014;
009 M-01–M-12; 012 rows C01/C02/C09.

| Test family | Construction | Observable (all platforms) |
|---|---|---|
| Transition table sweep | Drive every 002 §5 row family: legal (OK), duplicate (absorbed), illegal (rejected), stale-token (always `StaleAttachToken` first) | Final `HostState`, callback log, `rejected_calls` / `absorbed_duplicates` counters, zero state mutation on refusals |
| Event-order vectors | Scripted sequences (tap/type/resume/suspend interleavings) run from the same `Step` list on Mock, replayed as literal sequences in host tests | Exact event vector equality (FIFO; handler-produced events drained in the same call) |
| Late callbacks | Deliver with generation N token after reattach; deliver during/after `Terminating`; post completion after channel close | Typed refusal, `late_callbacks` counter, **zero** app callbacks after teardown, no native call attempted while detached |
| Reentrancy | Handler triggers another mutation; `dispatch` attempted from inside `applyBatch` (bridge) | Documented queue/drain behavior; `debug_assert` fires; no deadlock |
| Determinism binding | Every family runs twice per profile with identical scripts | Byte-identical event vectors and diagnostics |

The "no callbacks after teardown" assertion is uniform across platforms: the
host runtime exposes a post-shutdown probe (007 R6.3's `Closed` behavior), and
the test asserts the probe fails closed while the app callback log stays at its
final length.

## 8. Restoration and property tests (S5)

**Restoration (deterministic):**

1. Port of the `mob-004` §7 protocol into CI: `snapshot_native` → `rotate` →
   `assert_restored_from` (009 §6) for Mock; trace-diff (gen N vs N+1) plus
   `build_count == 1` and post-reattach click for devices.
2. Case matrix: rotate with no mutation; rotate with detach-window mutations
   (002 F9); repeated rotates (5×); rotate while Suspended; scene reconnect
   (iOS); Activity recreate (Android); process death + relaunch (F4).
3. Failure artifacts: the two traces, the diff, and the diagnostics snapshot —
   attached to the evidence record, not reconstructed later.

**Property tests (seeded, deterministic):**

```rust
// tests/mobile_conformance/property_restore.rs (design sketch)
struct OpGen(u64);                       // splitmix-style LCG; no dependency
enum Op { Create, SetText, Remove, Attach, Detach, Resume, Suspend, Terminate, Rotate }
fn run_seed(seed: u64, steps: usize) -> ScriptReport { /* drives MockMobileHost */ }
```

- Each seed produces an admissible op sequence (lifecycle ops filtered against
  the current state so the sequence exercises both legal and rejected paths);
  after every step the runner checks invariants I1–I6 (009 §5.3).
- Budget: 1,000 seeds × 100 steps per profile per CI run (wall-clock bounded);
  a violation replays its seed, then shrinks by prefix truncation and writes
  `target/conformance/property/<seed>.json` with the minimized script.
- Property classes: restoration equivalence (post-rotate trace equality given
  no mutation), id stability (never renumbered/reused), refusal
  transactionality (rejected call leaves graph + counters except the rejection
  counter), and detach-window safety (zero native calls while detached).
- Determinism: the same seed must produce the same report on every platform
  image; the seed file is part of the evidence record, so a replay is always
  possible.

## 9. Android emulator and iOS simulator jobs (S6)

**`mobile-android`** (new job in `.github/workflows/ci.yml`, ubuntu runner):

| Step | Command (per 010 §7.2) | Artifact |
|---|---|---|
| Toolchain | pinned NDK + `cargo-ndk` (010 Q5 answer) | toolchain log |
| Type-check + clippy | `cargo check/clippy --target aarch64-linux-android --features android-backend --all-targets -- -D warnings` | log |
| Native libs | `cargo ndk -t arm64-v8a -t x86_64 -o mobile/android/nativegui/src/main/jniLibs build --features android-backend` | build log |
| Unit tests | `./gradlew :nativegui:testDebugUnitTest` (decoder golden vectors) | junit |
| Emulator suite | `./gradlew :nativegui:connectedAndroidTest` on API 26 (D3) and current (D4), IME-enabled AVD (D5) | junit + evidence JSON + logcat |
| Static checks | `nm -D --defined-only` symbol allowlist (008 §8); 16 KB page-size verification (010 Q7); `check_mobile_boundaries.py` | logs |

**`mobile-ios`** (macOS runner):

| Step | Command (per 001 §7, 011 §11) | Artifact |
|---|---|---|
| Toolchain | pinned Xcode + simulator runtime (011 Q5 answer) | toolchain log |
| Package | `scripts/build_mobile_apple.sh` (M7) | XCFramework + hash |
| Type-check | `cargo check --target aarch64-apple-ios --features ios-backend` (M6) | log |
| Simulator suite | `xcodebuild test -destination 'platform=iOS Simulator,name=iPhone 16'` on current (D3) and floor (D4) runtimes | junit + evidence JSON + os_log |
| Static checks | `nm -gU` symbol allowlist; boundary check | logs |

Policy: both jobs are **advisory** while their host rows are open (they may fail
without blocking merges), become **required** for any row that moves a tier, and
carry physical-device expectations only at beta/GA gates (010 §11 D1/D2, 011 §11
D1/D2). A green emulator/simulator run never substitutes for device evidence
where the matrix demands it, and neither substitutes for the Mock tranche.

## 10. Physical-device evidence format (S7)

1. **Record:** exactly 012 §4's JSON, one file per scenario × device run, stored
   at `docs/quality/mobile-evidence/<platform>/<scenario>/<utc-date>-<device>.json`
   with its artifacts (logs, screenshots, video) beside it. Fields already
   frozen there (`manifest_version`, `scenario`, `platform`, `device`,
   `os_version`, `backend_version`, `result`, `artifacts`, `run_at`, `notes`)
   are used verbatim; the substrate adds `evidence_sha256` for each artifact
   file and `matrix_id` (D1–D8 of 010/011) so a record names its device-slot.
2. **Matrix coverage:** the aggregation step checks that every device-only
   scenario has records for its required matrix IDs before a gate can pass
   (012 §8 gate sets).
3. **Sign-off:** device runs are performed by a named operator (the plan's
   ownership model) and the record's `notes` names them; CI cannot fabricate
   this lane.
4. **Retention:** records and artifacts are committed (small JSON + selected
   media); large video is linked from the record when it cannot be committed.
5. **Staleness:** a device record older than the gate's platform-toolchain
   window (proposal: 90 days, refined at the first gate review) is reported as
   stale rather than passing silently.

## 11. Package smoke tests (S8)

`mobile-package` job (runs on demand and at gate reviews):

1. **Artifact assembly:** AAR (`:nativegui:assembleDebug`, M8) and XCFramework
   (M7) build reproducibly; hashes recorded; `docs`/inventory updated (012
   C12-01's hash artifact).
2. **ABI handshake:** sample app asserts
   `ngrs_mobile_abi_version() == NGRS_ABI_VERSION` at startup (008 §9; 012
   C12-01) and the smoke fails on mismatch.
3. **Launch smoke:** install + launch on emulator/simulator; assert a log-borne
   sequence — version handshake, `build` once, `HostAttached` — via logcat /
   `simctl` log capture. No pixel comparison (visual capture is a separate,
   gated lane; only L6-equivalent capture owners run screenshot tooling).
4. **No-config smoke:** the sample app builds with default features and its
   shared core compiles with `cargo check -p ngrs-mobile-reference` (M3) — the
   "desktop graph unchanged" guard (M9) stays in the default lane.
5. **Smoke is a gate, not a claim:** passing the smoke never moves a tier; it
   proves packaging and the ABI handshake only.

## 12. Accessibility checks (S9)

| Level | Check | Where | Pass signal |
|---|---|---|---|
| Portable fields | Every interactive control's accessible name is present in the outbound record set (and non-empty) | Mock + host suites | assertions (automatable) |
| Platform tree | Query the platform accessibility tree in the UI test (`UiAutomator` by text/contentDescription; XCUITest `accessibilityLabel` queries) | host suites | assertions (automatable) |
| Screen-reader judgement | TalkBack (Android D8-equivalent run) and VoiceOver (011 D8) over the slice: navigation order, announcements, focus trapping | device lane | checklist + video evidence (gated; never a CI-only pass) |
| Adaptation | Dynamic Type / font scale and locale runs per 012 C10-03 | device lane | assertions where possible, screenshots as accompaniment |

The policy is explicit: CI proves *names exist and are reachable*; the
screen-reader runs prove *the experience works*, and they are recorded as
operator evidence (D12). Unsupported accessibility capabilities refuse with
their 005 ids like everything else.

## 13. Diagnostics (S10)

1. **Per-run snapshot:** `HostDiagnostics` counters (002/009:
   `build_count`, `rejected_calls`, `absorbed_duplicates`, `dropped_events`,
   `shutdown_without_terminate`, `late_callbacks`, native call counts) plus the
   rebuild trace (B-105 §7 format) are attached to every evidence record.
2. **Bridge diagnostics:** `HostError` / `DiagnosticError` records (008 §3.4)
   and the status codes of failed batches are captured in the host logs drawn
   into the record's artifacts.
3. **Failure reports:** a failed scenario writes
   `target/conformance/failures/<scenario>-<platform>.json` containing the
   diagnostics snapshot, the minimised step list (property tests) or the last
   step (scripted tests), the event vector, and the trace diff when restoration
   is involved — following the visual-regression failure-report precedent.
4. **Crash symbols:** device beta/GA runs capture symbol files per platform
   (plan MOB-C12); the substrate merely names the artifact kind, the packaging
   rows produce them.
5. **Correlation:** every diagnostics blob carries the scenario ID and
   `manifest_version`, so a bug report and a gate report reference the same
   vocabulary.

## 14. Dependency inventory (S11)

| Artifact | Source command | Contents |
|---|---|---|
| `target/mobile-deps/rust-android.json` | `cargo metadata --filter-platform aarch64-linux-android --features android-backend` (jq-free Python parse) | crate list + versions + licenses for the Android graph |
| `target/mobile-deps/rust-ios.json` | same for `aarch64-apple-ios --features ios-backend` | iOS graph |
| `target/mobile-deps/gradle.json` | `./gradlew :nativegui:dependencies --configuration releaseRuntimeClasspath` parsed to JSON | Kotlin/Android dependency list |
| `target/mobile-deps/apple.json` | `Package.resolved` + Xcode project pins | SwiftPM/Xcode dependency list |
| `target/mobile-deps/summary.md` | aggregator | one table per artifact with counts + diff vs the previous gate |

Rules: the inventory job runs in `mobile-android` / `mobile-ios` (advisory
first, required once hosts exist); a new platform crate or Gradle dependency
must appear in the inventory in the same change that adds it; the gate reports
copy the summary so release docs (B-111/B-116) cite a generated list rather
than a hand-typed one (MOB-C12).

## 15. Semantic support matrix (S12)

1. **Source of truth:** `docs/mobile-conformance.md` — the promotion of 012 §6
   (registry) plus a generated support table. Promotion is mechanical and
   preserves scenario IDs verbatim (012's stated promotion step); this design
   adds only the table-generation mechanics.
2. **Generation:** `scripts/update_mobile_conformance.py` reads the registry,
   fixtures, and aggregated evidence, then renders/verifies:
   - one row per capability ID: group/MOB-C, tier per backend (Mock/Android/iOS)
     in `SupportTier` terms, adapted summary when applicable, refusal payload +
     reason when unsupported, scenario IDs, evidence links (005 §7's format);
   - a "blocked" section listing rows whose scenarios are blocked, with the
     blocking row id (012 §4.2);
   - `--verify` mode for CI, failing on drift between docs, fixtures, and
     evidence.
3. **Claim rules (normative):**
   - `Unsupported` is the default; a tier above it exists only with passing
     evidence for **every platform the row covers** (D6).
   - Adapted rows must assert the adaptation summary in their scenarios; the
     matrix prints the same summary string the assertion checks.
   - A row with no scenario, no tier, or missing evidence blocks release
     (005 §7), and the aggregator refuses to render it as supported.
   - Tier movement, fixture regen, evidence attachment, and the registry status
     update land in one change (D5).
4. **Audience:** the matrix is the only mobile support-claim surface;
   `README.md`, the book, and release docs quote it rather than paraphrase it
   (mirrors `docs/quality/testing-matrix.md`'s role for desktop).

## 16. Gate wiring

| 012 gate | Scenarios | CI stages | Evidence required |
|---|---|---|---|
| Mobile substrate (Y1) | C01-01…08, C02-04, C03-01/02, C09-01…09 | `mobile-mock` (required) | all `pass` on Mock |
| Android first slice (Y2 Q1) | C01-01, C02-01/02, C03-01/02/04, C04-01/02/03, C07-06, C09-01/02/10, C12-01 | `mobile-mock` + `mobile-android` (advisory → required) | Mock + emulator records |
| Android core (Y2 Q4) | + C03-03, C04-04…07, C05-01…04, C07-01…05, C08-01/02, C10-01 | + device lane | Mock + Android (emulator + D1/D2 records) |
| iOS first slice (Y3 Q4) | same set as Android first slice | + `mobile-ios` | + iOS simulator + D1 record |
| iOS core (Y4 Q4) | Android core set | all jobs | every portable row `pass` on all three platforms |
| Cross-mobile GA (Y5) | all non-unsupported scenarios | all jobs + `mobile-package` | pilot evidence (B-117) |

Transition policy: a job moves advisory → required when its host row's first
slice lands; until then its failures are recorded as cross-lane noise, not
blockers. When the promoted `docs/mobile-conformance.md` exists, adding
`mobile-mock` to branch protection is part of the promotion change.

## 17. Open questions and cross-dependencies

| # | Question | Owner | Trigger |
|---|---|---|---|
| Q1 | Where the aggregated reports live (`target/conformance/**` vs committed summaries): proposal is target-only, with gate summaries copied into the device-evidence folder at gate reviews. | B-106 implementation | First gate review |
| Q2 | Device-evidence staleness window (proposed 90 days) | B-106/B-117 | First gate review |
| Q3 | Whether host CI jobs run on every PR or on a label/dispatch schedule while advisory (host builds are heavy) | B-106 implementation | Job landing |
| Q4 | Evidence for adapted rows whose "pass" is a native-convention judgement (picker flow): which platform assertions are automatable vs video-only | B-109/B-114 | Host slice |
| Q5 | Whether `docs/quality/testing-matrix.md` MOBILE-001/002 cells become rows in this substrate's report or stay hand-maintained pointers | B-106/B-588 | Matrix edit |
| Q6 | Golden-vector regeneration review (who signs the diff) | B-139 owner row | First vector change |
| Q7 | B-105 findings intake mechanics (fields frozen in `mob-004` §13; where the findings file lands) | B-105 execution | Spike exit |

Cross-dependencies: B-105 supplies spike findings (advisory jobs stay dark until
then); B-108…B-115 supply the host implementations the device suites exercise;
B-111/B-116 consume the inventory, smoke, and gate reports; B-117 consumes the
whole matrix; B-588's relocation of root docs does not touch this file.
Existing repo behavior stays authoritative where cited (`docs/quality/
testing-matrix.md`, `docs/quality/test-plan.md`, `.github/workflows/ci.yml`,
`scripts/check_*.py` conventions).

## 18. Verification (design half)

- File: `docs/mobile-design/mob-005-mobile-conformance-ci-substrate.md` (new,
  one file — the lane's only addition for this item).
- Cross-references: 001–014 sibling links and the cited rows/tests resolve in
  this tree; plan sections 2/3/4/8 exist; 012's registry, gate sets, and
  evidence schema are consumed, not redefined.
- Hygiene: `python scripts/check_mojibake.py` clean; `git diff --check` clean;
  `python scripts/check_backlog.py` 0 issues after the row release.
- **Implementation half remains open on B-106**: checkers, fixtures, test
  modules, CI jobs, the evidence folder, and the `docs/mobile-conformance.md`
  promotion all land under follow-up work once the substrate rows (B-133…B-143)
  and B-105 findings exist.
