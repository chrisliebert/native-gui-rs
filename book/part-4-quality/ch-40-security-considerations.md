# Chapter 40 — Security Considerations

![Chapter 40 Illustration](../media/ch40-1792464426731-0fa0f3a4.jpg)

> **The Fortress of Secrets**  
> *In a secluded attic room under the evening sky, an intelligence operative writes in an encrypted journal, holding a confidential dispatch securely against her chest. On the wall behind her, a map of Europe is crisscrossed with red yarn linking critical nodes. Beside a cracked window looking out over the city rooftops, a suitcase of classified papers and a ticking pocket watch stand vigilant against intrusion.*
>
> **The Engineering Reality**  
> A desktop app holds things people care about: their files, their clipboard, their settings. This chapter is about guarding those things. You will draw the trust boundaries (where data from outside meets your code), validate paths, text, and images where you use them, treat events and background results as untrusted input, and see what the browser and terminal lanes add. Rust removes whole classes of memory bugs, but it does not decide who is allowed to do what; that part is still yours.

Suppose your app shows the name of a file the user just downloaded. That name
came from a stranger on the internet. Could it be ten thousand characters long?
Could it contain invisible control characters that trick a terminal? Could it
contain `../` so that "save next to it" writes somewhere else? Security in a GUI
app is mostly this kind of question: where does outside data enter, and what do you
check before you trust it?

A **trust boundary** is any line where data crosses from something you do not
control into something you do. A **threat model** is your written list of who might
attack, what they could reach, and what you will do about it. This chapter gives
you a practical way to reason about both when building with *Native GUI*: what the
shared Rust model can guarantee, what stays your app's job, and where a native
backend or the operating system changes the picture.

**In this chapter:**

- The trust boundaries between application code, the shared model, native
  backends (desktop trio), and non-desktop substrates (DOM and TUI).
- How to validate paths, serialized UI data, text, and image inputs.
- Defending against markup injection, event-origin spoofing, ANSI escapes, and
  OSC52 clipboard manipulation.
- How shared typed refusals (`UnsupportedCapability`, `UnsupportedWidget`) and
  transactional setters fail closed across platforms.
- What the Mock backend, Miri, and native sanitizers do—and do not—prove.
- Where operating-system sandboxing belongs in a desktop or browser application.
- A release checklist incorporating adversarial `pen-test` evidence.

## Start with the trust boundary

Treat every value that crosses into your application as untrusted until you
have checked it for the operation you intend to perform. A path returned by a
file chooser is a user choice, not authorization to read or write that path.
A parsed settings file is data, not a trusted widget tree. A valid Rust
`String` can still contain control characters or be too large for the operation
you are about to perform.

The library separates the shared model from the native platform boundary. The
shared `Ui`, widget metadata, event types, and Mock backend are written in safe
Rust; native backends contain the platform-specific FFI needed to create and
operate Win32, GTK4, and Cocoa controls. Non-desktop backends translate the model
into semantic HTML5 DOM elements or terminal character cells. The public API does
not make an application secure automatically: your application still chooses which
files to open, how much data to accept, which URLs to launch, and what persisted
input means.

Keep these responsibilities distinct:

| Boundary | What it establishes | What it does not establish |
|---|---|---|
| Safe shared API | Typed widget and event values; ownership stays behind the backend interface. | That application decisions are authorized or semantically safe. |
| Native backend (Win32, GTK4, Cocoa) | Translation between the shared contract and OS controls, handles, and callbacks. | That every OS call is harmless or that a native control is a sandbox. |
| DOM substrate (`WebBackend`) | HTML5 DOM mapping, browser sandbox isolation, event-origin validation. | CSP compliance, safe JS bridge endpoints, or safe handling of embedding pages. |
| TUI substrate (`TuiBackend`) | Terminal cell-grid isolation and bounds checking; escape-free headless captures (the interactive renderer does not filter control characters yet, see below). | Host terminal authorization, terminal emulator vulnerability mitigation. |
| Application model | Validation and policy for files, user content, permissions, and actions. | Isolation from other processes or the host operating system. |
| OS sandbox | Process-level restrictions configured by packaging and entitlements. | Correct application-level validation or safe handling of granted resources. |

