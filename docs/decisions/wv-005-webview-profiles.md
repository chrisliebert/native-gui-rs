# WV-005 decision: WebView profiles and browser operations (W9-W11)

- **Backlog row:** B-089 (WV-005), lane L11 of the 2026-09-28 concurrent backlog wave.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  defines the normative interface, profile isolation model, browsing-data lifecycle, developer
  controls, accelerator suppression, and print/PDF export capabilities for WebView portable
  manifest groups W9, W10, and W11.
- **Sources read:**
  - `docs/roadmaps/advanced-controls-five-year-plan.md` (Bet 4, capability manifests W9, W10, W11).
  - `docs/decisions/wv-002-webview-lifecycle.md` (WV-002: W1-W2 lifecycle, capabilities, navigation, content).
  - `docs/decisions/wv-003-webview-policy.md` (WV-003: W3-W5 policy, errors, history, page interaction, DecisionToken).
  - `docs/decisions/wv-004-webview-script-bridge.md` (WV-004: W6-W8 script bridge, host messaging, local content).
  - `docs/spikes/wv-001-webview-entry-gate-spike.md` (WV-001: threat model T5 profiles and storage, T6 permissions, T10 supply chain).
  - `docs/spikes/advanced-control-architecture-rfc.md` (ADV-002: `OperationId`, `WebViewBackend`, default-deny semantics).
  - `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/error.rs`, `crates/native-gui-mock/src/lib.rs`.
  - `docs/backlog.md` (B-084 epic, B-085 through B-090).

---

## 1. Problem statement and context

Embedded web views cannot be treated as a single monolith of shared browser state. Applications
embedding web content have diverse, often conflicting isolation requirements:
1. **OAuth and Authentication:** An embedded SSO flow must run in an isolated or ephemeral session
   so that session tokens do not bleed into untrusted web browsing or leave lingering cookies on disk.
2. **Multi-Tenant or Multi-Account Workspaces:** Distinct documents, projects, or user accounts
   require separate cache, cookie, local storage, and IndexedDB partitions.
3. **Host Application Keyboard Integration:** Default browser accelerator keys (e.g. `F5` for reload,
   `Ctrl+F` for browser search, `Ctrl+P` for browser print) routinely conflict with native host
   application menus, shortcuts, and command palettes.
4. **Developer Tools and Diagnostics:** Engineering builds need access to web inspectors and console
   diagnostics, while production release builds must lock down DevTools to prevent tampering or
   reverse engineering.
5. **Document Rendering and Export:** Many business applications render reports in HTML/CSS and
   require pixel-accurate, non-interactive PDF export or OS-native print dialogs.

In `docs/roadmaps/advanced-controls-five-year-plan.md`, manifest groups W9, W10, and W11 govern these
areas:
- **W9 (Security and profiles):** Ephemeral and persistent profile management, explicit data directories,
  user agent customization, proxy configuration, cookie/cache/storage management, and browsing data
  clearing.
- **W10 (Developer and browser controls):** DevTools capability, browser accelerator overrides, editable
  page mode, undo/redo commands, and runtime diagnostics.
- **W11 (Print and PDF):** Native print UI invocation and asynchronous, headless PDF export with
  configurable page geometry and background printing.

This document resolves: **How does native-gui model web profiles, storage isolation, accelerator
coexistence, and document export across WebView2, WebKitGTK 6, and WKWebView without leaking engine-specific
storage paths, crashing during data clearance, or breaking native host keyboard shortcuts?**

---

## 2. Codebase audit and architectural foundations

This contract builds upon:
1. **`Ui::app_data_dir()` (B-019):** Applications have an official per-platform app data directory
   (`%APPDATA%`, `XDG_DATA_HOME`, `~/Library/Application Support`). Persistent profiles must default
   to isolated subdirectories within this path and never write to the current working directory.
2. **`OperationId` Correlation (ADV-002, WV-002, WV-004):** Long-running operations like clearing
   browsing data or generating PDF documents operate asynchronously and return completion events
   correlated by monotonic `OperationId`.
3. **Explicit Capability Reporting (WV-002, WV-003):** Where engines diverge (e.g., dynamic proxy
   switching or editable document mode), the behavior is guarded by boolean flags in
   `WebViewCapabilities` rather than silent no-ops.
