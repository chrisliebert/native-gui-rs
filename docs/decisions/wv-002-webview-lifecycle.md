# WV-002 decision: WebView lifecycle, capabilities, navigation, and content (W1-W2)

- **Backlog row:** B-086 (WV-002), lane L10 of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  defines the normative interface, lifecycle, capability reporting, navigation model, and Mock
  test oracle for WebView portable manifest groups W1 and W2.
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, Year 4 Q1 entry gate, W1–W12 manifests).
  - `docs/spikes/wv-001-webview-entry-gate-spike.md` (WV-001 findings, positioning, draft threat model, reopening bar).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: `webview` feature, `WebViewBackend`, `OperationId`, `host_advanced_control`).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`.
  - `docs/backlog.md` (B-084 epic, B-085 spike, B-086, B-087, B-088, B-089, B-090).

---

## 1. Problem statement and context

The Native GUI project positions itself as a native desktop GUI toolkit ("native platform controls,
no webview shell"). However, real-world productivity applications frequently require embedding
web-rendered documents, OAuth/SSO login surfaces, or third-party web content without sacrificing
the native host application shell.

In the five-year plan (`docs/roadmaps/advanced-controls-five-year-plan.md`), WebView is Bet 4,
structured as an **optional, feature-gated advanced control** evaluated against twelve portable
capability groups (W1–W12). In WV-001 (`docs/spikes/wv-001-webview-entry-gate-spike.md`, B-085),
the initial entry gate recorded a **deferral** on adopting production implementations until
written adopter use cases and platform maintainer paths are established.

However, the architecture requires an unambiguous, doc-first contract before any code is written.
This decision document establishes the normative contract for the first two manifest groups:
- **W1 (Lifecycle and capabilities):** asynchronous creation, readiness notification, failure
  reporting, runtime presence detection, provider and engine identification, and initial profile
  configuration.
- **W2 (Navigation and content):** loading URLs, injecting raw HTML with base URLs, reload and stop
  commands, title and URL tracking, and busy state observation.

This document resolves the critical technical question: **How does an application initialize and
drive a native web engine asynchronously without blocking the UI thread, crashing on missing runtimes,
or violating the library's native identity?**

---

## 2. Current codebase audit and architectural precedent

A fresh audit of `src/` confirms:
1. **No webview engine exists today:** `WidgetKind` does not have a `WebView` variant;
   `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/` contains no browser bindings; `Cargo.toml` has no webview-related dependencies.
2. **Feature architecture is already specified:** `ADV-002` establishes that `webview` is an
   independent, opt-in Cargo feature (`default = []`). It must never be part of the default crate
   features or standard widget set.
3. **Minimum hosting hook defined:** `Backend::host_advanced_control` exists in `ADV-002` with
   `AdvancedFamily::WebView`. A backend returns `GuiError::UnsupportedCapability("advanced_control")`
   by default.
4. **Operation correlation:** Asynchronous actions across the library (such as background tasks in
   `crates/native-gui-core/src/async_ui.rs`) use correlation tokens. For advanced controls, `ADV-002` specifies
   `OperationId(pub u64)` minted monotonically by `Ui`.
5. **No panics on missing runtimes:** Library conventions forbid fatal errors or panics when an
   optional system component is absent. Missing runtimes must surface as structured diagnostic
   errors.

---

## 3. Architecture and feature boundary

### 3.1 Cargo feature gate
WebView lives entirely behind the `webview` Cargo feature:
```toml
[features]
webview = [] # Will pull in platform-specific bindings when native backends are implemented
```
When `webview` is disabled, no WebView types, methods, or symbols exist in the public API.

### 3.2 Hosting model
WebView is a child control hosted within a native container widget (`WidgetKind::Container`).
An application creates a container and invokes the facade method to host the webview:

```rust
// Application pattern
let container = ui.create_widget(WidgetSpec::container().with_size(800.0, 600.0))?;
ui.attach_child(window, container)?;

