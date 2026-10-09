# CAP-017 contract: rich clipboard and MIME exchange

- **Backlog row:** B-170 (CAP-017), lane L13 (cap-contracts-b) of the 2026-09-28 wave-16 dispatch.
- **Status:** **design contract landed 2026-09-28 — implementation NOT started.** This document
  specifies the architectural and runtime contract for rich multi-format clipboard data exchange,
  MIME type mapping across native operating systems, delayed rendering (lazy clipboard promises),
  and clipboard change notifications. Filed under `docs/decisions/` per the wave-16 L13 lane scope.
  No API named here exists in `src/` yet unless section 2 explicitly records it as existing.
- **Sources read:** `crates/native-gui-core/src/ui.rs` (`set_clipboard_text`, `clipboard_text`, `Backend` trait line 489),
  `crates/native-gui-win32/src/lib.rs`, `crates/native-gui-gtk/src/lib.rs`, `crates/native-gui-cocoa/src/lib.rs`,
  `crates/native-gui-mock/src/lib.rs`, `docs/audits/wxwidgets-sample-audit.md` (`dnd` clipboard section),
  `docs/decisions/cap-009-drag-mime-preview-contract.md` (MIME payload and drop alignment),
  `docs/decisions/cap-016-multi-monitor-dpi-contract.md` (sibling contract format).

---

## 1. Problem statement

Modern desktop applications require exchanging complex, structured, and rich data via the system
clipboard. Examples include rich formatted text (HTML / RTF from text editors), raster images
(screenshots, diagrams, photo crops), and application-specific structured data (CAD models,
WYSIWYG layout nodes, spreadsheet cell matrices).

Today, `native-gui` provides only a minimal, text-only clipboard API:
- `Backend::set_clipboard_text(&str)`
- `Backend::clipboard_text() -> Option<String>`

This model exhibits four severe limitations:

1. **Format poverty (no rich text or media).** Text formatting is destroyed when copying from
   editors (e.g., StyledText or WYSIWYG notes) into external apps, and raster graphics cannot be
   copied to or pasted from image editors.
2. **No multi-format simultaneous offer.** Well-behaved desktop apps offer multiple representations
   simultaneously (e.g., providing HTML formatted text, plain text fallback, and an RTF version).
   Receiving applications pick the richest format they support.
3. **No delayed rendering (lazy promises).** Generating high-resolution raster images or large
   serialized document trees on every "Copy" action wastes CPU and RAM. Native OS platforms support
   delayed rendering (`WM_RENDERFORMAT` on Win32, `NSPasteboardItemDataProvider` on macOS, and
   `GdkContentProvider` on GTK4), generating bytes only when a target application actually pastes.
4. **No clipboard change observation.** Applications cannot observe clipboard updates to enable or
   disable "Paste" actions dynamically or update toolbars without aggressive, inefficient polling loops.

This contract specifies:
- The portable MIME and rich data model (`ClipboardData`, `ClipboardItem`, `ClipboardCapabilities`).
- Native platform MIME and format mapping tables (Win32, GTK4, Cocoa).
- The delayed rendering provider trait (`ClipboardDataProvider`).
- Dynamic clipboard observation and sequence tracking (`UiEvent::ClipboardChanged`).
- Deterministic multi-format Mock clipboard fixtures for automated testing.

---

## 2. Source audit — what exists today (verified symbols)

| Subsystem / Symbol | Exists Today | File / Location | Notes |
|---|---|---|---|
| `set_clipboard_text` | Yes | `crates/native-gui-core/src/ui.rs:494` | Trait default is no-op; `Ui` maintains in-memory mirror |
| `clipboard_text` | Yes | `crates/native-gui-core/src/ui.rs:500` | Returns `Option<String>`; fall back to `Ui` mirror if `None` |
| Win32 Text Clipboard | Yes | `crates/native-gui-win32/src/lib.rs:1330` | `OpenClipboard`, `EmptyClipboard`, `SetClipboardData(CF_UNICODETEXT)` |
| GTK4 Text Clipboard | Yes | `crates/native-gui-gtk/src/lib.rs:698` | `gdk::Display::default().clipboard()`, `set_text`, `read_text_async` |
| Cocoa Text Clipboard | Basic | `crates/native-gui-cocoa/src/lib.rs` | `NSPasteboard.generalPasteboard`, string write/read |
| Mock Clipboard Mirror | Yes | `crates/native-gui-mock/src/lib.rs:792` | In-memory `String` mirror |