4. **Strict Ephemeral-by-Default Invariant (WV-001 T5):** Unless an application explicitly specifies
   a persistent profile with a dedicated data directory, webview instances initialize with an
   **ephemeral in-memory profile**. No cookies, cache, or credentials persist to disk upon destruction.

---

## 3. Profiles and storage isolation contract (W9)

### 3.1 Profile configuration and types

A profile governs all persistent and network state for one or more webview instances.

```rust
/// Specification of storage and networking state partition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProfileConfig {
    /// In-memory profile. All cookies, disk caches, and web storage are destroyed when
    /// the last webview referencing this profile is closed.
    Ephemeral,
    /// Persistent profile storing state in a designated local directory.
    Persistent {
        /// Unique identifier for the profile (e.g. "workspace-a", "user-default").
        name: String,
        /// Custom storage directory. If `None`, defaults to `<app_data_dir>/web_profiles/<name>`.
        custom_data_dir: Option<std::path::PathBuf>,
    },
}

impl Default for ProfileConfig {
    fn default() -> Self {
        ProfileConfig::Ephemeral
    }
}

/// Advanced networking and identity parameters configured at profile creation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileOptions {
    pub storage: ProfileConfig,
    /// Custom User-Agent string. If `None`, uses system engine default.
    pub user_agent: Option<String>,
    /// Optional append suffix to system default User-Agent.
    pub user_agent_suffix: Option<String>,
    /// Proxy configuration for network requests.
    pub proxy: ProxyConfig,
    /// Whether third-party cookies are blocked (default: true).
    pub block_third_party_cookies: bool,
}

impl Default for ProfileOptions {
    fn default() -> Self {
        Self {
            storage: ProfileConfig::Ephemeral,
            user_agent: None,
            user_agent_suffix: None,
            proxy: ProxyConfig::Direct,
            block_third_party_cookies: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProxyConfig {
    Direct,
    SystemDefault,
    Http { host: String, port: u16 },
    Socks5 { host: String, port: u16 },
}
```

### 3.2 Browsing data clearing

Applications need to clear specific categories of cached data (e.g. when logging out or clearing
history). Data clearing operates asynchronously:

```rust
bitflags::bitflags! {
    /// Granular categories of browser data to purge.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BrowsingDataKinds: u32 {
        const COOKIES         = 1 << 0;
        const DISK_CACHE      = 1 << 1;
        const MEMORY_CACHE    = 1 << 2;
        const LOCAL_STORAGE   = 1 << 3;
        const INDEXED_DB      = 1 << 4;
        const SERVICE_WORKERS = 1 << 5;
        const ALL             = 0xFFFFFFFF;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeRange {
    AllTime,
    LastHour,
    LastDay,
    LastWeek,
    Since(std::time::SystemTime),
}
```

Methods on `Ui`:
```rust
#[cfg(feature = "webview")]
impl<B: Backend + WebViewBackend> Ui<B> {
    /// Asynchronously purge browsing data for the webview's associated profile.
    pub fn webview_clear_browsing_data(
        &mut self,
        host: WidgetId,
        kinds: BrowsingDataKinds,
        time_range: TimeRange,
    ) -> GuiResult<OperationId>;
}
```

Event emitted upon completion:
```rust
pub enum UiEvent {
    // ...
    #[cfg(feature = "webview")]
    WebViewBrowsingDataCleared {
        widget_id: WidgetId,
        operation_id: OperationId,
        result: Result<(), WebViewError>,
    },
}
```

---

## 4. Developer tools, accelerators, and editing controls (W10)

### 4.1 DevTools and debugging capability

Access to the native engine's developer inspection tools is capability-gated:

```rust
impl<B: Backend + WebViewBackend> Ui<B> {
    /// Enable or disable developer tools (inspector, console, network panel).
    ///
    /// Returns `Err(GuiError::UnsupportedCapability("webview_devtools"))` if unsupported.
    pub fn webview_set_devtools_enabled(
        &mut self,
        host: WidgetId,
        enabled: bool,
    ) -> GuiResult<()>;

    /// Programmatically open the developer tools window or side panel.
    pub fn webview_open_devtools(&mut self, host: WidgetId) -> GuiResult<()>;

    /// Programmatically close the developer tools window or side panel.
    pub fn webview_close_devtools(&mut self, host: WidgetId) -> GuiResult<()>;
}
```