let init_op = ui.host_webview(container, WebViewOptions::default())?;
```

Hosting associates the container's `WidgetId` with a backing native web view controller.

### 3.3 The `WebViewBackend` extension trait

Following the ADV-002 pattern, backend capabilities are defined in an extension trait:

```rust
#[cfg(feature = "webview")]
pub trait WebViewBackend: Backend {
    /// Inspect runtime provider capabilities for WebView on this platform.
    fn webview_capabilities(&self) -> WebViewCapabilities;

    /// Initialize and host a native webview inside the given widget container.
    fn host_webview(
        &mut self,
        host: WidgetId,
        options: WebViewOptions,
        op_id: OperationId,
    ) -> GuiResult<()>;

    /// Terminate and release the hosted webview.
    fn destroy_webview(&mut self, host: WidgetId) -> GuiResult<()>;

    /// Initiate asynchronous navigation to a URL.
    fn webview_load_url(
        &mut self,
        host: WidgetId,
        url: &str,
        op_id: OperationId,
    ) -> GuiResult<()>;

    /// Set page HTML content with an optional base URL for relative assets.
    fn webview_set_html(
        &mut self,
        host: WidgetId,
        html: &str,
        base_url: Option<&str>,
        op_id: OperationId,
    ) -> GuiResult<()>;

    /// Reload the current page.
    fn webview_reload(&mut self, host: WidgetId, op_id: OperationId) -> GuiResult<()>;

    /// Stop any in-progress page loading.
    fn webview_stop(&mut self, host: WidgetId) -> GuiResult<()>;

    /// Synchronously query the current URL if known.
    fn webview_current_url(&self, host: WidgetId) -> GuiResult<Option<String>>;

    /// Synchronously query the current page title if known.
    fn webview_title(&self, host: WidgetId) -> GuiResult<Option<String>>;

    /// Synchronously query whether the webview is currently loading content.
    fn webview_is_busy(&self, host: WidgetId) -> GuiResult<bool>;
}
```

---

## 4. Lifecycle contract (W1)

### 4.1 Readiness state machine

Each hosted webview instance traverses a well-defined lifecycle:

```
[Uninitialized]
       │
       ▼ (host_webview called -> returns OperationId)
 [Initializing]
       │
       ├──► (runtime missing or environment error) ──► [Failed]
       │
       ▼ (engine created, native controller attached)
    [Ready] ◄─────────────────────────┐
       │                              │
       ├──► (load_url / set_html) ────┤
       │    [Navigating / Loading] ───┘
       │
       ▼ (destroy_webview or parent container removed)
  [Terminated]
```

### 4.2 Lifecycle types and options

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewProviderKind {
    Mock,
    WebView2,
    WebKitGtk,
    WkWebView,
    Custom(String),
}

#[derive(Debug, Clone)]
pub struct WebViewProfileConfig {
    /// Name of the profile context. None = default profile.
    pub name: Option<String>,
    /// Ephemeral in-memory session (no cookies or cache written to disk).
    pub ephemeral: bool,
    /// Custom data directory for storage (cookies, IndexedDB, HTTP cache).
    /// If None, platform default app-data location is used.
    pub data_directory: Option<PathBuf>,
}

impl Default for WebViewProfileConfig {
    fn default() -> Self {
        Self {
            name: None,
            ephemeral: true, // Default-secure: ephemeral unless explicitly requested
            data_directory: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct WebViewOptions {
    /// Storage and session profile configuration.
    pub profile: WebViewProfileConfig,
    /// Default background color prior to document render (avoids white flashes).
    pub default_background_color: Option<Color>,
    /// Initial URL to navigate to once initialized.
    pub initial_url: Option<String>,
}
```

### 4.3 Async creation and events

Initialization of webview engines (especially WebView2 environment creation and WebKit process
spawning) is inherently asynchronous and must never block the platform message pump.

