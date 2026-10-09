# Decision Contract: ADV-002 Advanced-Control Architecture RFC and Hosting Contract

- **ID:** B-069 / ADV-002
- **Status:** Normative Contract
- **Date:** 2026-10-01
- **Lane:** L3 adv-002-advanced-control-architecture
- **Scope:** `crates/{native-gui-gtk,native-gui-win32,native-gui-cocoa,native-gui-mock}/src/`, `crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `Cargo.toml`

---

## 1. Context and Problem Statement

The five-year advanced controls roadmap (`docs/roadmaps/advanced-controls-five-year-plan.md`) outlines the introduction of three heavy native components:
1. `PropertyGrid` (hierarchical typed property inspection, inline editors, validation).
2. `StyledText` (source code editing, syntax highlighting, margin markers, folding).
3. `WebView` (embedded web content, bidirectional JavaScript bridge, isolated profiles).

Directly burdening the core `Backend` trait with these specialized subsystems would:
- Dramatically inflate compilation times and binary sizes for basic utilities.
- Violate the lightweight zero-overhead guarantee of `native-gui` on minimal targets.
- Entangle system dependencies (e.g. Scintilla C++ sources, WebKitGTK / WebView2 COM runtimes) with standard widget compilation.

This contract defines the normative architectural framework for advanced controls: feature-gated backend extension traits, typed `Ui` facades, dynamic capability querying, asynchronous correlation via `OperationId`, default-deny security via `DecisionToken`, batching/coalescing scopes, and explicitly non-portable platform escape hatches.

---

## 2. Extension Trait Architecture and Seam Design

### 2.1 The Minimal Base Seam

The foundational `Backend` trait remains stable, augmented only by a generic hosting hook:
```rust
pub trait Backend {
    // Existing core methods...
    
    /// Seam for hosting complex external or native-embedded controls.
    fn host_advanced_control(&mut self, spec: &WidgetSpec) -> GuiResult<WidgetId> {
        Err(GuiError::UnsupportedWidget(spec.kind.to_string()))
    }
}
```

### 2.2 Feature-Gated Backend Extension Traits

Each advanced control family defines an independent extension trait gated behind its respective Cargo feature:

```rust
#[cfg(feature = "property-grid")]
pub trait PropertyGridBackend: Backend {
    fn pg_set_model(&mut self, id: WidgetId, model: &PropertyModel) -> GuiResult<()>;
    fn pg_commit_change(&mut self, id: WidgetId, token: ChangeToken) -> GuiResult<()>;
    fn pg_deny_change(&mut self, id: WidgetId, token: ChangeToken, reason: DenialReason) -> GuiResult<()>;
}

#[cfg(feature = "styled-text")]
pub trait StyledTextBackend: Backend {
    fn st_set_text(&mut self, id: WidgetId, text: &str) -> GuiResult<()>;
    fn st_set_style_definitions(&mut self, id: WidgetId, styles: &[StyleDefinition]) -> GuiResult<()>;
    fn st_add_marker(&mut self, id: WidgetId, line: usize, marker: MarkerId) -> GuiResult<()>;
}

#[cfg(feature = "webview")]
pub trait WebViewBackend: Backend {
    fn wv_navigate(&mut self, id: WidgetId, url: &str) -> GuiResult<OperationId>;
    fn wv_evaluate_script(&mut self, id: WidgetId, script: &str, op: OperationId) -> GuiResult<()>;
    fn wv_submit_decision(&mut self, token: DecisionToken, allow: bool) -> GuiResult<()>;
}
```

---

## 3. Typed `Ui` Facades and Ergonomics

Application developers interact with advanced controls through ergonomic, typed facades on `Ui<B>`:

```rust
impl<B: Backend> Ui<B> {
    #[cfg(feature = "property-grid")]
    pub fn property_grid(&mut self, id: WidgetId) -> GuiResult<PropertyGridHandle<'_, B>> {
        self.validate_widget_kind(id, WidgetKind::PropertyGrid)?;
        Ok(PropertyGridHandle::new(self, id))
    }
    
    #[cfg(feature = "styled-text")]
    pub fn styled_text(&mut self, id: WidgetId) -> GuiResult<StyledTextHandle<'_, B>> {
        self.validate_widget_kind(id, WidgetKind::StyledText)?;
        Ok(StyledTextHandle::new(self, id))
    }
    
    #[cfg(feature = "webview")]
    pub fn web_view(&mut self, id: WidgetId) -> GuiResult<WebViewHandle<'_, B>> {
        self.validate_widget_kind(id, WidgetKind::WebView)?;
        Ok(WebViewHandle::new(self, id))
    }
}
```
If the backend does not implement the required extension trait, compilation fails cleanly; if a widget ID has the wrong kind, it returns `GuiError::UnsupportedWidget`.

---

## 4. Runtime `BackendCapabilities` and Engine Versioning

To permit dynamic feature negotiation without crashing or guessing:
```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackendCapabilities {
    pub backend_name: String,
    pub engine_name: String,
    pub engine_version: (u32, u32, u32),
    pub supported_features: HashSet<String>,
}

pub trait CapabilityProvider {
    fn query_capabilities(&self) -> BackendCapabilities;
}
```
Example capabilities: `"property_grid_virtualization"`, `"styled_text_multicursor"`, `"webview_isolated_profiles"`.

---

## 5. Asynchronous Correlation via `OperationId`

Operations that cannot complete synchronously (e.g., asynchronous script evaluation, page navigation, large document disk loading) mint a 64-bit monotonic `OperationId`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OperationId(pub u64);

impl OperationId {
    pub fn next() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        OperationId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}
```

