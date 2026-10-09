# WV-003 decision: WebView policy, errors, history, and page interaction (W3-W5)

- **Backlog row:** B-087 (WV-003), lane L10 of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  defines the normative interface, security policy mechanisms, structured error types, history
  state, and page interaction surface for WebView manifest groups W3, W4, and W5.
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, capability manifests W3, W4, W5).
  - `docs/decisions/wv-002-webview-lifecycle.md` (WV-002: W1-W2 lifecycle, capabilities, navigation, content).
  - `docs/spikes/wv-001-webview-entry-gate-spike.md` (WV-001: threat model T1-T11, default-deny architecture).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: `DecisionToken` semantics, `OperationId`, `WebViewBackend`).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`.
  - `docs/backlog.md` (B-084 through B-090).

---

## 1. Problem statement and context

Embedding a web browser engine introduces untrusted third-party code and content into the desktop
process tree. Without strict host-application policy controls, an embedded webview can:
1. Navigate freely to malicious external domains.
2. Spawn uncontrolled popup windows that bypass application chrome.
3. Access sensitive system hardware (microphones, cameras, location) or clipboard data via silent permission grants.
4. Trigger arbitrary file downloads directly to disk.
5. Hang or crash the application when network, DNS, or TLS errors occur.

In `docs/roadmaps/advanced-controls-five-year-plan.md`, manifest groups W3, W4, and W5 govern these
concerns:
- **W3 (Policy and errors):** Cancellable navigation requests, comprehensive error classification,
  new-window decisions, close requests, fullscreen requests, permission gates, and download policies.
- **W4 (History):** Backward/forward traversal, history availability queries, and capability-gated
  history list inspection, clearance, and disabling.
- **W5 (Page interaction):** Text search within page content, optical/page zoom factors, text
  selection and DOM source extraction, standard clipboard shortcuts, and context menu interception.

This document resolves: **How does native-gui enforce a rigorous, default-deny security boundary
and robust page control model across heterogeneous native web engines (WebView2, WebKitGTK, WKWebView)
without leaking engine-specific quirks or freezing the UI thread?**

---

## 2. Current codebase audit and WV-002 foundations

This contract directly builds upon:
1. **WV-002 (`docs/decisions/wv-002-webview-lifecycle.md`):** Established `WebViewBackend`,
   `OperationId`, `WebViewOptions`, asynchronous readiness, URL loading, and HTML injection.
2. **ADV-002 (`docs/spikes/advanced-control-architecture-rfc.md`):** Defined the one-shot
   `DecisionToken` model with mandatory **default-deny** semantics.
3. **WV-001 (`docs/spikes/wv-001-webview-entry-gate-spike.md`):** Drafted threat model items T1
   (remote content), T6 (permissions), T7 (downloads), and T8 (new windows).

**Audit Findings:**
- Existing dialogs (`show_confirm_dialog`, B-032) use monotonic token correlation, validating the
  token-response event pattern.
- Currently, no mechanism exists in the codebase to veto or redirect in-flight navigation,
  intercept new windows, inspect web history, or adjust page zoom.

---

## 3. Policy and security interception contract (W3)

All security-sensitive browser operations require host consent. The library adopts an asynchronous,
non-blocking **`DecisionToken`** pattern.

### 3.1 The `DecisionToken` mechanism

When the native web engine initiates a policy-sensitive action, it suspends the operation and
dispatches a high-priority `UiEvent` containing an allocated `DecisionToken`:

```rust
pub struct DecisionToken {
    id: OperationId,
    resolved: std::sync::atomic::AtomicBool,
    sender: std::sync::mpsc::SyncSender<PolicyDecision>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyDecision {
    Allow,
    Deny,
}

impl DecisionToken {
    pub fn id(&self) -> OperationId { self.id }

    /// Expressly allow or deny the action.
    pub fn decide(self, decision: PolicyDecision) {
        if !self.resolved.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let _ = self.sender.send(decision);
        }
    }