1. `Ui::host_webview` mints an `OperationId` and transitions the internal tracking state for `host`
   to `Initializing`.
2. When the backend completes engine initialization, it pushes a `UiEvent::WebViewCreated`:
   ```rust
   UiEvent::WebViewCreated {
       widget_id: WidgetId,
       operation_id: OperationId,
       provider: WebViewProviderKind,
       version: String,
   }
   ```
3. If initialization fails (e.g., WebView2 runtime missing, WebKitGTK shared library incompatible,
   or insufficient permissions), the backend pushes:
   ```rust
   UiEvent::WebViewFailed {
       widget_id: WidgetId,
       operation_id: OperationId,
       error: GuiError,
   }
   ```

### 4.4 The Pre-Readiness Discipline

A critical defect in GUI webview bindings is caller races: applications issue `load_url` or
`set_html` immediately after constructing the widget, before the underlying native controller
is ready.

**The Contract Rule:**
- The `Ui` facade maintains a state flag per hosted webview.
- If `load_url`, `set_html`, or `reload` is called while the webview is in the `Initializing` state,
  the command **must not crash or be silently dropped**.
- The `Ui` layer queues at most one pending initial navigation command. Upon receiving
  `WebViewCreated`, any queued navigation is immediately dispatched.
- State inspection calls (`current_url`, `title`, `is_busy`) during `Initializing` return
  `Ok(None)` and `Ok(false)` respectively.
- Calls made while in `Failed` or `Terminated` return `Err(GuiError::InvalidOperation("webview is not ready"))`.

### 4.5 Teardown and cleanup

- Calling `ui.destroy_webview(widget_id)` or removing the host container via `ui.remove(widget_id)`
  immediately invalidates the webview handle, cancels all pending operations with `OperationCancelled`,
  detaches the child native view/HWND, and frees engine resources.
- In-flight network loads are aborted (`Stop`).
- No further events for that `widget_id` will be dispatched after destruction.

---

## 5. Runtime capability reporting (W1)

Not all platforms support all features or even possess a webview runtime. The contract provides
transparent capability discovery:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebViewCapabilities {
    /// True if an engine provider is installed and ready to be hosted.
    pub supported: bool,
    /// The provider engine family.
    pub provider: WebViewProviderKind,
    /// Informational version string of the underlying browser engine.
    pub version: Option<String>,
    /// Whether persistent custom profiles are supported.
    pub supports_custom_profiles: bool,
    /// Whether setting custom HTML strings with base URLs is supported.
    pub supports_set_html: bool,
    /// Whether explicit stop/reload controls are available.
    pub supports_stop_reload: bool,
}

impl WebViewCapabilities {
    pub const fn none() -> Self {
        Self {
            supported: false,
            provider: WebViewProviderKind::Mock,
            version: None,
            supports_custom_profiles: false,
            supports_set_html: false,
            supports_stop_reload: false,
        }
    }
}
```

### 5.1 Runtime detection without application crash

- **Windows:** Detection verifies registry keys (`ClientState` / `pv`) or calls
  `GetAvailableCoreWebView2BrowserVersionString`. If absent, `supported` is `false`, and
  attempting `host_webview` yields a structured `GuiError::UnavailableProvider("WebView2 runtime not found")`.
- **Linux:** Dynamic check for `libwebkit2gtk-4.1.so.0` or `libwebkitgtk-6.0.so.4`. If missing,
  reports `supported = false`.
- **macOS:** WKWebView is available in `WebKit.framework` on macOS 10.10+.
- **Mock:** Always reports `supported: true`, `provider: WebViewProviderKind::Mock`.

---

## 6. Navigation and content contract (W2)

### 6.1 Navigation commands

All content loading operations are asynchronous and return an `OperationId`:

1. **`ui.webview_load_url(widget_id, url) -> GuiResult<OperationId>`**
   - Validates that `url` contains a valid scheme (`http://`, `https://`, `file://`, or an app-registered custom scheme).
   - Relative URLs without schemes are rejected with `GuiError::InvalidArgument`.
   - Starts navigation and triggers busy state.