### 4.2 Browser accelerator overrides

By default, web browser engines capture key combinations like `Ctrl+N` (new window), `Ctrl+P` (print),
`Ctrl+O` (open), `Ctrl+F` (find), `F5` / `Ctrl+R` (reload), and `F11` (fullscreen). In a native host
application, these shortcuts are usually reserved for native commands.

The library provides fine-grained control over browser accelerators:

```rust
bitflags::bitflags! {
    /// Browser accelerator categories that can be disabled.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BrowserAccelerators: u32 {
        const NAVIGATION  = 1 << 0; // F5, Ctrl+R, Alt+Left, Alt+Right, Backspace
        const FIND        = 1 << 1; // Ctrl+F, F3
        const PRINT       = 1 << 2; // Ctrl+P
        const SAVE        = 1 << 3; // Ctrl+S
        const ZOOM        = 1 << 4; // Ctrl+Plus, Ctrl+Minus, Ctrl+0
        const DEVTOOLS    = 1 << 5; // F12, Ctrl+Shift+I
        const ALL         = 0xFFFFFFFF;
    }
}

impl<B: Backend + WebViewBackend> Ui<B> {
    /// Configure which browser default keyboard accelerators are suppressed,
    /// allowing them to pass through to the host application's menu/accelerator table.
    pub fn webview_set_suppressed_accelerators(
        &mut self,
        host: WidgetId,
        suppressed: BrowserAccelerators,
    ) -> GuiResult<()>;
}
```

When an accelerator is suppressed, pressing the key combination inside the webview does not trigger
the engine's internal action; instead, the keystroke bubbles to the parent window and triggers the
standard native `UiEvent::KeyPressed` or menu command.

### 4.3 Content editing and undo/redo

For rich document editing scenarios, the webview provides direct hooks into DOM editing states:

```rust
impl<B: Backend + WebViewBackend> Ui<B> {
    /// Put the entire loaded document into design/content-editable mode.
    pub fn webview_set_editable(&mut self, host: WidgetId, editable: bool) -> GuiResult<()>;

    /// Execute standard document undo command.
    pub fn webview_undo(&mut self, host: WidgetId) -> GuiResult<()>;

    /// Execute standard document redo command.
    pub fn webview_redo(&mut self, host: WidgetId) -> GuiResult<()>;
}
```

---

## 5. Print and PDF export contract (W11)

### 5.1 Native print UI

Invoking print initiates the platform-native print dialog:

```rust
impl<B: Backend + WebViewBackend> Ui<B> {
    /// Present the system native print dialog for the current page.
    pub fn webview_show_print_dialog(&mut self, host: WidgetId) -> GuiResult<()>;
}
```

### 5.2 Headless PDF export

For report generation, documentation export, and archiving, native web engines support direct
asynchronous rendering to PDF:

```rust
#[derive(Debug, Clone, PartialEq)]
pub struct PdfExportOptions {
    /// Page width in millimeters (default: 210.0 mm - A4 width).
    pub page_width_mm: f64,
    /// Page height in millimeters (default: 297.0 mm - A4 height).
    pub page_height_mm: f64,
    /// Margins in millimeters: (top, right, bottom, left). Default: 10.0 mm all sides.
    pub margins_mm: (f64, f64, f64, f64),
    /// Page orientation.
    pub landscape: bool,
    /// Whether to print CSS background colors and images (default: true).
    pub print_backgrounds: bool,
    /// Scale factor of the page content (default: 1.0, range: 0.1 to 2.0).
    pub scale: f64,
}

impl Default for PdfExportOptions {
    fn default() -> Self {
        Self {
            page_width_mm: 210.0,
            page_height_mm: 297.0,
            margins_mm: (10.0, 10.0, 10.0, 10.0),
            landscape: false,
            print_backgrounds: true,
            scale: 1.0,
        }
    }
}

impl<B: Backend + WebViewBackend> Ui<B> {
    /// Asynchronously export the current page to a PDF file at `output_path`.
    ///
    /// Returns the allocated `OperationId`. Completion is signaled by `UiEvent::WebViewPdfExported`.
    pub fn webview_export_pdf(
        &mut self,
        host: WidgetId,
        output_path: std::path::PathBuf,
        options: PdfExportOptions,
    ) -> GuiResult<OperationId>;
}
```