    /// Convenience helper for allowing.
    pub fn allow(self) { self.decide(PolicyDecision::Allow); }

    /// Convenience helper for denying.
    pub fn deny(self) { self.decide(PolicyDecision::Deny); }
}

impl Drop for DecisionToken {
    /// DEFAULT-DENY RULE: Dropping a token without deciding automatically denies the request.
    fn drop(&mut self) {
        if !self.resolved.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let _ = self.sender.send(PolicyDecision::Deny);
        }
    }
}
```

### 3.2 Navigation policy

Before loading any frame or navigating away from the current page, the webview emits:
```rust
UiEvent::WebViewNavigationStarting {
    widget_id: WidgetId,
    operation_id: OperationId,
    url: String,
    is_user_gesture: bool,
    is_main_frame: bool,
    token: DecisionToken,
}
```
- **Allow:** The engine proceeds with navigation.
- **Deny / Drop / Timeout (5s default):** Navigation is aborted immediately. Emits `WebViewError`
  with `WebViewError::NavigationCancelled`.

### 3.3 New window policy

When a page requests a new window (via `<a target="_blank">` or `window.open()`):
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NewWindowDecision {
    Deny,
    OpenInPlace,               // Navigate current webview instead
    OpenInNewWindow(WidgetId), // Reparent to another hosted WebView container
    OpenInSystemBrowser,       // Launch default external OS browser (via open::that)
}

pub struct NewWindowDecisionToken {
    id: OperationId,
    // ... one-shot atomic channel ...
}
```
Dispatches:
```rust
UiEvent::WebViewNewWindowRequested {
    widget_id: WidgetId,
    operation_id: OperationId,
    target_url: String,
    is_user_gesture: bool,
    token: NewWindowDecisionToken,
}
```
*Default on drop:* `NewWindowDecision::Deny`.

### 3.4 Hardware and privacy permission policy

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebPermissionKind {
    Geolocation,
    Camera,
    Microphone,
    Notifications,
    ClipboardRead,
    Sensors,
}

UiEvent::WebViewPermissionRequested {
    widget_id: WidgetId,
    operation_id: OperationId,
    permission: WebPermissionKind,
    origin: String,
    token: DecisionToken,
}
```
*Default on drop:* `PolicyDecision::Deny`. Permissions are never granted silently.

### 3.5 Download policy

When the webview encounters a response with `Content-Disposition: attachment` or an unhandled MIME type:
```rust
pub enum DownloadDecision {
    Deny,
    Allow { destination: PathBuf },
}

UiEvent::WebViewDownloadRequested {
    widget_id: WidgetId,
    operation_id: OperationId,
    url: String,
    suggested_filename: String,
    content_length: Option<u64>,
    mime_type: Option<String>,
    token: DownloadDecisionToken,
}
```
*Default on drop:* `DownloadDecision::Deny`. Silent or automatic downloads are strictly prohibited.

### 3.6 Window close and fullscreen requests

- `UiEvent::WebViewCloseRequested { widget_id: WidgetId }`: emitted when `window.close()` is called.
  The host application chooses whether to destroy the widget or ignore the request.
- `UiEvent::WebViewFullscreenRequested { widget_id: WidgetId, enter_fullscreen: bool, token: DecisionToken }`:
  emitted on HTML5 fullscreen requests.

---

## 4. Structured error model (W3)

Web navigation can fail for dozens of distinct network, protocol, and security reasons. Rather than
flattening errors to unstructured strings, native-gui defines a typed hierarchy:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewNetworkError {
    DnsLookupFailed,
    ConnectionRefused,
    ConnectionTimedOut,
    ConnectionReset,
    HostUnreachable,
    ProxyError,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewTlsError {
    CertificateExpired,
    CertificateUntrusted,
    HostnameMismatch,
    CertificateRevoked,
    GeneralSslFailure,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WebViewError {
    Network(WebViewNetworkError),
    Tls(WebViewTlsError),
    Http { status_code: u16, reason: String },
    NavigationCancelled,
    ContentBlocked { reason: String }, // e.g., mixed content or security policy
    EngineCrashed,
    Unknown(String),
}
```