2. **`ui.webview_set_html(widget_id, html, base_url) -> GuiResult<OperationId>`**
   - Injects raw HTML into the webview.
   - `base_url` resolves relative paths (e.g. `<img src="local.png">`).
   - If `base_url` is `None`, defaults to an internal sandboxed origin (`about:blank` or `native-gui://localhost/`).

3. **`ui.webview_reload(widget_id) -> GuiResult<OperationId>`**
   - Reloads the currently loaded document.

4. **`ui.webview_stop(widget_id) -> GuiResult<()>`**
   - Synchronously commands the engine to halt pending network transfers.
   - Transitions `is_busy` to `false`.

### 6.2 State observation and events

WebViews notify the application via the unified `UiEvent` channel:

```rust
// Added to crates/native-gui-core/src/events.rs behind #[cfg(feature = "webview")]
pub enum UiEvent {
    // ... existing variants ...

    /// WebView has commenced loading a document.
    WebViewNavigating {
        widget_id: WidgetId,
        operation_id: OperationId,
        url: String,
    },

    /// WebView finished loading a document.
    WebViewLoaded {
        widget_id: WidgetId,
        operation_id: OperationId,
        url: String,
        status_code: Option<u16>, // HTTP status if applicable
    },

    /// Page title was received or changed by DOM mutation.
    WebViewTitleChanged {
        widget_id: WidgetId,
        title: String,
    },

    /// The webview entered or exited a busy (loading) state.
    WebViewBusyChanged {
        widget_id: WidgetId,
        is_busy: bool,
    },
}
```

### 6.3 State query contract

The `Ui` facade exposes synchronous property queries backed by cached native values:
- `ui.webview_current_url(widget_id) -> GuiResult<Option<String>>`
- `ui.webview_title(widget_id) -> GuiResult<Option<String>>`
- `ui.webview_is_busy(widget_id) -> GuiResult<bool>`

These queries read directly from synchronized local state maintained by the backend event bridge,
guaranteeing $O(1)$ performance without crossing thread or IPC boundaries.

---

## 7. Deterministic Mock provider contract

Headless testing and CI cannot depend on GPU drivers, system webview runtimes, or network connectivity.
The `Mock` backend implements the full `WebViewBackend` trait as a deterministic state machine:

### 7.1 Scriptable Mock state
The `MockBackend` exposes test-only controls:
```rust
#[cfg(feature = "webview")]
impl MockBackend {
    /// Configure whether webview initialization will succeed or fail on next host call.
    pub fn script_webview_init_result(&mut self, result: Result<String, GuiError>);

    /// Force emit title change.
    pub fn script_webview_title(&mut self, host: WidgetId, title: &str);

    /// Force complete pending load operation.
    pub fn script_webview_load_complete(&mut self, host: WidgetId, status_code: u16);
}
```

### 7.2 Deterministic event sequence
In `MockBackend`:
1. `host_webview`:
   - If scripted to succeed: queues `WebViewCreated` immediately.
   - If `initial_url` was given: queues `WebViewNavigating` and `WebViewLoaded` on subsequent ticks.
2. `webview_load_url(host, url)`:
   - Sets `is_busy = true`.
   - Queues `WebViewBusyChanged { is_busy: true }`.
   - Queues `WebViewNavigating { url }`.
   - Automatically completes on the next `wait_event` or `poll_event` tick, updating `current_url`,
     setting `is_busy = false`, and emitting `WebViewLoaded` and `WebViewBusyChanged { is_busy: false }`.
3. `webview_set_html(host, html, base_url)`:
   - Sets `current_url = base_url.unwrap_or("about:blank")`.
   - Emits `WebViewLoaded` with `status_code: Some(200)`.

This enables 100% headless test coverage in CI without spawning external processes or network fixtures.

---

## 8. Per-backend native mapping