```mermaid
flowchart LR
    subgraph EXT["External Untrusted Inputs"]
        direction TB
        U_FILE["User Files and Drop Paths"]
        U_STR["Clipboard & Raw Text"]
        U_SET["Persisted Config (JSON / settings)"]
        U_NET["DOM Events & Terminal Control Streams"]
        U_FILE ~~~ U_STR ~~~ U_SET ~~~ U_NET
    end

    subgraph SANIT["Sanitization and Transactional Layer (Core)"]
        direction TB
        S_NUL["Embedded NUL Byte Rejection (B-1159/B-1160)"]
        S_PATH["Canonical Path & Reparse Point Checks"]
        S_BOUNDS["Bounded Allocation & FIFO Queue Limits"]
        S_ESC["JSON/Attr Sanitization\n(ANSI filtering: not yet)"]
        S_NUL ~~~ S_PATH ~~~ S_BOUNDS ~~~ S_ESC
    end

    subgraph CORE_SAFE["Safe Shared Model (Ui, WidgetSpec)"]
        direction TB
        WIDGETS["Retained State & Typed Signals"]
        DISPATCH["Non-Reentrant Event Dispatch"]
        REFUSAL["Typed Refusals (UnsupportedCapability)"]
        WIDGETS ~~~ DISPATCH ~~~ REFUSAL
    end

    subgraph PLATFORMS["Platform Substrates & FFI Seam"]
        direction TB
        OS_CTL["OS Controls (HWND, GtkWidget, NSView)"]
        DOM_CTL["DOM Backend (HTML5 Elements, CSP, Host Bridge)"]
        TUI_CTL["TUI Backend (Cell Grid, Bounded Viewport)"]
        OS_CTL ~~~ DOM_CTL ~~~ TUI_CTL
    end

    EXT --> SANIT
    SANIT --> CORE_SAFE
    CORE_SAFE --> PLATFORMS
```
*Figure 40.1: Defense-in-Depth Trust Boundaries: input sanitization, bounded model invariants, and auditable platform substrates.*

The native boundary deserves focused review whenever code changes a pointer
lifetime, transfers ownership to a callback, accepts a native handle, or maps a
user-controlled value into an OS API. Read [Safety Evidence](../../docs/quality/safety-evidence.md)
for the measured unsafe-block inventory and the exact tooling evidence; those
counts are dated snapshots, not permanent constants.

## Validate inputs at the point of use

Validation is most useful where a value gains meaning. Check a requested file
path immediately before opening or modifying it, not only when it enters the
application. If an operation is restricted to a workspace, canonicalize both
the permitted root and the candidate and confirm that the resolved candidate
remains inside that root. Handle canonicalization errors explicitly: a missing
path, permission failure, or broken symbolic link is not a successful
validation.

The file manager example demonstrates why filesystem policy belongs in the
model rather than being scattered across button callbacks. Its `Fs` interface
separates filesystem operations from decisions such as refusing to move a
directory into its own subtree. When you add a similar feature, keep policy
tests on an in-memory filesystem and keep real filesystem effects behind the
interface ([file-manager core](../../apps/native-gui-examples/examples/common/file_manager_core.rs)).

Apply the same rule to serialized input. Parse into a known schema, reject
unknown or invalid values where the format requires strictness, and validate
cross-field invariants before applying the data. Declarative UI documents
should pass the document validator before they create widgets; successful JSON
parsing alone does not mean the design is valid. Put explicit bounds on
document size, nesting, and collection lengths when the input can come from
outside your process.