When an error occurs, the engine emits:
```rust
UiEvent::WebViewError {
    widget_id: WidgetId,
    operation_id: OperationId,
    error: WebViewError,
    failing_url: String,
}
```
The error event guarantees that applications can present helpful, native offline or retry UI without
parsing browser-specific error pages.

---

## 5. History navigation contract (W4)

WebViews maintain an internal session history stack (back/forward list).

### 5.1 Portable commands and state queries

```rust
pub trait WebViewHistoryApi {
    /// Check if back navigation is possible.
    fn webview_can_go_back(&self, host: WidgetId) -> GuiResult<bool>;

    /// Check if forward navigation is possible.
    fn webview_can_go_forward(&self, host: WidgetId) -> GuiResult<bool>;

    /// Navigate back in session history.
    fn webview_go_back(&mut self, host: WidgetId) -> GuiResult<OperationId>;

    /// Navigate forward in session history.
    fn webview_go_forward(&mut self, host: WidgetId) -> GuiResult<OperationId>;
}
```

Whenever the history stack changes (e.g. following a successful navigation), the backend emits:
```rust
UiEvent::WebViewHistoryChanged {
    widget_id: WidgetId,
    can_go_back: bool,
    can_go_forward: bool,
}
```
This enables native back/forward buttons in the host window toolbar to enable and disable reactively.

### 5.2 Capability-gated history controls

Engines differ in their support for direct history inspection and manipulation. These operations
are explicitly capability-gated:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebViewHistoryEntry {
    pub url: String,
    pub title: String,
}

// Backend extensions gated by capability flags:
// - `supports_history_list`:
fn webview_history_entries(&self, host: WidgetId) -> GuiResult<Vec<WebViewHistoryEntry>>;

// - `supports_history_clear`:
fn webview_clear_history(&mut self, host: WidgetId) -> GuiResult<()>;

// - `supports_history_disable`:
fn webview_set_history_enabled(&mut self, host: WidgetId, enabled: bool) -> GuiResult<()>;
```
Calling an unsupported method returns `Err(GuiError::UnsupportedCapability("webview_history_list"))`.

---

## 6. Page interaction contract (W5)

### 6.1 Text search (Find in page)

```rust
#[derive(Debug, Clone, Default)]
pub struct WebViewFindOptions {
    pub case_sensitive: bool,
    pub backwards: bool,
    pub wrap_around: bool,
}

pub trait WebViewFindApi {
    /// Search for text within the current document.
    fn webview_find(
        &mut self,
        host: WidgetId,
        query: &str,
        options: WebViewFindOptions,
    ) -> GuiResult<OperationId>;

    /// Move to the next match using previous find parameters.
    fn webview_find_next(&mut self, host: WidgetId) -> GuiResult<OperationId>;

    /// Clear match highlights and terminate find session.
    fn webview_stop_find(&mut self, host: WidgetId) -> GuiResult<()>;
}

// Dispatched as matches are located:
UiEvent::WebViewFindResult {
    widget_id: WidgetId,
    operation_id: OperationId,
    active_match_ordinal: u32, // 1-indexed current match position (0 if none)
    number_of_matches: u32,    // Total count of matching occurrences
}
```

### 6.2 Zoom controls

WebViews support logical scale factors (optical zooming of text and layout):

```rust
pub trait WebViewZoomApi {
    /// Set page zoom factor (1.0 = 100%, 1.5 = 150%). Clamped between 0.25 and 5.0.
    fn webview_set_zoom_factor(&mut self, host: WidgetId, factor: f64) -> GuiResult<()>;

    /// Read the current zoom factor.
    fn webview_zoom_factor(&self, host: WidgetId) -> GuiResult<f64>;
}