### Existing gaps

1. **No rich format types:** No `ClipboardData` enum or binary payload support (RTF, HTML, PNG, arbitrary MIME).
2. **No format inspection:** No `clipboard_formats() -> Vec<String>` or `has_format(mime: &str)`.
3. **No multi-representation writes:** `set_clipboard_text` writes a single scalar string, overwriting all existing clipboard data.
4. **No delayed rendering:** Large payloads must be materialized immediately into memory.
5. **No change notifications:** No `UiEvent::ClipboardChanged` or sequence tracking mechanism.

---

## 3. Contract vocabulary (proposed)

Shared vocabulary in `src/clipboard.rs` (or re-exported from `crates/native-gui-core/src/lib.rs`):

```rust
/// Queryable clipboard capabilities supported by the active platform backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ClipboardCapabilities {
    /// Backend can write and read HTML formatted text (`text/html`).
    pub html: bool,
    /// Backend can write and read Rich Text Format (`text/rtf`).
    pub rtf: bool,
    /// Backend can write and read PNG image data (`image/png`).
    pub image_png: bool,
    /// Backend can register and exchange custom application MIME types.
    pub custom_mime: bool,
    /// Backend supports delayed rendering (lazy data generation on paste).
    pub delayed_rendering: bool,
    /// Backend reports clipboard changes via `UiEvent::ClipboardChanged`.
    pub change_notifications: bool,
}

/// A discrete payload transferred via the clipboard.
#[derive(Debug, Clone, PartialEq)]
pub enum ClipboardData {
    /// UTF-8 plain text (`text/plain`).
    Text(String),
    /// UTF-8 HTML fragment or document (`text/html`).
    Html(String),
    /// ASCII/UTF-8 Rich Text Format string (`text/rtf`).
    Rtf(String),
    /// Encoded PNG image bytes (`image/png`).
    Png(Vec<u8>),
    /// Arbitrary custom binary or text payload identified by a MIME type.
    Custom {
        mime: String,
        bytes: Vec<u8>,
    },
}

impl ClipboardData {
    /// Reports the standard MIME type string representing this variant.
    pub fn mime_type(&self) -> &str {
        match self {
            Self::Text(_) => "text/plain",
            Self::Html(_) => "text/html",
            Self::Rtf(_) => "text/rtf",
            Self::Png(_) => "image/png",
            Self::Custom { mime, .. } => mime.as_str(),
        }
    }
}

/// A composite clipboard entry offering multiple representations of the same content.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ClipboardItem {
    /// Available representations, typically ordered from richest to most generic.
    pub representations: Vec<ClipboardData>,
}

impl ClipboardItem {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a representation to the item.
    pub fn with_representation(mut self, data: ClipboardData) -> Self {
        self.representations.push(data);
        self
    }

    /// Convenience builder adding plain text.
    pub fn with_text(self, text: impl Into<String>) -> Self {
        self.with_representation(ClipboardData::Text(text.into()))
    }

    /// Convenience builder adding HTML formatted text.
    pub fn with_html(self, html: impl Into<String>) -> Self {
        self.with_representation(ClipboardData::Html(html.into()))
    }
}

/// Trait for deferred, lazy clipboard rendering (delayed rendering).
pub trait ClipboardDataProvider: Send + Sync {
    /// Returns the list of MIME types this provider can produce on demand.
    fn available_formats(&self) -> Vec<String>;

    /// Synthesizes and returns the requested format when requested by a paste consumer.
    fn provide_format(&self, mime: &str) -> GuiResult<ClipboardData>;
}
```

### Event addition

Extend `UiEvent` in `crates/native-gui-core/src/events.rs`:

```rust
pub enum UiEvent {
    // ... existing variants ...
    /// Emitted when another application or process updates the platform clipboard.
    ClipboardChanged {
        /// Monotonic sequence count incremented on each clipboard change.
        sequence: u64,
    },
}
```

### Backend & Ui API extensions

```rust
// In Backend trait (crates/native-gui-core/src/ui.rs):
fn clipboard_capabilities(&self) -> ClipboardCapabilities {
    ClipboardCapabilities::default()
}

fn clipboard_formats(&self) -> GuiResult<Vec<String>> {
    Ok(vec!["text/plain".into()])
}

fn clipboard_has_format(&self, mime: &str) -> GuiResult<bool> {
    Ok(mime == "text/plain")
}

fn clipboard_read(&mut self, mime: &str) -> GuiResult<Option<ClipboardData>> {
    if mime == "text/plain" {
        self.clipboard_text().map(|opt| opt.map(ClipboardData::Text))
    } else {
        Err(GuiError::UnsupportedCapability(format!("clipboard_format_{}", mime)))
    }
}

fn clipboard_write(&mut self, item: &ClipboardItem) -> GuiResult<()> {
    // Default fallback: write the first text representation if available
    for rep in &item.representations {
        if let ClipboardData::Text(ref text) = rep {
            return self.set_clipboard_text(text);
        }
    }
    Ok(())
}

fn clipboard_write_provider(&mut self, provider: Box<dyn ClipboardDataProvider>) -> GuiResult<()> {
    let _ = provider;
    Err(GuiError::UnsupportedCapability("clipboard_delayed_rendering".into()))
}

fn clipboard_clear(&mut self) -> GuiResult<()> {
    self.set_clipboard_text("")
}

fn clipboard_sequence(&self) -> GuiResult<u64> {
    Ok(0)
}
```

### Typed refusal identifiers

| Identifier | Operation Refused |
|---|---|
| `"clipboard_rich_text"` | Reading or writing `text/rtf` on unsupported backends |
| `"clipboard_html"` | Reading or writing `text/html` on unsupported backends |
| `"clipboard_image_png"` | Reading or writing `image/png` on unsupported backends |
| `"clipboard_custom_mime"` | Exchanging custom MIME types on backends without custom format registration |
| `"clipboard_delayed_rendering"` | Providing a `ClipboardDataProvider` on platforms without lazy promise hooks |
| `"clipboard_notifications"` | Subscribing to clipboard change events where unsupported |

---

## 4. Capability specifications

### 4.1 Native platform MIME & format mapping

Native operating systems use different format tokens for clipboard data. The backend translates
standard MIME strings to and from platform format identifiers:

| Standard MIME | Win32 Format Identifier | Linux (GTK4) Format | macOS (Cocoa) NSPasteboardType |
|---|---|---|---|
| `text/plain` | `CF_UNICODETEXT` (13) | `text/plain;charset=utf-8` | `NSPasteboardTypeString` |
| `text/html` | `RegisterClipboardFormatW("HTML Format")` | `text/html` | `NSPasteboardTypeHTML` |
| `text/rtf` | `RegisterClipboardFormatW("Rich Text Format")`| `text/rtf` | `NSPasteboardTypeRTF` |
| `image/png` | `RegisterClipboardFormatW("PNG")` | `image/png` | `NSPasteboardTypePNG` |
| `image/bmp` | `CF_DIBV5` (17) / `CF_DIB` (8) | `image/bmp` | `NSPasteboardTypeTIFF` (converted) |
| Custom MIME | `RegisterClipboardFormatW(mime)` | Raw MIME string | `UTTypeCreatePreferredIdentifierForTag` |

#### Windows CF_HTML compliance rule

Windows requires an explicit 10-line ASCII header preceding HTML content containing byte offsets:
```text
Version:0.9
StartHTML:0000000105
EndHTML:0000000189
StartFragment:0000000141
EndFragment:0000000173
<html><body>
<!--StartFragment--><b>Content</b><!--EndFragment-->
</body></html>
```
The Win32 backend automatically parses incoming `HTML Format` headers to extract the fragment, and
synthesizes valid headers on `clipboard_write`. The application code interacts only with raw UTF-8 HTML.