Text is also input. Rust's `String` guarantees valid UTF-8, but it does not
remove bidirectional control characters, embedded NUL characters, or excessive
length. Decide what your application accepts, then validate or normalize at
the API boundary that consumes it. In particular, check limits before
converting strings to native encodings or allocating buffers proportional to
untrusted lengths. Never assume a control's native behavior is a substitute
for application policy.

Native GUI enforces this rule where the risk is sharpest. Native string APIs
(`SetWindowTextW`, GTK C strings, `NSString`) truncate at the first NUL, so the
shared core rejects user-supplied strings containing an embedded NUL before they
reach a backend: `Ui::create` (text, placeholder, tooltip, image source), menu
mutation (`add_submenu`, `create_menu_item`, `set_menu_item_text`),
`show_confirm_dialog`, tray tooltips, `set_text`, `set_placeholder_text`,
`set_tooltip`, `set_image_source`, `set_tab_items`, and the accessible-string
setters all fail with an error naming the rejection (B-1159, B-1160). The string
setters are transactional — they restore the previous `WidgetSpec` value when
the backend call fails — so the model never holds a suffix the control never
showed (Chapter 17). The Win32 lane repeats the validation across its
enumerated text and placeholder setters, and refuses a null drop handle in
`WM_DROPFILES`. On Linux, GTK's `LinkButton`
stops native URI propagation (`glib::Propagation::Stop`) so the application maintains
strict inspection authority over link navigation before external browsers are invoked
(`B-961`), while clipboard reads isolate main-context iterations to prevent nested
message pumping from servicing unvalidated re-entrant events during paste (`B-963`).
The repository records these audits in the security audit entries ([2026-10-14](../../memories/repo/security-audit-2026-10-14.md) and [2026-10-23](../../memories/repo/security-audit-2026-10-23.md))
and re-runs them as adversarial passes through the repository's `pen-test` and `security-audit-core` skills
(defined in `.agents/skills/` and executed during composite development
cycles). Your application policy still owns the rest: bidirectional
control characters, length limits, and what counts as acceptable content.

Image and document decoders expand attacker-controlled bytes into structured
data and often large allocations. Keep decoder dependencies out of the shared
GUI core unless the library itself needs them. For application-level image
features, prefer maintained decoders with memory and dimension limits, and
reject files whose declared dimensions would exceed the application's budget
before allocating a full raster. The project's security audit records the
dependency boundary and the remaining decoder risks in
[the security and SBOM audit](../../docs/quality/v1-security-and-sbom-audit.md).

## Treat events and background work as inputs

An event handler is an input-processing boundary too. Native controls can
produce repeated, reordered, or programmatic events; workers can finish after
the UI has changed state. Keep callbacks short, stage application actions, and
re-check that a deferred result still belongs to the active document, tab, or
operation before applying it.

`UiProxy` provides a bounded queue for worker-to-UI commands. Its API
distinguishes lossy progress updates from lossless completion and failure
notifications. Use the lossless path for results that must not silently
disappear, and handle a full queue, timeout, or closed UI as an explicit
outcome. A bounded queue controls queued work; it does not make an expensive
worker operation cheap. Bound the work itself, provide cancellation where
appropriate, and release resources when an operation is abandoned.

Do not mistake `MockBackend` for a security boundary. It is an in-process
semantic test backend: it exercises state transitions and application logic
without opening native windows or touching the operating system. It does not
isolate code, restrict filesystem access, or protect secrets from another
component running in the same process. Use it to prove deterministic
application behavior, not to claim containment.

## Native code and supply-chain evidence

The core and Mock lanes can be interpreted by Miri, which checks Rust behavior
including undefined-behavior cases in safe code. The project records a Miri
command and its exclusions in
[Safety Evidence](../../docs/quality/safety-evidence.md). Read the report's
scope alongside its result: a skipped raster test is not an executed Miri
test, and an upstream dependency warning is still part of the evidence.

