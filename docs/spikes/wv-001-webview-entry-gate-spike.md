# WebView entry gate and provider spike (WV-001)

Status: **spike closed** (B-085 close-out 2026-09-29) — **gate decision confirmed: DEFER; B-086
through B-090 stay deferred.** Verified against repository state: 0 of 3 adopter use cases collected,
no platform owner path, `webview` remains an empty placeholder feature in `Cargo.toml`, and no
`WidgetKind::WebView` exists. "No webview shell" positioning approved conditional. Findings published
under the reduced plan's rule; no support promise made.
Source of intent: `docs/roadmaps/advanced-controls-five-year-plan.md` Bet 4, the Year 4 Q1
entry gate, and the WebView manifest W1-W12; `docs/quality/advanced-controls-test-plan.md` §9
(WebView cases, local-fixture rules); `docs/prds/prd-core.md` positioning.
Architecture contract: `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002) — the
independent `webview` feature, `WebViewBackend`, `OperationId` correlation, default-deny
`DecisionToken` policy semantics, and the native-extension-tier boundary.
Evidence tiers: **T1** = repository evidence; **T3** = provider/platform documentation
consulted 2026-09-25 (§9); **T6** = empirically unproven, must be tested before any
implementation commitment. `[UNVERIFIED]` marks estimates without a source.

## 1. Decision summary

1. **Gate result: DEFER.** On the row's own terms, the deferral triggers fire: fewer than
   three credible adopters supply written use cases (currently **zero**, §2) and no platform
   owner/provider maintainer path is named for any of the three engines (§6). The plan's
   Year 4 Q1 rule — "fewer than three WebView adopters or no platform owner: defer WebView" —
   is therefore the recorded outcome, consistent with the reduced plan that already gives
   WebView no committed implementation date.
2. **Positioning: APPROVED (conditional).** The public shorthand may change to "no webview
   shell" **only when a control actually ships**; until then the approved stance is the
   existing "native UI, no webview shell; optional embedded web content as a future,
   opt-in family" with the wording rules in §3. This doc records the approval; it does not
   authorize marketing the family.
3. **Threat model: DRAFTED here, not yet reviewed.** The full draft (§4) covers remote and
   local content, scripts, profiles, permissions, downloads, and new windows, each with a
   default-deny policy and an enforcement point in the ADV-002 vocabulary. A security review
   is an entry prerequisite the plan funds separately (0.4 FTE at security gates); it has
   not happened and cannot be claimed.
4. **Provider analysis: technically plausible, empirically unproven.** Desk analysis (§5)
   shows a credible child-embedding and event-loop story for all three engines — WebView2
   (system runtime + app-shipped loader), WebKitGTK 6 (system library + maintained `webkit6`
   bindings for GTK4), and WKWebView (system framework). Runtime detection is a solved
   pattern on each (registry/version API, library version, OS version). The unproven parts
   are exactly the ones the row demands proof of: real child embedding, distribution
   behaviour on locked-down systems, and enforceable default-deny navigation/new-window
   policy under real provider constraints.
5. **No support claims, no code.** `Cargo.toml` keeps `webview` as an empty feature; no
   `WidgetKind::WebView`; no example; no docs table entry beyond pointing here. The five-year
   plan's Y4 Q2-Q4 gates remain the earliest possible implementation window.
6. **Reopening is evidence-gated, not date-gated** (§6.3): three written adopter use cases in
   the template of §2.3, one named owner path per provider lane, security-review capacity, an
   accepted default-deny enforcement design, and only then the per-provider prototype
   experiments.

## 2. Adopter use cases — collection record

### 2.1 What has been collected: nothing

| Evidence source | Result (read 2026-09-25) |
|---|---|
| `ADOPTERS.md` | "None yet" — no production applications recorded (T1) |
| Five-year plan context gate | "Market/customer evidence: Partial — there is no adoption or willingness-to-fund evidence for these three controls" (T1) |
| Five-year plan assumption registry #5 | "At least three credible adopters need embedded web content — Confidence L — no direct repository/customer evidence (T6)" (T1) |
| B-198 (human interviews) | Still open; interviews before Year 4 determine whether WebView proceeds (T1) |
| This session | No interviews were conducted; no adopter wrote a use case (T6 — the lane cannot manufacture demand) |

**Count: 0 of 3.** Per the row, this alone defers B-086 through B-090.

### 2.2 Candidate use-case patterns (to be answered by real adopters, not asserted)

The plan's intended scenarios are embedded documentation, authentication redirects, and rich
local content. They are recorded here as **question patterns**, not as evidence:

1. **In-app documentation browser** — shipped HTML help or an offline docs bundle rendered
   without leaving the native shell.
2. **OAuth/SSO redirect surface** — a hosted sign-in page whose redirect target the host
   application intercepts, with strict origin scoping and an ephemeral profile.
3. **Third-party rich content pane** — embedded dashboards/report viewers whose rendering
   belongs to the web platform, isolated from the application's native UI.

### 2.3 Acceptance bar for a "written adopter use case"

A use case counts only when it is written down and answers, at minimum:

- named project and owner (a person accountable for the adoption);
- target backends and OS floor;
- content origin (remote, bundled-local, or both) and trust level;
- data flows in and out (what the page may read/write; which host messages exist);
- offline/network requirements and failure expectations;
- profile/storage expectations (ephemeral vs persistent);
- why a native control or the system browser cannot satisfy the need;
- what happens if the family never ships.

Three such documents clear threshold one. Marketing interest, roadmap guesses, or this
document's patterns do not.

## 3. Positioning decision ("no webview shell")

The plan's tension resolution is approved as written (T1, plan section 5): "Keep application
UI native by default; make WebView opt-in and change public shorthand to 'no webview shell'
only when the control ships."

Rules carried forward for any future public wording:

1. Never describe the family as an application rendering shell; the phrase "webview shell"
   stays a negative in all copy.
2. The approved positive framing is "optional embedded web content for scenarios a native
   control cannot serve", always with the opt-in feature and runtime-requirement caveats.
3. No dates, no support matrices, and no screenshots before the Y4 gate chain passes; the
   manifest's first two groups (W1-W2) must pass on Win32, GTK, and Cocoa before W3-W5 are
   even scoped publicly.
4. The brand and README language change is a *product* action owned by the maintainer, not a
   side effect of this spike; nothing in this document licenses it ahead of the gate.

## 4. Threat model (draft — review required)

Assets: the user's data on disk, cookies/session state, the host application's process
memory, the native UI's trust signals, and the release pipeline. Entry points: navigation
requests, new-window requests, permission prompts, downloads, script execution, host
messaging, profile storage, and provider updates.

| # | Threat surface | Exposure | Default policy (ADV-002 enforcement) | Residual risk |
|---|---|---|---|---|
| T1 | Remote content is untrusted by definition | Scripting, exfiltration via fetch, UI redressing | Navigation default-deny through `DecisionToken`; origin allowlists required before any messaging or script injection; no credential autofill | Engine zero-days: mitigated only by provider updates and process isolation; the app must survive engine compromise as far as the provider allows |
| T2 | Local/bundled content | Local file reads via traversal, spoofed origins | Virtual host/custom-scheme mapping with traversal-safe routing and MIME metadata; local pages treated as untrusted for messaging purposes | Implementation mistakes in routing; fuzz/abuse tests are a W8 requirement |
| T3 | Script execution | Reentrancy during navigation/teardown, unbounded payloads, synchronous deadlocks | No synchronous script API; request IDs; structured JSON results; time/size limits; cancellation; payload caps on host messages | Reentrancy bugs in completion handlers; W6 mandates abuse tests |
| T4 | Host messaging | Origin spoofing, handler lifetime across navigations | Named handlers bound to an origin allowlist; handlers removed on navigation/teardown; bounded payloads; audit events | Message storms/backpressure; bounded-queue rules needed |
| T5 | Profiles and storage | State leaking between contexts; implicit persistence | Ephemeral profile by default; persistent storage opt-in with an explicit data directory; never share storage implicitly (`webview_profile` capability) | Disk residue after crash; browsing-data clear must report completion results (W9) |
| T6 | Permissions (camera, geolocation, clipboard, notifications) | Silent grants | Default-deny; every request answered through a `DecisionToken`; timeouts deny; counters recorded for diagnostics | Provider differences in when requests fire; capability honesty required |
| T7 | Downloads | Silent auto-download, path surprises | Default-deny or explicit cancellable prompt; report the final path; never auto-open | OS-level download behaviour differences per provider |
| T8 | New windows / popups | Popup abuse, navigation escape from policy | Default-deny; explicit choice between in-app navigation and system browser hand-off; no unrestricted popups | Provider APIs differ (window-open handling must be wired per lane) |
| T9 | Process/runtime failure | Engine crash taking down the app; missing runtime at startup | Runtime absence is diagnosed, never fatal; engine process isolation where the provider gives it; failure reporting is a W12 requirement | Crash recovery quality is provider-specific |
| T10 | Supply chain | Loader DLL interposition (Windows), distro library staleness (Linux), OS patch lag (macOS) | Ship `WebView2Loader.dll` beside the app or link it statically; document the runtime floor per provider; provider update/security-response runbook (W12) | Enterprises may disable runtime updates; apps must feature-detect APIs and surface version info |
| T11 | Positioning/trust | Users mistaking embedded content for native decorations | The §3 wording rules; host decorations must make embedded content evident; no false address/navigation signals | Social engineering is not fully preventable by toolkit design |

Cross-cutting requirements already established by the plan and the test plan (T1):
network-independent CI fixtures on loopback only, deterministic local-server fixtures,
default-deny on timeout, explicit capability errors for platform-optional behavior, and the
release gate "any unmitigated critical trust-boundary defect blocks GA".

## 5. Per-provider embedding analysis

Desk analysis only — every "prove" item in the row remains T6 until the reopening bar (§6.3)
is met and prototypes run.

### 5.1 WebView2 (Windows)

- **Child embedding**: the WebView2 control composes into an existing HWND tree; the app
  creates the environment asynchronously and then attaches the controller to a parent window.
  The Win32 lane already owns a message pump and child-window composition (T1), so the event
  loop is owned by the application thread and no extra loop is introduced. `[UNVERIFIED]`
  specifics of controller parenting must be validated with windows-rs at prototype time.
- **Runtime detection**: two documented paths — the registry `pv` value under the two
  EdgeUpdate client keys (per-machine and per-user), or
  `GetAvailableCoreWebView2BrowserVersionString` returning non-null (T3). Windows 11 ships
  the runtime; most Windows 10 devices have it; a small remainder needs deployment (T3).
- **Distribution**: the app ships `WebView2Loader.dll` (or statically links it) and either
  the ~2 MB bootstrapper link (online) or the standalone installer (offline); fixed-version
  packaging exists but is >250 MB and cannot run from a network/UNC path (T3). Edge Stable
  must never be the backing platform in production (T3).
- **Version reporting**: runtime version from the detection API; SDK/API-version
  feature-detection is explicitly required when using recent APIs (T3).
- **Update behaviour**: the evergreen runtime updates itself; long-running apps keep the old
  version until environment objects are released, signalled by `NewBrowserVersionAvailable`
  (T3) — a W12 diagnostics item.
- **Risk**: legal/IT constraints on a Chromium-based component in some deployments; app
  packaging gains a loader binary; `[UNVERIFIED]` whether CI images carry the runtime.

### 5.2 WebKitGTK 6 (Linux, GTK4)

- **Child embedding**: WebKitGTK 6.x is the GTK4 API version of WebKitGTK (stable 2.54.0 as
  of 2026-09-16, T3); `WebKitWebView` is a GTK4 widget, so it composes directly into the
  library's GTK4 layout tree. Rust bindings exist and are maintained:
  `webkit6` 0.6.1 ("Rust bindings for WebKit 6.0", updated 2026-03-11, GitLab GNOME, T3).
- **Runtime detection**: the library is a system/distro package; absence is a load-time
  fact (dynamic linking failure) that the lane must convert into a typed capability error
  rather than a crash. Version reporting via the WebKitGTK version APIs (T3 layer).
- **Distribution**: no bundling — the distro provides it; the library documents the GTK4
  floor and WebKitGTK version floor. Enterprise/LTS distros may lag; capability reporting
  must surface the actual version.
- **Event-loop ownership**: GLib main context shared with the GTK lane — no separate loop.
  Asynchronous load callbacks arrive on the same context (T3 overview of WebKit2 process
  separation).
- **Update cadence/security**: WebKitGTK publishes security advisories (two WSA advisories in
  the two months before consultation, T3); the project must track them and re-run the
  conformance suite on updates — a real maintenance cost that only a named owner can carry.
- **Risk**: distro coverage variance; GTK4-WebKitGTK packaging differences between
  distributions `[UNVERIFIED]`.

### 5.3 WKWebView (macOS)

- **Child embedding**: WKWebView is an AppKit view placed in the window's view hierarchy; the
  Cocoa lane's run loop owns it (T1 lane shape, T3 Apple documentation).
- **Runtime detection**: none needed in the WebView2 sense — WebKit ships with the OS
  (system framework); the floor is a macOS version floor, and the capability record reports
  it. `[UNVERIFIED]` policy for very old OS floors — the project's macOS support matrix
  applies.
- **Distribution**: nothing to ship beyond the app; security updates arrive with OS updates.
- **Event-loop ownership**: the Cocoa run loop; navigation policy via the navigation delegate
  and script messaging via the user-content controller (T3 Apple documentation).
- **Risk**: macOS parity work is tracked in the backlog (T1), so WebView parity on
  Cocoa is downstream of Cocoa parity — the plan's critical path already says this.

### 5.4 Cross-provider summary

| Dimension | WebView2 | WebKitGTK 6 | WKWebView |
|---|---|---|---|
| Child embedding | HWND child (async environment) | GTK4 widget (direct) | NSView (direct) |
| Runtime detection | registry or version API | library presence/version | OS version |
| Distribution obligation | loader DLL + bootstrapper/installer | distro package | none |
| Version reporting | runtime version + API feature-detection | WebKitGTK version | OS/WebKit version |
| Event loop | app message pump (existing) | GLib context (existing) | Cocoa run loop (existing) |
| Security cadence owner | Microsoft | distro + WebKitGTK team (WSA advisories) | Apple OS updates |
| Concrete blocker | none structural; packaging/IT policy | distro variance; owner required | Cocoa backend maturity |

Ecosystem note (T3): a third-party capability-driven adapter crate targeting all three
system webviews exists (crates.io `scrying`, 0.7.x, September 2026) — evidence that the
embedding mechanics are tractable for small teams, and a possible external-adapter avenue if
the project ever wants findings without owning the implementation.

## 6. Gate decision

### 6.1 Threshold evaluation

| Gate threshold (row text) | Status | Basis |
|---|---|---|
| Three written adopter use cases | **FAIL — 0 of 3** | §2.1 (T1/T6) |
| "No webview shell" positioning approved | **PASS — conditional** | §3 (approved wording; publication gated) |
| Threat model for remote/local content, scripts, profiles, permissions, downloads, new windows | **DRAFTED — review pending** | §4 (security review is a separate funded prerequisite) |
| Child embedding proven per provider | **UNPROVEN — deferred by gate** | §5 desk analysis only; no prototype authorized while the gate fails |
| Runtime detection proven | **UNPROVEN — deferred by gate** | §5 (documented APIs identified) |
| Distribution proven | **UNPROVEN — deferred by gate** | §5 (paths identified; no packaging work) |
| Event-loop ownership proven | **PARTIAL (desk)** | §5.4 shows all three engines live inside the lanes' existing pumps; no prototype |

### 6.2 Decision

**Defer B-086 through B-090.** Two independent deferral triggers fire (adopter count and
absent owner paths); the row instructs deferral on either. Operationally:

- `webview` stays an empty feature; no `WidgetKind::WebView`; no support/screenshot/docs
  claims; this document is the only artifact.
- The five-year plan's advisory note holds: do not publish a date from this bet.
- Any future implementation wave starts from §6.3, not from B-086.

### 6.3 Reopening bar (all required)

1. Three written use cases meeting §2.3, from named adopters.
2. A named owner path per provider family (plan ownership model: Win32/WebView2, GTK/WebKitGTK,
   Cocoa/WKWebView) — funded, not aspirational.
3. Security-review capacity identified (the plan's 0.4 FTE gate surge).
4. An accepted default-deny enforcement design covering navigation, new windows, permissions,
   and downloads on all three providers (the design can reuse ADV-002's `DecisionToken`
   semantics, T1, but needs interface-level per-provider validation).
5. Then, and only then, provider prototypes proving child embedding, runtime detection,
   distribution, and event-loop ownership, plus the test-plan §9 offline-fixture suite.

## 7. Residual risks and non-actions

| Item | Note |
|---|---|
| Deferral is not a permanent rejection | The reduced plan explicitly keeps findings; a quarterly review can reopen when evidence appears |
| Marketing pressure to pre-announce | §3 rules prohibit it; the risk is social, not technical |
| Provider churn before reopening | Plan weakness 3; revalidate APIs, versions, and advisories at reopening (T6) |
| Threat-model staleness | The draft §4 must be re-reviewed against provider changes at reopening |
| Feature creep from "embedded content" | Anything beyond embedded content (application shells, remote UI frameworks) stays explicitly out of scope |

## 8. Open questions

1. Would a single *strong* adopter with a funded use case lower the three-adopter bar? The
   row says three; changing the bar is a plan amendment, not a spike outcome.
2. Should the project's public positioning change *at all* before any control exists? §3
   answers no; flagged for the next strategy review.
3. Which provider leads if the program is ever funded? Desk analysis suggests WebKitGTK 6 is
   the cheapest structural fit (GTK4-native, maintained bindings) and WebView2 the most
   deployment-sensitive; the plan's staffing model must decide.

## 9. Sources

Repository (T1, read 2026-09-25): `ADOPTERS.md`; `docs/roadmaps/advanced-controls-five-year-plan.md`
(Bet 4, Y4 Q1 gate, assumption registry, reduced plan); `docs/quality/advanced-controls-test-plan.md`
§9; `docs/spikes/advanced-control-architecture-rfc.md`; `Cargo.toml` (`webview` placeholder);
`docs/backlog.md` (B-198 status).

Upstream (T3, consulted 2026-09-25):

- WebView2 distribution, runtime detection, bootstrapper/standalone installers, fixed
  version limits, loader DLL, and `NewBrowserVersionAvailable`:
  <https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/distribution>.
- WebKitGTK project page (release 2.54.0, WebKit2 process separation, security advisories,
  GTK4 API documentation links): <https://webkitgtk.org/>.
- `webkit6` Rust bindings 0.6.1: <https://crates.io/crates/webkit6>.
- Apple WKWebView documentation: <https://developer.apple.com/documentation/webkit/wkwebview>.
- `scrying` capability-driven webview adapter (ecosystem signal):
  <https://crates.io/crates/scrying>.