Completion event:
```rust
pub enum UiEvent {
    // ...
    #[cfg(feature = "webview")]
    WebViewPdfExported {
        widget_id: WidgetId,
        operation_id: OperationId,
        output_path: std::path::PathBuf,
        result: Result<(), WebViewError>,
    },
}
```

---

## 6. Capability discovery additions

To accommodate differences across OS engine versions, `WebViewCapabilities` is expanded:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebViewCapabilities {
    // W1-W5 fields ...
    pub can_navigate: bool,
    pub can_manage_history: bool,
    pub can_zoom: bool,
    
    // W9-W11 additions:
    /// Supports distinct ephemeral and persistent profile partitions.
    pub supports_profiles: bool,
    /// Supports programmatic purging of specific browsing data categories.
    pub supports_browsing_data_clear: bool,
    /// Supports opening and inspecting via DevTools.
    pub supports_devtools: bool,
    /// Supports suppression of built-in browser keyboard shortcuts.
    pub supports_accelerator_suppression: bool,
    /// Supports document-wide editable mode.
    pub supports_editable_mode: bool,
    /// Supports native print UI dialog.
    pub supports_print_dialog: bool,
    /// Supports headless asynchronous PDF export.
    pub supports_pdf_export: bool,
}
```

---

## 7. Mock provider reference behavior and test oracle

In headless CI testing, `MockBackend` simulates all profile, accelerator, and print/PDF behaviors:

1. **Profile Isolation Oracle:**
   - Mock tracks active profiles by identifier.
   - If two webviews are launched with the same persistent profile name, they share mock storage.
   - If a webview has an ephemeral profile, its storage map is immediately dropped on `destroy_webview`.
2. **Browsing Data Clearing Oracle:**
   - Calling `webview_clear_browsing_data` clears keys from Mock's internal storage map matching the
     bitmask and immediately posts `UiEvent::WebViewBrowsingDataCleared { result: Ok(()) }`.
3. **Accelerator Suppression Oracle:**
   - Keystrokes sent to the mock webview inspect the `suppressed_accelerators` mask. If matched, Mock
     converts them into `UiEvent::KeyPressed` targeting the parent container instead of internal actions.
4. **PDF Export Oracle:**
   - `webview_export_pdf` validates the `output_path` directory, writes a deterministic mock PDF header
     `%PDF-1.4\n%native-gui mock pdf\n%%EOF`, and posts `UiEvent::WebViewPdfExported`.

---

## 8. Platform provider mapping

| Portable Operation | Windows (WebView2) | Linux (WebKitGTK 6) | macOS (WKWebView) |
|---|---|---|---|
| **Ephemeral Profile** | `CreateCoreWebView2EnvironmentWithOptions` with in-memory profile or `CoreWebView2Profile.IsGeneralAutofillEnabled` disabled | `WebKitNetworkSession::new_ephemeral()` | `WKWebsiteDataStore.nonPersistentDataStore()` |
| **Persistent Profile** | Custom `userDataFolder` passed to environment creation, or multiple profiles on `CoreWebView2Environment.CreateWebResourceResponse` | `WebKitNetworkSession::new(data_dir, cache_dir)` | `WKWebsiteDataStore` with custom persistent data records |
| **Clear Browsing Data** | `CoreWebView2Profile.ClearBrowsingDataAsync(kinds, startTime, endTime)` | `webkit_network_session_clear_website_data(session, types, timespan)` | `WKWebsiteDataStore.removeDataOfTypes:modifiedSince:completionHandler:` |
| **DevTools** | `CoreWebView2Settings.AreDevToolsEnabled`, `OpenDevToolsWindow` | `WebKitSettings.enable_developer_extras`, `webkit_web_inspector_show` | `_developerExtrasEnabled`, `WKPreferences.developerExtrasEnabled` |
| **Suppress Accelerators** | `CoreWebView2.AcceleratorKeyPressed` event handling with `Handled = true` | GTK `EventControllerKey` with `connect_key_pressed` returning `glib::Propagation::Stop` | Custom `NSView` subclass `performKeyEquivalent:` interception |
| **Print Dialog** | `CoreWebView2.ShowPrintUI` | `WebKitPrintOperation.run_dialog` | `[webView.mainFrame.frameView printOperationWithPrintInfo:]` |
| **PDF Export** | `CoreWebView2.PrintToPdfAsync(path, printSettings)` | `WebKitPrintOperation` with `run` targeting a PDF file output | `[webView createPDFWithConfiguration:completionHandler:]` |

---

## 9. Conformance test scenarios (W9-001 through W11-015)

### Group W9: Profiles and Storage Isolation
- **W9-001 (Ephemeral isolation):** Launch webview A with Ephemeral profile; store a test cookie; destroy webview A; launch webview B with Ephemeral profile; verify cookie is absent.
- **W9-002 (Persistent profile sharing):** Launch webviews A and B with persistent profile `"shared-work"`; store cookie in A; verify cookie is accessible in B.
- **W9-003 (Custom storage directory):** Initialize persistent profile with explicit path; verify SQLite databases / cache files are created only inside that directory.
- **W9-004 (Clear cookies):** Call `clear_browsing_data` with `BrowsingDataKinds::COOKIES`; verify cookies are purged while local storage persists.
- **W9-005 (Time-bounded clearance):** Purge data for `TimeRange::LastHour`; older data remains intact.
- **W9-006 (Custom user agent):** Configure custom user agent; verify `navigator.userAgent` matches requested string exactly.

### Group W10: Developer and Editing Controls
- **W10-001 (DevTools disabled):** Set `devtools_enabled: false`; verify `open_devtools` returns `Err(GuiError::UnsupportedCapability)`.
- **W10-002 (DevTools toggle):** Enable devtools; programmatically open and close inspector.
- **W10-003 (Accelerator suppression):** Suppress `NAVIGATION`; press `F5`; verify page does not reload and `UiEvent::KeyPressed` is received by the host application.
- **W10-004 (Editable mode):** Enable editable mode; type character; verify DOM content updates.
- **W10-005 (Undo/Redo command):** Modify text in editable mode; call `webview_undo()`; verify text reverts.

### Group W11: Print and PDF Export
- **W11-001 (Print dialog invocation):** Invoke `webview_show_print_dialog()`; verify platform print operation is dispatched.
- **W11-002 (Headless PDF export):** Export simple document to `test.pdf` with default options; verify file exists and contains valid PDF magic header.
- **W11-003 (PDF geometry options):** Export with landscape orientation and custom page dimensions; verify PDF output reflects requested geometry.
- **W11-004 (PDF write to invalid path):** Export to read-only directory or invalid path; receive `WebViewPdfExported` with `Result::Err(WebViewError::Io)`.
- **W11-005 (Async PDF non-blocking):** Verify host UI event loop remains responsive while 50-page PDF document is being rendered.

---

## 10. Migration, documentation, and GA gate criteria

1. **Migration from wxWebView:**
   - wxWidgets has limited profile support (`wxWebView` shares engine-global cookie/cache state).
     Migration guidance must highlight how native-gui provides true ephemeral and partitioned
     storage to enhance security.
   - Applications relying on wxWidgets' implicit print features can map directly to `webview_show_print_dialog`
     or upgrade to `webview_export_pdf`.
2. **Documentation requirements:**
   - Dedicated chapter section on session management, handling multi-user workspaces, and GDPR/privacy
     compliance using `clear_browsing_data`.
   - Complete architectural recipe demonstrating how to embed an HTML report generator and export it
     to PDF in background worker threads without showing a visible browser window.
3. **GA gate criteria:**
   - Ephemeral profile cleanup must be verified leak-free (no residual files in temporary directories).
   - Multi-profile concurrency stress tests (10 concurrent webview instances with independent profiles)
     must run without database locking conflicts or storage corruption.