Native code needs complementary target-specific review. AddressSanitizer and
LeakSanitizer can help find memory errors in supported native lanes;
ThreadSanitizer can help examine concurrency. These tools require appropriate
toolchains and runtimes and are not interchangeable with Miri. The safety
evidence document lists which recipes are defined, which runs have actually
passed, and where the Cocoa lane has no sanitizer recipe. Do not turn an
available script into a claim that a particular run succeeded.

Keep the dependency graph understandable. The shared core crate (`native-gui-core`)
has zero default external dependencies: layout is implemented entirely in-crate, and
serialization is an optional opt-in feature (`serde`). Platform bindings are target-gated, and
application image codecs are not part of the shared core. Review dependency updates for
source, native build requirements, feature activation, and advisory status. A small
dependency graph reduces exposure but is not proof that the remaining dependencies or
application inputs are safe.

## Web and TUI substrate threat models

*The Native Contract* spans beyond traditional desktop FFI to include the Web (HTML5 DOM via WebAssembly) and Terminal (cell-grid ANSI) substrates. As documented in [Chapter 41 — Beyond the Desktop: WebAssembly and the Terminal](../part-3-backends/ch-41-wasm-and-tui.md) and [Chapter 22 — Parity, Capabilities, and the Platform Matrix](../part-3-backends/ch-22-parity-and-capabilities.md), each substrate introduces distinct trust boundaries and attack surfaces that application authors must manage.

### The DOM substrate: markup, events, and host boundaries

In applications targeting WebAssembly via `crates/native-gui-web` ([Chapter 41](../part-3-backends/ch-41-wasm-and-tui.md)), the host platform is a browser user agent rather than a native desktop compositor. This shifts the threat model from native memory safety and OS handles to browser execution boundaries:

1. **Markup and attribute injection:** The backend maps `WidgetKind` variants into semantic HTML5 elements (`<button>`, `<input>`, `<div>`, `<dialog>`). To protect against Cross-Site Scripting (XSS), user-provided text, label contents, and placeholder strings are bound directly to DOM text properties (`node.set_text_content(Some(text))`, `input.set_value(text)`) rather than being evaluated through `innerHTML` or raw string-to-markup parsing sinks. When generating serialized JSON or DOM-reflected queries in showcase harnesses (e.g. `json_escape` in `crates/native-gui-web/src/showcase.rs`), candidate identifiers and attribute parameters are systematically escaped to neutralize quotation breaks, angle brackets, and script tag injections. Embedded NUL bytes are rejected before reaching DOM text mutations via `reject_embedded_nul`.
2. **Event origin and synthetic input:** Browser events flow from event listeners into `WebBackend`'s cooperative `run_web` queue (`VecDeque<UiEvent>`). The backend attaches those listeners only to elements it created itself (`add_event_listener_with_callback` in `crates/native-gui-web/src/lib.rs`), so every event it queues names a `WidgetId` it registered. It does **not** check the browser's `isTrusted` flag at this edition's code, which means any script running in the same page can dispatch a fake click on one of those elements and your handler will see it. Treat the page itself as the trust boundary: keep third-party scripts out with the Content Security Policy below, and re-check permissions in your handler before doing anything sensitive.
3. **Content Security Policy (CSP):** A desktop process relies on OS sandboxing; a WebAssembly application relies on browser origin isolation and the hosting page's Content Security Policy. Deployments should configure strict CSP headers:
   - Disallow `'unsafe-inline'` and `'unsafe-eval'` in `script-src` (modern WebAssembly operates under `'wasm-unsafe-eval'` or standard script execution controls).
   - Restrict `connect-src` strictly to approved origin endpoints (e.g. `'self'` and explicitly designated WebSocket or HTTPS API endpoints).
   - Enforce `default-src 'self'`, `object-src 'none'`, and `base-uri 'none'`.
   No client-side Rust library can protect an application if the surrounding page permits arbitrary remote script execution or compromised iframe nesting.