### 4.2 Multi-representation write semantics

When `Ui::clipboard_write(&ClipboardItem)` is called:
1. The clipboard is opened and emptied (`EmptyClipboard` / `NSPasteboard clearContents`).
2. All representations in `item.representations` are registered.
3. If an item contains `Html` but lacks `Text`, the backend generates a stripped plain-text fallback
   representation so text-only applications (e.g. Notepad, terminals) can paste cleanly.
4. The write operation is atomic: either all representations register or an error is returned without
   leaving the clipboard in a half-corrupted state.

### 4.3 Delayed rendering (lazy promises)

1. **Registration:** `Ui::clipboard_write_provider(provider)` advertises the provider's
   `available_formats()` to the OS without allocating data buffers.
2. **Platform callback dispatch:**
   - **Win32:** The window receives `WM_RENDERFORMAT` with `wParam = format_id`. The backend calls
     `provider.provide_format()`, allocates global memory (`GlobalAlloc`), copies bytes, and calls
     `SetClipboardData`.
   - **GTK4:** Uses `gdk::ContentProvider::for_bytes` with a callback stream.
   - **Cocoa:** Implements `NSPasteboardItemDataProvider` method
     `pasteboard:item:provideDataForType:`.
3. **Provider lifespan:** The provider is retained by `Ui` until the next clipboard write,
   `WM_DESTROYCLIPBOARD`, or application exit.

### 4.4 Clipboard change observation (`ClipboardChanged`)

1. **Listener registration:**
   - **Win32:** `AddClipboardFormatListener(hwnd)`. When the clipboard changes, the OS delivers
     `WM_CLIPBOARDUPDATE`.
   - **GTK4:** Connects to `gdk::Clipboard::notify::formats` or `gdk::Clipboard::changed`.
   - **Cocoa:** Tracks `NSPasteboard.changeCount` during event pump iterations.
2. **Event coalescing:** Rapid clipboard mutations within a single event loop tick are coalesced
   into a single `UiEvent::ClipboardChanged` carrying the latest sequence token.

---

## 5. Per-backend support matrix

| Capability | Mock | Windows (Win32) | Linux (GTK4) | macOS (Cocoa) |
|---|---|---|---|---|
| `text/plain` | Supported (memory) | Supported (`CF_UNICODETEXT`) | Supported (`GdkClipboard`) | Supported (`NSPasteboard`) |
| `text/html` | Supported (memory) | Supported (`HTML Format` wrap)| Supported (`text/html`) | Supported (`NSPasteboardTypeHTML`) |
| `text/rtf` | Supported (memory) | Supported (`Rich Text Format`)| Supported (`text/rtf`) | Supported (`NSPasteboardTypeRTF`) |
| `image/png` | Supported (bytes) | Supported (`PNG` clipboard) | Supported (`image/png`) | Supported (`NSPasteboardTypePNG`) |
| `custom_mime` | Supported (map) | Supported (`RegisterClipboardFormatW`) | Supported (MIME atoms) | Supported (custom UTIs) |
| `delayed_rendering` | Supported (mock cb) | Supported (`WM_RENDERFORMAT`) | Supported (`GdkContentProvider`) | Supported (`NSPasteboardItemDataProvider`) |
| `change_notifications` | Supported (injected) | Supported (`WM_CLIPBOARDUPDATE`)| Supported (`changed` signal) | Supported (`changeCount` check) |

---

## 6. Honesty rules and error contract

1. **No silent data truncation.** If image bytes or large custom MIME payloads exceed platform
   memory limits, the write must return `Err(GuiError::ResourceExhausted)`, never truncate bytes.
2. **Valid UTF-8 requirement.** `ClipboardData::Text` and `ClipboardData::Html` strictly require
   valid UTF-8 strings. Any invalid incoming byte sequence from platform clipboards is scrubbed
   losslessly via `String::from_utf8_lossy`.
3. **Clipboard locking safety.** Win32 `OpenClipboard` can fail if another process holds the lock.
   The Win32 backend must retry up to 5 times with a 10 ms exponential backoff before returning
   `GuiError::Backend("clipboard locked by another process")`.
