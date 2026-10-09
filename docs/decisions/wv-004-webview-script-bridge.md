# WV-004 decision: WebView script bridge and local content (W6-W8)

- **Backlog row:** B-088 (WV-004), lane L11 of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  defines the normative interface, security boundary, asynchronous script execution model,
  bidirectional host messaging, user script injection, traversal-safe local content routing,
  and Mock test oracle for WebView portable manifest groups W6, W7, and W8.
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, capability manifests W6, W7, W8).
  - `docs/decisions/wv-002-webview-lifecycle.md` (WV-002: W1-W2 lifecycle, capabilities, navigation, content).
  - `docs/decisions/wv-003-webview-policy.md` (WV-003: W3-W5 policy, errors, history, page interaction, DecisionToken).
  - `docs/spikes/wv-001-webview-entry-gate-spike.md` (WV-001: threat model T2 local content, T3 script execution, T4 host messaging).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: `OperationId`, `WebViewBackend`, default-deny semantics).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`.
  - `docs/backlog.md` (B-084 epic, B-085 through B-090).

---

## 1. Problem statement and context

Modern embedded web components require tight, safe interoperability between the host Rust application
and the web document running in the browser engine. Applications need to:
1. **Execute JavaScript** asynchronously to query page state, manipulate DOM elements, or drive web
   visualizations, receiving structured JSON responses.
2. **Receive messages from the web document** without exposing the host to malicious cross-origin
   spoofing, arbitrary execution, or unconstrained message floods.
3. **Inject user scripts** deterministically at document start or document load across navigation
   boundaries (e.g., injecting polyfills or host bridge shims).
4. **Serve local application assets** (bundled HTML, CSS, JavaScript, images, or media) safely
   without running an unauthenticated local HTTP server or falling prey to directory traversal attacks.

In the five-year roadmap (`docs/roadmaps/advanced-controls-five-year-plan.md`), manifest groups W6, W7,
and W8 govern these capabilities:
- **W6 (Async script execution):** Request IDs, structured JSON results and errors, cancellation,
  execution timeouts, output size limits, and a strict rule forbidding synchronous script APIs in the
  portable tier.
- **W7 (Host messaging and user scripts):** Named message handlers, origin allowlists, bounded
  payloads, injection timing, script removal, and security audit events.
- **W8 (Local content):** Custom schemes or virtual-host mapping, MIME metadata, traversal-safe
  routing, streaming responses, and fuzz/abuse resilience.

This document resolves: **How does native-gui provide an ergonomic, high-performance script and
asset bridge across WebView2, WebKitGTK 6, and WKWebView while strictly eliminating UI reentrancy,
origin spoofing, directory traversal, and host process deadlocks?**

---

## 2. Codebase audit and architectural foundations

This contract builds directly on the foundations established in WV-001, WV-002, and WV-003:
1. **`OperationId` and Asynchrony (ADV-002, WV-002):** Every script execution is correlated with a
   monotonic `OperationId(pub u64)` minted by `Ui`. Scripts execute strictly off the main UI thread in
   the web engine process.
2. **Default-Deny Policy (WV-003):** Just as navigation requires origin validation, host messaging
   requires explicit origin allowlists. Unmatched origins cannot transmit messages to the host.
3. **Structured Error Hierarchy (WV-003):** Script evaluation failures, timeouts, and quota violations
   return typed variants of `WebViewError` instead of raw error strings or untyped panics.
4. **Absence of Synchronous Script APIs:** Audits of wxWidgets (`wxWebView::RunScript`) and existing
   cross-platform toolkits reveal that synchronous script execution is the single greatest cause of
   UI thread deadlocks and reentrancy bugs when native message loops interleave with JavaScript event
   pumps. Therefore, synchronous script evaluation is **explicitly excluded** from the portable tier.

---

## 3. Asynchronous script execution contract (W6)

### 3.1 Public API and types

Script evaluation is initiated via `Ui::webview_execute_script` and executed asynchronously by the
native engine. Results return via `UiEvent::WebViewScriptEvaluated`.

```rust
#[cfg(feature = "webview")]
impl<B: Backend + WebViewBackend> Ui<B> {
    /// Execute a JavaScript snippet asynchronously in the top-level document context.
    ///
    /// Returns the allocated `OperationId` used to correlate the completion event.
    pub fn webview_execute_script(
        &mut self,
        host: WidgetId,
        script: &str,
        options: ScriptExecutionOptions,
    ) -> GuiResult<OperationId>;