4. **The host bridge (`native-gui-host`, `AppHost`, `run_web_with_host`):** Full-stack browser applications decouple domain operations (database queries, external API calls, AI inference tools) from rendering using `native-gui-host` (`HOST-001`, [Chapter 41](../part-3-backends/ch-41-wasm-and-tui.md)). When commands cross between client WebAssembly and a Backend-for-Frontend (BFF) or Model Context Protocol (MCP) server, the communication bridge is an explicit network or IPC trust boundary. Host commands must be framed with strict size limits, authenticated session tokens, and schema-validated serialization. Deserialization errors or unexpected status payloads must fail closed with explicit typed errors rather than poisoning the client UI state with unverified defaults.
5. **Executable DOM typed refusals:** Features unavailable in browser sandboxes must not fail silently or fabricate mock outcomes. For example, `WebBackend` returns typed refusals `Err(GuiError::UnsupportedCapability(capability))` or `Err(GuiError::UnsupportedWidget(kind))` when applications request desktop-only facilities such as low-level GPU canvases (`VulkanCanvas`, `MetalCanvas`), native OS system menus via `attach_menu_to_window`, or direct host filesystem access (where `data_dir()` returns the nominal path `/local-storage`, requiring applications to handle persistence via browser storage APIs). Under the capture contract ([Chapter 41](../part-3-backends/ch-41-wasm-and-tui.md)), non-functional widgets render as labeled placeholder blocks, maintaining consistency with the cross-platform capability matrix ([Chapter 22](../part-3-backends/ch-22-parity-and-capabilities.md)).

### The TUI substrate: escape injection and grid invariants

The terminal lane (`crates/native-gui-tui`, [Chapter 41](../part-3-backends/ch-41-wasm-and-tui.md)) introduces a character-cell execution environment. While it eliminates native GUI widget library FFI risks, it exposes distinct terminal-specific threat vectors:

1. **ANSI escape injection:** Terminal emulators parse in-band escape sequences (starting with `ESC` `0x1B` or `\x1b[`) to reposition cursors, change text colors, clear the screen buffer, or query terminal status. If user-controlled data (file names, log lines, user input, chat messages) contains unescaped control codes, an attacker can overwrite adjacent terminal content, spoof authentication prompts, or exploit vulnerabilities in the host terminal emulator.
   `TuiBackend` keeps widget state in an in-memory cell grid (`crates/native-gui-tui/src/grid.rs`): one character and one style per row and column. In headless capture mode, the backend draws those cells with its bitmap font and never writes escape sequences to a terminal, so the capture path cannot be hijacked this way.

   > **Honesty.** The interactive path is newer and does not filter yet. At this edition's code, `render_grid_ansi` in `crates/native-gui-tui/src/terminal.rs` writes each cell's character as-is, and `CellGrid::put_str` does not strip control characters. A label containing `ESC` (`\x1b`) or another C0 control code would reach the terminal unchanged. Until the backend filters them, strip or replace control characters (everything below `0x20`, plus `0x7f`) in any untrusted text before you hand it to a TUI widget.
2. **OSC52 clipboard manipulation:** Operating System Command 52 (OSC52) lets a terminal program set, and in some terminals read, the system clipboard, even over SSH, with an escape string like `\x1b]52;c;<base64>\x07`. If untrusted text containing that string reaches the terminal, it could overwrite the user's clipboard. Native GUI's own clipboard access is an explicit, typed backend call (`Backend::get_clipboard_text`, `Backend::set_clipboard_text`), never a side effect of drawing text. But because the interactive renderer does not yet filter control characters (see the note above), the same stripping rule protects you here: an OSC52 string cannot start without its `ESC` byte.
3. **Terminal-size assumptions and bounds invariants:** Unlike desktop windows that enforce minimum client areas, a terminal window can be resized to arbitrary dimensions—including degenerate dimensions such as 1x1 or 0x0 cells—or experience asynchronous `SIGWINCH` signals in the middle of a layout pass. A robust TUI backend cannot assume an 80x24 minimum canvas:
   - Cell coordinates, text layout clipping, and split pane gutters must check bounds explicitly against grid dimensions, preventing panics or buffer overruns.
   - Capture artifact paths are rigorously sanitized against directory traversal attacks. In `crates/native-gui-tui/src/e2e.rs` and `tui_capture.rs`, `sanitize_artifact_name` normalizes paths, stripping `../../` sequences and invalid path separators (verified by executable tests checking that `../../escape/../bad name` safely maps to `escape_bad_name`).
