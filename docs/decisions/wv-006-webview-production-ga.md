# WV-006 decision: WebView production, accessibility, and GA readiness (W12)

- **Backlog row:** B-090 (WV-006), lane L11 of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  defines the normative interface, accessibility contract, process failure resilience, 24-hour soak
  test requirements, security response runbook, deployment packaging, SBOM/licensing, and the hard GA
  release criteria for WebView portable manifest group W12.
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, capability manifest W12, GA criteria).
  - `docs/decisions/wv-002-webview-lifecycle.md` (WV-002: W1-W2 lifecycle, capabilities, navigation).
  - `docs/decisions/wv-003-webview-policy.md` (WV-003: W3-W5 policy, errors, history, page interaction).
  - `docs/decisions/wv-004-webview-script-bridge.md` (WV-004: W6-W8 script bridge, host messaging, local content).
  - `docs/decisions/wv-005-webview-profiles.md` (WV-005: W9-W11 profiles, browsing data, devtools, PDF).
  - `docs/spikes/wv-001-webview-entry-gate-spike.md` (WV-001: threat model T9 process failure, T10 supply chain).
  - `docs/quality/testing-matrix.md`, `docs/quality/claim-evidence-ledger.md`.
  - `docs/backlog.md` (B-084 epic through B-090).

---

## 1. Problem statement and context

Hosting an external, multi-process web engine inside a native desktop application creates immense
operational complexity. Web engines are among the largest and most complex software systems in
existence. Unlike lightweight native widgets, a hosted webview:
1. **Runs across multiple OS processes** (browser process, renderer process, GPU process, network
   service), any of which may crash, hang, or exhaust resources independently of the host.
2. **Has complex accessibility boundaries:** Screen readers and assistive tools must navigate
   seamlessly between native host controls and internal DOM trees across Win32 UI Automation (UIA),
   Linux AT-SPI2, and macOS NSAccessibility.
3. **Requires offline, hermetic CI verification:** Tests cannot query live internet endpoints, which
   introduce non-deterministic flakiness and network-induced failures.
4. **Is subject to continuous upstream zero-day CVEs:** Security vulnerabilities in Chromium or
   WebKit require clear vulnerability response runbooks and safe distribution channels.
5. **Must prove long-duration stability:** Memory leaks, zombie background processes, and graphic
   handle exhaustion over 24-hour continuous operation represent release-blocking failure modes.

Manifest group W12 governs these production realities. This document resolves: **How does native-gui
guarantee that an embedded WebView meets the strict stability, accessibility, licensing, and security
standards required for a General Availability (GA) claim without compromising the host application's
native integrity?**

---

## 2. Codebase audit and architectural foundations

This contract synthesizes the full WebView lifecycle stack:
1. **Independent Release Principle (`docs/roadmaps/advanced-controls-five-year-plan.md` §8):**
   Stable control families (`PropertyGrid`, `StyledText`) release independently. A defect or
   maintainer lapse in the `webview` optional crate feature **MUST NOT** delay or block GA for other
   controls.
2. **Crash Isolation (WV-001 T9):** A crash of the browser engine's child processes must never take
   down the host application. The host receives structured telemetry and can choose to reload,
   re-instantiate, or display a native fallback screen.
3. **Hermetic Local Testing (WV-004 W8):** All automated integration tests run entirely against
   local, in-process mock HTTP/custom-scheme fixtures or loopback listeners.
4. **Accessibility Bridge Alignment:** The host container widget implements accessibility roles
   (`Role::Document` or `Role::Group`) and coordinates focus handoff with the child web engine.

---

## 3. Accessibility bridge and focus traversal

### 3.1 Focus traversal between native decorations and web DOM

A seamless keyboard navigation model requires bidirectional focus coordination:
- **Forward Traversal (`Tab`):** When focus moves from preceding native widgets into the webview
  container, focus is transferred to the first focusable DOM element in the web document.
- **Backward Traversal (`Shift+Tab`):** When focus leaves the first focusable DOM element backward,
  focus transfers back to the native widget preceding the webview.