Completion events carry this ID:
```rust
UiEvent::AsyncOperationCompleted {
    operation_id: OperationId,
    status: OperationStatus, // Success, Cancelled, TimedOut, Errored
    payload: Option<String>,
}
```

---

## 6. Security Policy and `DecisionToken` Default-Deny Protocol

Advanced controls handle untrusted content and security-critical decisions (navigation, certificate errors, geolocation requests, file downloads).

### 6.1 The Default-Deny Protocol

When a sensitive event occurs, the backend issues an event carrying a single-use `DecisionToken`:

```rust
pub struct DecisionToken {
    id: u64,
    consumed: AtomicBool,
}

impl Drop for DecisionToken {
    fn drop(&mut self) {
        if !self.consumed.load(Ordering::SeqCst) {
            // Automatic default-deny if developer ignores or drops the token
            self.respond(PolicyDecision::Deny);
        }
    }
}
```

Developers must explicitly invoke `token.allow()` or `token.deny()`. Dropping the token without an explicit decision defaults to **Deny**, preventing security oversights.

---

## 7. Bulk Batching and Event Coalescing Scopes

Mutating hundreds of properties or text spans sequentially triggers layout thrashing and event floods. The `BatchScope` API freezes visual updates until disposal:

```rust
pub struct BatchScope<'a, B: Backend> {
    ui: &'a mut Ui<B>,
    widget_id: WidgetId,
}

impl<'a, B: Backend> BatchScope<'a, B> {
    pub fn new(ui: &'a mut Ui<B>, widget_id: WidgetId) -> Self {
        ui.backend.freeze_updates(widget_id);
        BatchScope { ui, widget_id }
    }
}

impl<'a, B: Backend> Drop for BatchScope<'a, B> {
    fn drop(&mut self) {
        self.ui.backend.thaw_updates(self.widget_id);
        self.ui.backend.coalesce_events(self.widget_id);
    }
}
```

---

## 8. Thread Ownership, Lifecycle, & Reentrancy Isolation

1. **Main Thread Affinity**: All native UI controls (Scintilla, WebView2, WebKitGTK, WKWebView) must be constructed, operated, and destroyed exclusively on the OS main thread.
2. **Reentrancy Protection**: Event callbacks dispatched into user code must not allow recursive backend calls that corrupt internal control states. The facade acquires a non-reentrant lock during event dispatch.
3. **Graceful Teardown**: Calling `Ui::remove` on an advanced control cancels all pending `OperationId`s, invalidates outstanding `DecisionToken`s, and releases native child HWNDs/GtkWidgets/NSViews cleanly.

---

## 9. Explicitly Non-Portable Native Extension Traits

For specialized enterprise applications requiring direct native handle access, unsafe platform extension traits are provided under explicit target cfgs:

```rust
#[cfg(all(target_os = "windows", feature = "windows-backend"))]
pub trait Win32AdvancedControlExt {
    unsafe fn get_native_hwnd(&self, id: WidgetId) -> Option<windows::Win32::Foundation::HWND>;
}

#[cfg(all(target_os = "linux", feature = "gtk-backend"))]
pub trait GtkAdvancedControlExt {
    unsafe fn get_native_widget(&self, id: WidgetId) -> Option<*mut gtk::ffi::GtkWidget>;
}

#[cfg(all(target_os = "macos", feature = "cocoa-backend"))]
pub trait CocoaAdvancedControlExt {
    unsafe fn get_native_view(&self, id: WidgetId) -> Option<*mut objc::runtime::Object>;
}
```
These methods are clearly labeled `unsafe` and isolate non-portable code from standard application logic.

---

## 10. Normative Conformance Test Scenarios

| Scenario ID | Test Case | Target Assertion |
|---|---|---|
| `ADV-ARC-001` | Base Seam Default Refusal | Call `host_advanced_control` on mock backend without features; returns `UnsupportedWidget`. |
| `ADV-ARC-002` | Typed Facade Kind Guard | Call `ui.property_grid(button_id)`; assert returns `Err(UnsupportedWidget)`. |
| `ADV-ARC-003` | Backend Capability Query | Query `query_capabilities()`; verify valid engine name and non-empty features. |
| `ADV-ARC-004` | Monotonic OperationId Minting | Mint 10 `OperationId`s; assert strictly increasing monotonic values. |
| `ADV-ARC-005` | Async Correlation Delivery | Initiate async script; assert completion event matches minted `OperationId`. |
| `ADV-ARC-006` | DecisionToken Default-Deny | Drop `DecisionToken` without response; verify backend registers policy Deny. |
| `ADV-ARC-007` | DecisionToken Explicit Allow | Call `token.allow()`; verify backend registers policy Allow. |
| `ADV-ARC-008` | Double Decision Rejection | Call `token.allow()` then `token.deny()`; assert second call returns error or no-op. |
| `ADV-ARC-009` | BatchScope Redraw Suppression | Within `BatchScope`, perform 50 edits; verify redraw count is exactly 1 upon thaw. |
| `ADV-ARC-010` | Event Coalescing Invariant | Perform 10 value mutations in batch; verify only the final `Changed` event emits. |
| `ADV-ARC-011` | Lifecycle Removal Cleanup | Remove active WebView; assert all pending async operations cancel. |
| `ADV-ARC-012` | Main-Thread Enforcement | Attempt advanced control call from background worker; assert returns `ThreadError`. |
| `ADV-ARC-013` | Reentrancy Rejection | Invoke setter inside that widget's mutation event handler; verify rejected cleanly. |
| `ADV-ARC-014` | Non-Portable Ext Trait HWND | On Windows, query `get_native_hwnd`; assert returns valid handle. |
| `ADV-ARC-015` | Mock Provider State Parity | Execute full lifecycle on `MockBackend`; verify 100% deterministic test replay. |