4. **Executable TUI typed refusals:** Terminal environments cannot provide desktop file choosers, color pickers, or hardware-accelerated canvas contexts. Instead of dropping operations silently, `TuiBackend` returns explicit typed errors:
   ```rust
   // Explicit typed refusals for unsupported terminal capabilities:
   Err(GuiError::UnsupportedCapability("confirm_dialog".to_owned()))
   Err(GuiError::UnsupportedCapability("wait_event".to_owned()))
   ```
   For visual presentation, the capture contract (§8) replaces unavailable controls (such as `VulkanCanvas`, `MetalCanvas`, and OS dialogs) with labeled degradation placeholder frames naming the missing capability and the `TUI` lane, rather than faking control availability.

### Fail closed: shared typed refusals across substrates

Across all backends (Mock, Win32, GTK4, Cocoa, Web, and TUI), the shared `Ui` contract guarantees that security and boundary violations are reported as strongly-typed `GuiError` values rather than silent corruptions or unchecked panics:

- `GuiError::UnsupportedCapability(String)`: Refuses substrate-incompatible capabilities with clear error context (for example, missing native accessibility bridges, headless timer constraints, or unsupported modal dialogs).
- `GuiError::UnsupportedWidget(&'static str)`: Refuses instantiation of widgets not supported by the selected backend.
- `GuiError::InvalidParentChild { parent, child }`: Refuses invalid attachments that a lane detects, such as a parent kind that cannot hold children. (A cycle caught by the shared `Ui::attach` comes back as `GuiError::Backend`; see Chapter 39.)
- `GuiError::ResourceExhausted { operation, code }`: Rejects operations that would exceed OS handle or canvas size limits.
- Rollback on string setters: As established in Chapter 17, the string setters (`set_text`, `set_placeholder_text`, `set_tab_items`, `set_image_source`, `set_tooltip`, and the accessible-name and description setters) put the previous value back if the backend refuses, so the model never keeps a string the control never showed.

## Sandboxing is a packaging decision

The library does not create an operating-system sandbox. If your product
requires process isolation, configure it through the platform's packaging and
permission model: for example, AppContainer and package capabilities on
Windows, Flatpak permissions and portals on Linux, or App Sandbox entitlements
and security-scoped resources on macOS. The exact mechanism depends on how the
application is distributed and what resources it needs.

Design around least privilege. Request only the filesystem, network, and
device access the product needs. Prefer mediated OS services when they match
the use case, explain permission failures to the user, and test both allowed
and denied paths. A sandbox grant may be temporary or scoped; persist only the
kind of access the platform permits. Conversely, a file chooser or a native
control does not imply that the process has been sandboxed.

## Security review checklist

Before shipping a feature that accepts files, documents, or asynchronous work,
ask:

- Are inputs size-bounded before parsing, decoding, copying, or converting?
- Are paths validated against the operation's allowed root after resolving
  symbolic links, and are errors surfaced rather than ignored?
- Does serialized data pass schema and semantic validation before changing
  application state or constructing widgets?
- Can an event or worker result arrive after its target has been removed,
  replaced, or switched? Is that case handled without applying stale state?
- Are native references, callbacks, and handles retained and released
  according to the backend's ownership contract?