UiEvent::WebViewZoomChanged {
    widget_id: WidgetId,
    zoom_factor: f64,
}
```

### 6.3 Page text and DOM queries

Reading content out of a web page requires crossing process boundaries and must be asynchronous:

```rust
pub trait WebViewContentQueryApi {
    /// Retrieve currently highlighted/selected text (synchronous cached read).
    fn webview_selected_text(&self, host: WidgetId) -> GuiResult<Option<String>>;

    /// Extract complete plain text of the document body.
    fn webview_page_text(&mut self, host: WidgetId) -> GuiResult<OperationId>;

    /// Extract raw HTML source of the document.
    fn webview_page_source(&mut self, host: WidgetId) -> GuiResult<OperationId>;
}

// Results delivered via UiEvent:
UiEvent::WebViewPageTextExtracted {
    widget_id: WidgetId,
    operation_id: OperationId,
    text: String,
}

UiEvent::WebViewPageSourceExtracted {
    widget_id: WidgetId,
    operation_id: OperationId,
    source: String,
}
```

### 6.4 Clipboard and context menu controls

```rust
pub trait WebViewEditApi {
    fn webview_cut(&mut self, host: WidgetId) -> GuiResult<()>;
    fn webview_copy(&mut self, host: WidgetId) -> GuiResult<()>;
    fn webview_paste(&mut self, host: WidgetId) -> GuiResult<()>;
    fn webview_select_all(&mut self, host: WidgetId) -> GuiResult<()>;
    fn webview_set_context_menu_enabled(&mut self, host: WidgetId, enabled: bool) -> GuiResult<()>;
}

UiEvent::WebViewContextMenuRequested {
    widget_id: WidgetId,
    x: i32,
    y: i32,
    link_url: Option<String>,
    image_url: Option<String>,
    selection_text: Option<String>,
}
```

---

## 7. Deterministic Mock test oracle

The `MockBackend` simulates all policy checks and page interactions deterministically in CI:

```rust
#[cfg(feature = "webview")]
impl MockBackend {
    /// Configure whether upcoming navigation policies should be automatically accepted or denied.
    pub fn script_navigation_policy(&mut self, decision: PolicyDecision);

    /// Script a specific simulated network or TLS error on next load.
    pub fn script_load_error(&mut self, error: WebViewError);

    /// Script simulated find matches.
    pub fn script_find_results(&mut self, host: WidgetId, matches: u32);