4. **Deterministic Mock fixture.** `MockBackend` must store multiple representations per item,
   simulate `ClipboardChanged` injection, and verify delayed rendering callbacks without OS handles.

---

## 7. Implementation plan (Mock first)

- **Phase 1: Shared Vocabulary & Mock Implementation:**
  - Create `src/clipboard.rs` defining `ClipboardCapabilities`, `ClipboardData`, `ClipboardItem`,
    and `ClipboardDataProvider`.
  - Add `UiEvent::ClipboardChanged` to `crates/native-gui-core/src/events.rs`.
  - Extend `Backend` in `crates/native-gui-core/src/ui.rs` with the 8 new clipboard methods.
  - Implement full in-memory multi-format store and delayed rendering simulation in `MockBackend`.
  - Unit tests verifying format filtering, plain-text fallback synthesis, and sequence counting.
- **Phase 2: Win32 Backend Implementation:**
  - Implement `CF_UNICODETEXT`, registered formats (`HTML Format`, `Rich Text Format`, `PNG`).
  - Implement CF_HTML header parser and serializer.
  - Wire `WM_RENDERFORMAT` and `WM_DESTROYCLIPBOARD` into `window_proc`.
  - Add `AddClipboardFormatListener` and handle `WM_CLIPBOARDUPDATE`.
- **Phase 3: Linux GTK4 Backend Implementation:**
  - Wire `gdk::Clipboard` read/write for `gdk::Texture` / PNG and string MIME formats.
  - Connect `changed` signal to `UiEvent::ClipboardChanged`.
- **Phase 4: macOS Cocoa Backend Implementation:**
  - Implement `NSPasteboard` read/write with `NSPasteboardType` mappings.
  - Implement `NSPasteboardItemDataProvider` objective-C delegate bridge.
- **Phase 5: Examples and Documentation:**
  - Create example demonstrating rich copy/paste with HTML and PNG formats.
  - Update `docs/reference/widget-reference.md`.

---

## 8. Acceptance criteria (traceable to B-170)

1. **Multi-representation round-trip:** Writing a `ClipboardItem` containing both `Html` and `Text`
   allows reading either `text/html` or `text/plain` independently on Mock and native backends.
2. **HTML header compliance:** On Win32, reading HTML written by Native GUI from external
   browsers succeeds, and HTML copied from external browsers correctly parses out `<!--StartFragment-->`.
3. **PNG image clipboard exchange:** PNG image data written via `ClipboardData::Png` can be pasted
   into standard image viewers (e.g. Paint, GIMP).
4. **Delayed rendering:** When `clipboard_write_provider` is called, `provide_format` is NOT executed
   until `clipboard_read` or an external paste request arrives.
5. **Change notification:** An external clipboard update increments the sequence token and delivers
   `UiEvent::ClipboardChanged` on supported platforms.

---

## 9. Boundaries (explicitly out of scope)

- **Clipboard history / ring management:** Managing a persistent history of previous clipboards
  is an application-level utility concern, not a core library responsibility.
- **Network / Cloud clipboard sync:** Synchronizing clipboards across devices over a network is
  strictly out of scope.
- **X11 primary selection (middle-click):** This contract governs the standard system clipboard
  (`CLIPBOARD` selection in X11 / Wayland); X11 `PRIMARY` selection is deferred to Linux-specific
  extensions.

---

## 10. Open questions and risks

1. **Win32 clipboard deadlocks during delayed rendering:** If the application process stalls or
   shows a modal dialog during `WM_RENDERFORMAT`, the target application requesting paste may freeze.
   The delayed rendering provider must be fast and non-blocking.
2. **Large image clipboard memory consumption:** Uncompressed DIBs can occupy tens of megabytes.
   The contract mandates `image/png` as the primary image interchange format to minimize RAM footprint.
3. **Sandboxing and pasteboard permissions on macOS:** Modern macOS app sandboxing restricts
   background clipboard access. The contract requires clipboard reads to occur in response to user
   interaction (menus, keyboard shortcuts, or explicit button activation).