- Are lossy progress and lossless completion messages using the appropriate
  queue operations, with overflow and shutdown handled explicitly?
- Does the test claim match the evidence actually gathered—Mock, Miri,
  sanitizer, native runtime, pen-test pass, or screenshot?
- Does packaging enforce the intended OS permissions, and does the
  application still validate each granted resource?
- Has an adversarial penetration test or security audit (`pen-test` and `security-audit-core` passes, defined in `.agents/skills/`)
  evaluated input boundaries, injection vectors (embedded NUL, markup, ANSI escapes),
  resource exhaustion, SAFETY comments, and typed refusals? Is the evidence path recorded in the audit logs
  (`memories/repo/security-audit-2026-10-14.md`, `memories/repo/security-audit-2026-10-23.md`) or test suites?

Use this checklist as a review aid, not as a certification. Security depends
on the product's inputs, distribution model, and permissions as well as on the
library.

## Summary

- Validate data at the point where the application uses it; parsing and native
  control selection do not grant authorization.
- Keep application policy in testable models and native FFI behind the backend
  boundary.
- Bound input size and work, and handle worker queue pressure and stale results
  explicitly.
- In the browser, `WebBackend` writes text through `textContent` and form values
  instead of HTML parsing, and escapes JSON in its showcase harness. It only listens
  on elements it created but does not reject script-made events, so a strict Content
  Security Policy and permission checks in your handlers still matter. Calls through
  the host bridge (`HOST-001`) cross a real network boundary and need size limits,
  authentication, and schema checks.
- In the terminal, headless captures never write escape sequences. The newer
  interactive renderer writes cell text as-is, so strip control characters from
  untrusted text yourself for now. Capture file names are sanitized against `../`
  tricks.
- Every lane fails closed: unsupported features and widgets come back as typed
  `UnsupportedCapability` or `UnsupportedWidget` refusals, and the string setters
  roll back on refusal.
- Treat Mock as an in-process behavior oracle, not a sandbox.
- Match security claims to the exact Miri, sanitizer, native, pen-test, and packaging
  evidence recorded for the change.

## Try it

1. Trace a path from a file chooser or persisted document to the filesystem
   operation that uses it. Identify where your application checks the resolved
   path, file size, and permission outcome.
2. Read `scripts/safety_evidence.sh` and
   `docs/quality/safety-evidence.md`. For each lane, record whether it is a
   recipe, a completed run, or an explicit exclusion.
3. Run `cargo test` and `cargo check --examples`. Then review one asynchronous
   example and identify which messages may be dropped and which must complete.
4. Run the DOM and TUI contract tests with `cargo test -p native-gui-web` and
   `cargo test -p native-gui-tui`. Inspect how typed refusals (`UnsupportedCapability`)
   and path sanitization (`sanitize_artifact_name`) are verified by executable tests.

*Sources:* `docs/quality/v1-security-and-sbom-audit.md`,
`docs/quality/safety-evidence.md`, `scripts/safety_evidence.sh`, `scripts/check_safety_comments.py`,
`memories/repo/security-audit-2026-10-14.md`, `memories/repo/security-audit-2026-10-23.md`,
`crates/native-gui-core/src/ui.rs`,
`crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/declarative.rs`, `crates/native-gui-core/src/async_ui.rs`,
`crates/native-gui-web/src/lib.rs`, `crates/native-gui-web/src/showcase.rs`, `crates/native-gui-host/src/lib.rs`,
`crates/native-gui-tui/src/lib.rs`, `crates/native-gui-tui/src/grid.rs`, `crates/native-gui-tui/src/e2e.rs`,
`.agents/skills/pen-test/SKILL.md`, `.agents/skills/security-audit-core/SKILL.md`, `apps/native-gui-examples/examples/common/file_manager_core.rs`.

**Next:** [Part V — Case Studies](../part-5-case-studies/00-part-intro.md) →