    /// Advance history stack index in mock state.
    pub fn script_history(&mut self, host: WidgetId, can_back: bool, can_forward: bool);
}
```

### 7.1 Test isolation rules
- Mock never binds a real socket or makes HTTP calls.
- Policy timeouts are tested using virtual clock steps rather than real `std::thread::sleep`.
- When `script_navigation_policy(PolicyDecision::Deny)` is set, `load_url` emits `WebViewNavigationStarting`,
  automatically denies the token, and emits `WebViewError::NavigationCancelled`.

---

## 8. Per-backend native mapping

### 8.1 Windows (WebView2)
- **Navigation policy:** `ICoreWebView2::add_NavigationStarting`. Cancel by calling
  `args.SetCancel(TRUE)`.
- **New window:** `ICoreWebView2::add_NewWindowRequested`. Set `args.SetHandled(TRUE)` and forward URL.
- **Permissions:** `ICoreWebView2::add_PermissionRequested`. Answer via `args.SetState(COREWEBVIEW2_PERMISSION_STATE_DENY)`.
- **Downloads:** `ICoreWebView2_4::add_DownloadStarting`. Intercept download path or cancel.
- **History:** `get_CanGoBack`, `get_CanGoForward`, `GoBack`, `GoForward`.
- **Zoom:** `get_ZoomFactor`, `put_ZoomFactor`.

### 8.2 Linux (WebKitGTK 6)
- **Navigation policy:** Signal `decide-policy` with `WebKitPolicyDecisionType::NavigationAction`.
  Call `webkit_policy_decision_ignore()` or `webkit_policy_decision_use()`.
- **New window:** Signal `decide-policy` with `WebKitPolicyDecisionType::NewWindowAction`.
- **Permissions:** Signal `permission-request`. Call `webkit_permission_request_deny()`.
- **Downloads:** Signal `WebKitWebView::download-requested` and `WebKitDownload::decide-destination`.
- **History:** `webkit_web_view_get_back_forward_list`, `webkit_web_view_go_back`, `webkit_web_view_go_forward`.
- **Zoom:** `webkit_web_view_set_zoom_level`, `webkit_web_view_get_zoom_level`.
- **Find:** `WebKitFindController` associated with the webview.

### 8.3 macOS (WKWebView)
- **Navigation policy:** `WKNavigationDelegate` method
  `webView:decidePolicyForNavigationAction:decisionHandler:`. Invoke `decisionHandler(WKNavigationActionPolicyCancel)`.
- **New window:** `WKUIDelegate` method `webView:createWebViewWithConfiguration:forNavigationAction:windowFeatures:`.
- **Permissions:** `WKUIDelegate` method `webView:requestMediaCapturePermissionForOrigin:...`.
- **Downloads:** `WKDownloadDelegate` methods on `WKWebView` (macOS 11.3+).
- **History:** `canGoBack`, `canGoForward`, `goBack`, `goForward`.
- **Zoom:** `pageZoom` property on `WKWebView`.
- **Find:** `WKFindConfiguration` and `findString:withConfiguration:completionHandler:`.

---

## 9. Security, trust boundaries, and threat mitigation

| Threat ID (WV-001) | Vulnerability | Mitigation in WV-003 Contract |
|---|---|---|
| **T1: Untrusted Remote Content** | Drive-by malware, rogue navigation | `WebViewNavigationStarting` enforces host approval before HTTP request is dispatched. Default deny on timeout. |
| **T6: Silent Permissions** | Covert camera/mic surveillance | All sensor and hardware requests route through `WebViewPermissionRequested` with explicit user prompt obligation. |
| **T7: Drive-by Downloads** | Dropping malicious executables | `WebViewDownloadRequested` requires host application to specify destination path; auto-download is disabled. |
| **T8: Popup Abuse** | Unrestricted popups breaking host UI | `WebViewNewWindowRequested` defaults to `Deny` unless explicitly delegated to in-place navigation or default browser. |
| **T3: Script Reentrancy** | Page script hanging host event loop | Policy decisions use asynchronous channel tokens; native event pump is never blocked waiting for web JS. |

---

## 10. Acceptance criteria and verification checklist

| ID | Criterion | Verification method |
|---|---|---|
| AC-W3-01 | Unanswered `DecisionToken` automatically denies on drop. | Unit test verifying drop sends `PolicyDecision::Deny` |
| AC-W3-02 | Navigation veto stops loading and emits `WebViewError::NavigationCancelled`. | Functional Mock test |
| AC-W3-03 | Network and TLS errors are categorized into typed `WebViewError` variants. | Mock error injection test |
| AC-W3-04 | New window requests default to `Deny` unless handled. | Mock new-window test asserting `Deny` outcome |
| AC-W3-05 | Permission requests route through `WebViewPermissionRequested`. | Mock test asserting permission denial |
| AC-W4-01 | `go_back` and `go_forward` update history state and emit `WebViewHistoryChanged`. | Mock history traversal test |
| AC-W4-02 | Unsupported history operations return typed `UnsupportedCapability`. | Capability refusal test |
| AC-W5-01 | Find queries return match counts and active ordinals via `WebViewFindResult`. | Mock text search test |
| AC-W5-02 | Zoom factor clamps between 0.25 and 5.0 without engine error. | Unit test asserting zoom clamping |
| AC-W5-03 | Full W3-W5 Mock test suite runs headless in CI. | `cargo test --features webview` |