- **Exit Traversal:** When tabbing off the last focusable element in the web document, focus
  transfers cleanly to the next native widget in the host layout.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebFocusDirection {
    FirstElement,
    LastElement,
    RestorePrior,
}

impl<B: Backend + WebViewBackend> Ui<B> {
    /// Programmatically focus the webview content in a specific direction.
    pub fn webview_set_focus(
        &mut self,
        host: WidgetId,
        direction: WebFocusDirection,
    ) -> GuiResult<()>;
}
```

### 3.2 Platform assistive technology integration

| Platform | Native Bridge Mechanism | Screen Reader Experience |
|---|---|---|
| **Windows (UIA)** | WebView2 exposes native UIA tree attached to host HWND via `IRawElementProviderSimple`. | JAWS / NVDA / Narrator traverse directly from host UIA nodes into the web document DOM hierarchy. |
| **Linux (AT-SPI2)** | WebKitGTK 6 exposes `GtkAccessible` and implements AT-SPI D-Bus socket bridging. | Orca announces web document elements and follows DOM focus changes within the GTK window. |
| **macOS (NSAccessibility)** | WKWebView implements `NSAccessibilityElement` protocol and exposes web accessibility hierarchy. | VoiceOver navigates between Cocoa controls and WebKit elements without trapped focus. |

---

## 4. Process and runtime failure reporting

### 4.1 Process crash telemetry

When an internal browser engine process terminates unexpectedly (e.g., OOM killer, segfault, or
GPU driver reset), the engine signals the host:

```rust
pub enum UiEvent {
    // ...
    #[cfg(feature = "webview")]
    WebViewProcessFailed {
        widget_id: WidgetId,
        failure: ProcessFailureInfo,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessFailureInfo {
    pub process_kind: WebProcessKind,
    pub reason: ProcessFailureReason,
    pub exit_code: Option<i32>,
    /// Human-readable diagnostic description from the platform engine.
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebProcessKind {
    /// Web page rendering and JavaScript execution process.
    Renderer,
    /// Hardware-accelerated graphics rendering process.
    Gpu,
    /// Network protocol and socket handling service.
    NetworkService,
    /// Utility or auxiliary plugin process.
    Utility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessFailureReason {
    /// Process exceeded memory limits and was killed by the OS or runtime.
    OutOfMemory,
    /// Segmentation fault or unhandled exception.
    Crashed,
    /// Process was terminated externally (e.g. SIGKILL).
    Terminated,
    /// Communication with the child process timed out.
    Unresponsive,
    /// Unknown or platform-specific failure code.
    Unknown,
}
```

### 4.2 Recovery state machine

Upon receiving a `WebViewProcessFailed` event, the host application has three recovery paths:
1. **Automatic Reload:** Call `ui.webview_reload(host, op_id)` to re-spawn the renderer process and
   reload the previous page state.
2. **Re-initialize:** Call `ui.destroy_webview(host)` and `ui.host_webview(host, options)` to cleanly
   recreate the environment.
3. **Fallback UI:** Hide the webview container and display a native error container with diagnostic
   messages.

The native host process **never panics or terminates** due to child process failures.

---

## 5. Hermetic offline fixtures and reference examples

### 5.1 Deterministic offline test fixtures

To guarantee reproducibility across disconnected CI environments:
- **No Remote Internet Dependencies:** CI runner environments run tests with network interfaces
  disabled or loopback restricted.
- **Local Embedded HTTP Server Fixture:** Test harness spawns an ephemeral in-process `tiny_http` or
  custom socket listener on `127.0.0.1:0`.
- **Pre-recorded Fixtures:**
  - `crates/native-gui/tests/fixtures/webview/simple.html`: Basic DOM structure, headings, buttons.
  - `crates/native-gui/tests/fixtures/webview/script_test.html`: Bridge tests, JSON payload generators, exception emitters.
  - `crates/native-gui/tests/fixtures/webview/oauth_callback.html`: Mock SSO redirect simulating OAuth authorization code.

### 5.2 Reference flagship examples

Two complete, production-grade example applications are delivered with the feature:

1. **`gui_webview_docs` (and `mock_webview_docs`):**
   - Headless and GUI paired documentation browser.
   - Hosts bundled offline Markdown/HTML docs using virtual-host mapping (`https://docs.local/`).
   - Implements native toolbar with Back, Forward, Reload, Zoom controls, and search input.
   - Intercepts link clicks to external web pages, routing them to the system default browser via
     `NewWindowDecision::OpenInSystemBrowser`.

2. **`gui_webview_oauth` (and `mock_webview_oauth`):**
   - Demonstrates secure OAuth 2.0 PKCE authentication flow.
   - Uses an ephemeral profile so credentials and refresh tokens never persist in browser cookies.
   - Registers custom scheme redirect handler (`myapp://auth/callback`).
   - Extracts authorization code via `UiEvent::WebViewNavigationStarting` and closes the webview
     immediately upon completion.

---

## 6. Long-duration soak testing (24-Hour stability gate)

To prevent resource leakage in production desktop applications, the WebView family must pass an
automated 24-hour continuous soak test before GA certification:

### 6.1 Soak test parameters
- **Duration:** 24 continuous hours.
- **Workload Cycle:**
  1. Navigate to local fixture page.
  2. Execute 1,000 asynchronous JavaScript queries.
  3. Send and receive 500 bidirectional host messages.
  4. Perform 50 in-page zoom adjustments and searches.
  5. Export 5 PDF documents.
  6. Clear browsing data.
  7. Navigate to next fixture page.
- **Frequency:** 1 full cycle every 60 seconds (1,440 continuous cycles).

### 6.2 Acceptance thresholds
| Metric | Ceiling / Acceptance Rule |
|---|---|
| **Host Process RSS Memory** | Growth between hour 1 and hour 24 must not exceed **5%** (excluding engine JIT caches). |
| **OS Handle Leakage** | Windows GDI/USER objects or POSIX file descriptors must remain flat ($\pm 2\%$). |
| **Zombie Processes** | Zero orphaned renderer or helper processes remaining upon test termination. |
| **Renderer Crashes** | Zero unhandled process crashes across the entire 24-hour window. |

---

## 7. Security response and provider update runbook

### 7.1 Upstream vulnerability tracking (Chromium & WebKit)

Browser engines receive weekly security advisories and zero-day patches. native-gui defines a
strict response protocol:
1. **Advisory Monitoring:** Core maintainers subscribe to Chromium Security Releases, WebKit Security
   Advisories, and Microsoft Edge Security Updates.
2. **Severity Assessment:**
   - **Critical (Remote Code Execution / Sandbox Escape):** Release emergency patch release within
     **48 hours**.
   - **High / Medium:** Roll out in regular monthly update cycle.
3. **Distribution Strategy:**
   - **Windows:** Evergreen WebView2 runtime updates automatically via EdgeUpdate; native-gui
     monitors the minimum required runtime version string.
   - **Linux:** Distro package managers update WebKitGTK 6; runtime capability detection checks
     against vulnerable library versions.
   - **macOS:** Apple updates WebKit via macOS Security Updates; release documentation defines the
     minimum recommended macOS security patch level.

### 7.2 Supply chain and SBOM

- All binaries bundled for redistribution (e.g. `WebView2Loader.dll` on Windows) must include:
  - Cryptographic SHA-256 checksums verified in build scripts.
  - Software Bill of Materials (SBOM) in CycloneDX and SPDX format.
  - License attribution notices for Chromium, WebKit, and dependent libraries in `docs/legal/THIRD_PARTY_NOTICES.md`.

---

## 8. Deployment and packaging guide

### 8.1 Windows deployment
- **Evergreen Mode (Recommended):** Application links dynamically to `WebView2Loader.dll` (either
  vendored or dynamically loaded). Verifies runtime presence via
  `GetAvailableCoreWebView2BrowserVersionString`. If missing, prompts user with download link or runs
  the ~2 MB Microsoft Evergreen Bootstrapper.
- **Fixed Version Mode:** Supported for enterprise air-gapped environments via `custom_data_dir` and
  browser executable folder configuration.

### 8.2 Linux deployment
- System dependency on `libwebkitgtk-6.0-4` (or distro equivalent).
- Packaging scripts (`.deb`, `.rpm`, Flatpak, Snap) must declare runtime dependency:
  - Debian/Ubuntu: `libwebkitgtk-6.0-4`
  - Fedora/RHEL: `webkitgtk6.0`
  - Arch Linux: `webkit2gtk-4.1` / `webkitgtk-6.0`

### 8.3 macOS deployment
- Standard system framework (`WebKit.framework`). Zero external dependencies or redistributables.
- Requires macOS 11.0 (Big Sur) or higher.

---

## 9. Comprehensive capability support matrix

| Capability Group | Scenario / Feature | Mock | Windows (WebView2) | Linux (WebKitGTK 6) | macOS (WKWebView) | Status |
|---|---|:---:|:---:|:---:|:---:|:---:|
| **W1** | Async Lifecycle (created/failed) | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W1** | Runtime presence & version report | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W2** | Load URL / Set HTML with base URL | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W2** | Stop / Reload / Busy state | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W3** | Cancellable navigation (DecisionToken) | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W3** | New window decision interception | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W3** | Default-deny permissions & downloads | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W4** | Back / Forward traversal | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W4** | Clear / Disable History | Yes | Yes | Yes | Partial | **Capability-Gated** |
| **W5** | Find in page / Zoom factor | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W5** | Clipboard & Context Menu controls | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W6** | Async JavaScript with request IDs | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W6** | Execution timeouts & result byte limits | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W7** | Named origin-allowlisted host messages | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W7** | User scripts (DocumentStart / End) | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W8** | Virtual host / Custom scheme routing | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W8** | Traversal-safe streaming local content | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W9** | Ephemeral & Persistent profiles | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W9** | Granular browsing data clearing | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W10** | DevTools programmatic control | Yes | Yes | Yes | Partial | **Capability-Gated** |
| **W10** | Browser accelerator key suppression | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W10** | Document-wide editable mode | Yes | Yes | Yes | No | **Capability-Gated** |
| **W11** | Native print dialog | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W11** | Asynchronous headless PDF export | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W12** | Accessibility tree & focus navigation | Yes | Yes | Yes | Yes | **Required (Portable)** |
| **W12** | Process crash reporting & recovery | Yes | Yes | Yes | Yes | **Required (Portable)** |

---

## 10. General Availability (GA) gate criteria and exit checklist

Before the `webview` feature and `WebViewBackend` can be tagged General Availability (GA):

1. **Adopter Threshold:** Minimum of **three written production adopter case studies** recorded in
   `ADOPTERS.md` confirming deployment of the control in non-trivial applications.
2. **Platform Parity:** All **Required (Portable)** rows in the Section 9 support matrix must pass on
   `Mock`, `windows-backend` (Windows 10/11), `gtk-backend` (Ubuntu 24.04), and `cocoa-backend` (macOS 14+).
3. **Zero Security Trust-Boundary Violations:** 100% of conformance tests (W1-001 through W12-xxx)
   pass with zero path traversal, origin bypass, or payload quota failures.
4. **24-Hour Soak Test Certification:** Both Windows and Linux test lanes complete 24 hours of
   uninterrupted cyclic testing with $<5\%$ RSS growth and zero zombie processes.
5. **No Undocumented No-Ops:** Every optional or platform-divergent method reports a typed
   `UnsupportedCapability` error; silent failure is grounds for release rejection.
6. **Documentation & Book Chapters:** *The Native Contract* includes Chapter 32 ("Embedded Web Controls:
   The Native-Safe Escape Hatch"), covering security architecture, lifecycle, and threat models.
7. **Independence Verification:** Disabling `webview` produces zero compile warnings or missing
   symbols in the core library or standard native examples.