    /// Cancel a pending script execution if it has not yet completed.
    pub fn webview_cancel_script(
        &mut self,
        host: WidgetId,
        op_id: OperationId,
    ) -> GuiResult<()>;
}

/// Execution constraints for an asynchronous script invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptExecutionOptions {
    /// Maximum time permitted for evaluation before timing out (default: 5,000 ms).
    pub timeout_ms: u32,
    /// Maximum allowed payload size in bytes for the serialized JSON result (default: 1 MiB).
    pub max_result_bytes: usize,
    /// Optional isolated world/sandbox identifier where supported by the native provider.
    pub isolated_world: bool,
}

impl Default for ScriptExecutionOptions {
    fn default() -> Self {
        Self {
            timeout_ms: 5_000,
            max_result_bytes: 1_048_576, // 1 MiB
            isolated_world: false,
        }
    }
}
```

### 3.2 Result and error reporting

When script execution concludes, the engine posts a structured event into the native event queue:

```rust
pub enum UiEvent {
    // ... existing variants ...
    #[cfg(feature = "webview")]
    WebViewScriptEvaluated {
        widget_id: WidgetId,
        operation_id: OperationId,
        result: Result<serde_json::Value, ScriptError>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptError {
    /// The script could not be parsed (syntax error).
    SyntaxError(String),
    /// An unhandled JavaScript exception was thrown during execution.
    EvaluationException {
        message: String,
        stack: Option<String>,
    },
    /// The script exceeded the configured `timeout_ms`.
    Timeout,
    /// The caller explicitly cancelled the script execution.
    Cancelled,
    /// The serialized JSON result exceeded `max_result_bytes`.
    ResultTooLarge {
        size_bytes: usize,
        max_bytes: usize,
    },
    /// The webview navigated away or was destroyed before evaluation completed.
    ContextDestroyed,
    /// JSON serialization of the return value failed.
    SerializationError(String),
}
```

### 3.3 Strict prohibition of synchronous script evaluation

In adherence to the roadmap:
- **No `run_script_sync` or blocking evaluation:** Any script API that waits on engine evaluation
  while holding the Rust UI thread is prohibited in the portable API.
- **Rationale:** On Win32 (WebView2 COM pump), Linux (WebKitGTK GLib context), and macOS (WKWebView
  IPC), blocking the UI thread while awaiting a web process response either causes deadlocks (if the
  script performs synchronous XHR, alert, or postMessage back to the host) or requires recursive
  nested event pump spinning, which violates the library's reentrancy guarantees.

---

## 4. Host messaging and user scripts contract (W7)

### 4.1 Bidirectional messaging architecture

Host messaging allows scripts running in the webview to communicate with the host application. To
prevent malicious or compromised web pages from triggering host actions, the bridge enforces:
1. **Named handlers:** Messages must be addressed to an explicitly registered channel name.
2. **Origin allowlists:** Messages are discarded unless the sending document's origin exactly
   matches an approved pattern.
3. **Payload bounds:** Incoming messages exceeding size limits are rejected with security audit
   events.

```rust
/// Match rule for document origins sending host messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OriginMatcher {
    /// Matches an exact origin scheme, host, and port (e.g., `https://app.example.com:443`).
    Exact(String),
    /// Matches all subdomains of a host under a specific scheme (e.g., `https://*.example.com`).
    Subdomains { scheme: String, root_domain: String },
    /// Matches custom virtual host schemes (e.g., `app://local`).
    CustomScheme(String),
    /// Local files only (`file://` or custom local scheme).
    LocalOnly,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageHandlerSpec {
    /// Identifier exposed to JavaScript (e.g., `window.nativeGui.postMessage('api', ...)`)
    pub name: String,
    /// Set of authorized origins. If empty, all origins are DENIED.
    pub allowed_origins: Vec<OriginMatcher>,
    /// Maximum payload size in bytes (default: 512 KiB).
    pub max_payload_bytes: usize,
}
```

### 4.2 JavaScript bridge injection

When a message handler is registered, the native engine injects a lightweight, tamper-resistant
bridge object into `window.nativeGui`:

```javascript
// Injected into JavaScript context:
window.nativeGui = window.nativeGui || {};
window.nativeGui.postMessage = function(handlerName, payload) {
    // Native bindings route payload to WebViewBackend with document.location.origin
};
```

On the host side, received messages are delivered via `UiEvent`:

```rust
pub enum UiEvent {
    // ...
    #[cfg(feature = "webview")]
    WebViewMessageReceived {
        widget_id: WidgetId,
        handler_name: String,
        origin: String,
        payload: serde_json::Value,
    },
    #[cfg(feature = "webview")]
    WebViewSecurityViolation {
        widget_id: WidgetId,
        violation: SecurityViolationKind,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SecurityViolationKind {
    /// A message was received from an origin not present in the allowlist.
    UnauthorizedOrigin {
        handler_name: String,
        origin: String,
    },
    /// A message exceeded the configured byte limit.
    PayloadLimitExceeded {
        handler_name: String,
        size_bytes: usize,
        limit_bytes: usize,
    },
    /// Unregistered message handler invoked.
    UnknownHandler {
        handler_name: String,
    },
}
```

### 4.3 User script injection and removal

Applications frequently need to inject JavaScript into every loaded document before any untrusted
scripts execute (e.g., to setup polyfills, styling resets, or authentication interceptors).

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserScriptId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectionTiming {
    /// Injected immediately after the document element is created, before any page script executes.
    DocumentStart,
    /// Injected after the document has completely finished loading (DOMContentLoaded / load).
    DocumentEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserScriptSpec {
    pub source: String,
    pub timing: InjectionTiming,
    /// Whether the script should be injected into top-level document only or all frames.
    pub for_main_frame_only: bool,
    /// Origin filter restricting where this script is injected.
    pub match_origins: Vec<OriginMatcher>,
}
```

Methods on `Ui`:
```rust
impl<B: Backend + WebViewBackend> Ui<B> {
    pub fn webview_add_user_script(
        &mut self,
        host: WidgetId,
        spec: UserScriptSpec,
    ) -> GuiResult<UserScriptId>;

    pub fn webview_remove_user_script(
        &mut self,
        host: WidgetId,
        script_id: UserScriptId,
    ) -> GuiResult<()>;

    pub fn webview_clear_user_scripts(&mut self, host: WidgetId) -> GuiResult<()>;
}
```

---

## 5. Local content, custom schemes, and virtual host routing (W8)

### 5.1 Architecture: Virtual host vs Custom scheme

To host bundled application assets (documentation, offline wizards, rich graphics) securely:
1. **Virtual Host Mapping (`https://app.assets.local/`):**
   - Preferred on modern platforms (WebView2 `SetVirtualHostNameToFolderMapping`, WebKitGTK 6
     scheme handlers).
   - Serves local assets under a standard `https` scheme, avoiding security restrictions on
     CORS, Web Crypto, Web Storage, and Fetch that browsers enforce on `file://` URIs.
2. **Custom Scheme Mapping (`app://...`):**
   - Supported where required by platform capabilities (WKURLSchemeHandler on Cocoa, WebKitGTK
     `webkit_web_context_register_uri_scheme`).

### 5.2 Traversal-safe asset resolver

Serving local filesystem content introduces severe path traversal vulnerability risks. An attacker
embedding an `<img src="app://local/../../../../Windows/System32/drivers/etc/hosts">` could exfiltrate
arbitrary user files.

The library defines an asset resolver abstraction with mandatory canonicalization checks:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalContentRoute {
    /// Virtual domain or scheme (e.g. "app.assets.local" or "app")
    pub host_or_scheme: String,
    /// Root directory on the local filesystem serving the content.
    pub base_directory: std::path::PathBuf,
    /// Default index document when a directory path is requested (e.g. "index.html").
    pub default_document: Option<String>,
}

/// High-level response provided to the engine's resource interceptor.
#[derive(Debug, Clone)]
pub struct LocalResponse {
    pub status_code: u16,
    pub mime_type: String,
    pub headers: Vec<(String, String)>,
    pub body: LocalResponseBody,
}

pub enum LocalResponseBody {
    Bytes(Vec<u8>),
    Stream(std::sync::Arc<std::sync::Mutex<dyn std::io::Read + Send + 'static>>),
    NotFound,
    Forbidden,
}
```

### 5.3 Path traversal prevention invariants

Every local content request **MUST** pass the following verification sequence before opening any file:
1. **Percent-decoding:** Decode percent-encoded octets (`%2e%2e%2f` → `../`).
2. **Null-byte rejection:** If the decoded path contains `\0`, immediately return `LocalResponseBody::Forbidden` and emit `SecurityViolationKind`.
3. **Component normalization:** Reject paths containing backward slashes on POSIX or UNC paths on Windows.
4. **Canonical boundary validation:**
   ```rust
   pub fn resolve_safe_path(base_dir: &Path, relative_request: &str) -> Result<PathBuf, TraversalError> {
       let clean_relative = relative_request.trim_start_matches('/');
       let candidate = base_dir.join(clean_relative);
       let canonical_base = base_dir.canonicalize().map_err(|_| TraversalError::InvalidBase)?;
       let canonical_target = candidate.canonicalize().map_err(|_| TraversalError::NotFound)?;
       
       if canonical_target.starts_with(&canonical_base) {
           Ok(canonical_target)
       } else {
           Err(TraversalError::EscapedBaseDirectory)
       }
   }
   ```
5. **MIME type detection:** Based on the resolved file extension with a strict default of
   `application/octet-stream` for unknown extensions (preventing MIME sniffing attacks).

---

## 6. Threat model and security mitigations (T2, T3, T4)

Reviewing the threat model established in `WV-001` (§4):

| Threat ID | Vulnerability | Mitigation Strategy in WV-004 |
|---|---|---|
| **T2 (Local content)** | Path traversal, symlink escapes, arbitrary filesystem reading | Mandatory canonicalization (`starts_with(&canonical_base)`), null-byte rejection, virtual-host https mapping instead of wide `file://` permissions. |
| **T3 (Script execution)** | Main thread deadlock, infinite loops, reentrant callback storms | 100% asynchronous execution with `OperationId`, non-blocking futures, mandatory timeouts (`timeout_ms`), serialized JSON payloads with byte limits (`max_result_bytes`). |
| **T4 (Host messaging)** | Cross-origin spoofing, malicious iframes messaging host, message floods | Origin allowlisting with `OriginMatcher`, bounded message payloads, automatic handler unbinding on navigation if configured. |
| **Reentrancy** | A script execution triggers an event that synchronously drives another script | Event dispatch is strictly decoupled; all bridge events queue through the standard `UiEvent` pump; no nested modal loops. |
| **Lifecycle races** | Script completes after parent widget destroyed | The `OperationId` is looked up in the `Ui` table; if the `WidgetId` is stale, the result is silently dropped with no crash. |

---

## 7. Mock provider reference behavior and test oracle

The `MockBackend` implements the full script and local content bridge deterministically, enabling
robust unit and integration testing without requiring real web engine runtimes in CI.

### 7.1 Script execution in Mock
```rust
#[cfg(feature = "webview")]
impl MockBackend {
    /// Queue a scripted evaluation result for a given script substring or operation.
    pub fn mock_script_result(
        &mut self,
        widget_id: WidgetId,
        expected_substring: &str,
        result: Result<serde_json::Value, ScriptError>,
    );

    /// Simulate an incoming message from a given origin.
    pub fn mock_post_message(
        &mut self,
        widget_id: WidgetId,
        handler_name: &str,
        origin: &str,
        payload: serde_json::Value,
    );
}
```

### 7.2 Invariants asserted by Mock
1. If a script executes with a timeout of $N$ ms and Mock clock advances by $\ge N$ ms, it emits
   `ScriptError::Timeout`.
2. If `webview_cancel_script` is called before execution finishes, it emits `ScriptError::Cancelled`.
3. If an incoming message originates from an origin not matched by `MessageHandlerSpec::allowed_origins`,
   it drops the message and dispatches `UiEvent::WebViewSecurityViolation { violation: UnauthorizedOrigin }`.
4. If a local route request contains `../` resolving outside `base_directory`, it emits `Forbidden`.

---

## 8. Platform provider mapping

| Portable Operation | Windows (WebView2) | Linux (WebKitGTK 6) | macOS (WKWebView) |
|---|---|---|---|
| **Async Script Execution** | `CoreWebView2.ExecuteScriptAsync(script)` | `webkit_web_view_evaluate_javascript(view, ...)` | `[webView evaluateJavaScript:script completionHandler:...]` |
| **Script Cancellation** | Cancellation token on the `IAsyncOperation` | `GCancellable` passed to evaluation call | Track request ID; discard completion callback |
| **User Scripts** | `AddScriptToExecuteOnDocumentCreatedAsync` | `WebKitUserContentManager.add_script` with `WebKitUserScriptInjectionTime` | `WKUserScript` with `WKUserScriptInjectionTimeAtDocumentStart` / `End` |
| **Host Message Handler** | `AddWebMessageReceivedFilter` / `WebMessageReceived` | `webkit_user_content_manager_register_script_message_handler` | `[userContentController addScriptMessageHandler:contentWorld:name:]` |
| **Origin Verification** | `args.Source()` verified against allowlist | `webkit_javascript_result_get_global_context` origin check | `WKScriptMessage.frameInfo.securityOrigin` checked |
| **Local Content** | `SetVirtualHostNameToFolderMapping` | `webkit_web_context_register_uri_scheme` or `WebKitURISchemeRequest` | `WKURLSchemeHandler` (`webView:startURLSchemeTask:`) |
| **Streaming Response** | Managed via COM `IStream` | GIO `GInputStream` passed to `webkit_uri_scheme_request_finish` | `[urlSchemeTask didReceiveData:]` chunks |

---

## 9. Conformance test scenarios (W6-001 through W8-015)

Every implementation of WebViewBackend must pass this deterministic scenario suite:

### Group W6: Asynchronous Script Execution
- **W6-001 (Basic evaluation):** Evaluate `"1 + 1"`, receive `Ok(Value::Number(2))`.
- **W6-002 (Object serialization):** Evaluate `"({ name: 'gui', version: 1 })"`, receive valid JSON map.
- **W6-003 (Syntax error):** Evaluate `"function { invalid"`, receive `Err(ScriptError::SyntaxError)`.
- **W6-004 (Runtime exception):** Evaluate `"throw new Error('boom')"`, receive `Err(ScriptError::EvaluationException)`.
- **W6-005 (Timeout enforcement):** Evaluate an infinite loop `"while(true){}"` with `timeout_ms: 100`, receive `Err(ScriptError::Timeout)`.
- **W6-006 (Explicit cancellation):** Call `webview_cancel_script` immediately after execution; receive `Err(ScriptError::Cancelled)`.
- **W6-007 (Payload ceiling):** Evaluate a script producing a 2 MiB string with `max_result_bytes: 1 MiB`, receive `Err(ScriptError::ResultTooLarge)`.
- **W6-008 (Navigation race):** Navigate the webview while a 500 ms script is in flight; receive `Err(ScriptError::ContextDestroyed)`.

### Group W7: Host Messaging and User Scripts
- **W7-001 (Valid message):** Injected page calls `postMessage('api', { action: 'save' })` from authorized origin; host receives `WebViewMessageReceived`.
- **W7-002 (Unauthorized origin rejection):** Message sent from `https://malicious.com` to a handler allowlisted only for `https://trusted.com`; dropped with `UnauthorizedOrigin` security violation.
- **W7-003 (Payload limit exceeded):** Message payload exceeds `max_payload_bytes`; dropped with `PayloadLimitExceeded`.
- **W7-004 (User script DocumentStart):** User script defining global variable injected at `DocumentStart`; page script successfully reads variable.
- **W7-005 (User script removal):** User script removed; subsequent page navigation does not have variable defined.
- **W7-006 (Origin-filtered user script):** Script set to match `https://app.internal`; does not inject when page navigates to `https://public.com`.

### Group W8: Local Content Routing and Abuse Testing
- **W8-001 (Basic local asset fetch):** Fetch `app://local/index.html`; returns 200 OK with correct HTML content and `text/html` MIME.
- **W8-002 (Path traversal rejection):** Request `app://local/../../etc/passwd` or `app://local/..%2f..%2fprivate.txt`; returns 403 Forbidden with `EscapedBaseDirectory` error.
- **W8-003 (Null byte rejection):** Request `app://local/index.html%00.png`; immediately returns 403 Forbidden.
- **W8-004 (MIME mapping):** Fetch `.css`, `.js`, `.png`, `.svg`; verifies appropriate Content-Type headers are returned.
- **W8-005 (Missing file 404):** Request non-existent asset; returns 404 Not Found.
- **W8-006 (Directory index resolution):** Request `app://local/docs/` with default document `index.html`; automatically resolves to `docs/index.html`.
- **W8-007 (Streaming asset):** Large video/asset served via `LocalResponseBody::Stream` streams in sequential chunks without loading entire file into RAM.

---

## 10. Migration, documentation, and GA gate criteria

1. **Migration from wxWebView:**
   - Applications migrating from wxWidgets' synchronous `RunScript` must be refactored to use the
     asynchronous `webview_execute_script` and handle `UiEvent::WebViewScriptEvaluated`.
   - The migration guide must explicitly detail how to convert blocking UI code into state-driven
     event handling.
2. **Documentation requirements:**
   - A dedicated security chapter in *The Native Contract* detailing the threat model, origin allowlisting,
     and safe local asset hosting.
   - Comprehensive examples: an offline markdown documentation viewer using local virtual host mapping
     and a bidirectional graphing bridge.
3. **GA gate criteria:**
   - Zero critical trust-boundary violations in the conformance test suite.
   - Verification of path traversal defenses on Windows, Linux, and macOS.
   - Fuzz testing of the message deserializer and custom scheme parser passing 1,000,000 iterations without panic.