### 8.1 Windows (WebView2)
- **Engine:** Microsoft Edge WebView2 Evergreen Runtime.
- **Embedding:** Creates an environment via `CreateCoreWebView2EnvironmentWithOptions`, then creates
  a `CoreWebView2Controller` attached to the host HWND.
- **Event integration:** `add_NavigationStarting`, `add_NavigationCompleted`,
  `add_DocumentTitleChanged` post custom messages (`WM_BRIDGED_WEBVIEW_*`) to the parent HWND
  message pump to ensure execution on the main UI thread.
- **Content:** `Navigate` for URLs; `NavigateToString` for HTML.

### 8.2 Linux (WebKitGTK 6)
- **Engine:** `WebKitWebView` from `libwebkitgtk-6.0`.
- **Embedding:** `WebKitWebView` is a `GtkWidget`. It is added directly to the parent GTK box/fixed
  container via standard GTK widget hierarchy methods.
- **Event integration:** Connects to signals `load-changed` (maps to Navigating, Loaded),
  `notify::title` (TitleChanged), and `notify::is-loading` (BusyChanged) on the GLib main context.
- **Content:** `webkit_web_view_load_uri`, `webkit_web_view_load_html`.

### 8.3 macOS (WKWebView)
- **Engine:** `WKWebView` from Apple `WebKit.framework`.
- **Embedding:** `WKWebView` is an `NSView`. Added as subview to the host view container.
- **Event integration:** Implements `WKNavigationDelegate` (`didStartProvisionalNavigation`,
  `didFinishNavigation`, `didFailNavigation`) and observes KVO keys `title` and `loading`.
- **Content:** `loadRequest:`, `loadHTMLString:baseURL:`.

---

## 9. Security, safety, and default-deny policies

In accordance with the WV-001 threat model:
1. **Default-deny profiles:** Storage is ephemeral by default (`WebViewProfileConfig::default()`).
   Persistent data directories require deliberate opt-in.
2. **Safe URL validation:** Schemes are restricted. `javascript:` URLs passed to `load_url` are
   strictly rejected with `GuiError::SecurityViolation("javascript: URLs are prohibited in load_url")`.
3. **Base URL containment:** `set_html` without an explicit base URL does not inherit file-system
   access permissions.
4. **Origin isolation:** Profiles are isolated per configuration name; credentials and storage are
   never implicitly shared between distinct webview instances.

---

## 10. Acceptance criteria and verification checklist

An implementation row claiming B-086 must satisfy the following checklist:

| ID | Criterion | Verification method |
|---|---|---|
| AC-W1-01 | `webview` feature is off by default and compiles cleanly when enabled. | `cargo check --no-default-features --features webview` |
| AC-W1-02 | `host_webview` returns an `OperationId` and emits `WebViewCreated` on Mock. | Automated unit test in `crates/native-gui-mock/src/lib.rs` |
| AC-W1-03 | Missing native runtime returns `GuiError::UnavailableProvider` without panic. | Unit test verifying error return when probe fails |
| AC-W1-04 | Pre-readiness calls are queued and executed upon readiness. | Mock test issuing `load_url` immediately after `host_webview` |
| AC-W1-05 | Teardown cleans up state and cancels in-flight operations. | Test verifying no events delivered after `destroy_webview` |
| AC-W2-01 | `load_url` emits `WebViewNavigating` then `WebViewLoaded`. | Functional test asserting event sequence |
| AC-W2-02 | `set_html` renders HTML string and sets base URL. | Mock test asserting `current_url` matches base URL |
| AC-W2-03 | `current_url`, `title`, and `is_busy` reflect current state. | Assertions matching scripted Mock transitions |
| AC-W2-04 | Rejection of `javascript:` URLs in `load_url`. | Test asserting `GuiError::SecurityViolation` |
| AC-W2-05 | Full Mock test suite passes in CI without GPU/network. | `cargo test --features webview` |
