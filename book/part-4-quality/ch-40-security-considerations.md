# Chapter 40 — Security Considerations

Desktop applications handle user-controlled files, text, persisted settings, and
native operating-system resources. This chapter gives you a practical way to
reason about those boundaries when building with *Native GUI*: what the
shared Rust model can guarantee, what remains the application's responsibility,
and where a native backend or the host operating system changes the threat
model.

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
| TUI substrate (`TuiBackend`) | Terminal cell-grid isolation, ANSI escape filtering, terminal bounds checking. | Host terminal authorization, terminal emulator vulnerability mitigation. |
| Application model | Validation and policy for files, user content, permissions, and actions. | Isolation from other processes or the host operating system. |
| OS sandbox | Process-level restrictions configured by packaging and entitlements. | Correct application-level validation or safe handling of granted resources. |

```mermaid
flowchart TD
    subgraph EXT["External Untrusted Inputs"]
        U_FILE["User Files and Drop Paths"]
        U_STR["Clipboard & Raw Text"]
        U_SET["Persisted Config (JSON / settings)"]
        U_NET["DOM Events & Terminal Control Streams"]
    end

    subgraph SANIT["Sanitization and Transactional Layer (Core)"]
        S_NUL["Embedded NUL Byte Rejection (B-1159/B-1160)"]
        S_PATH["Canonical Path & Reparse Point Checks"]
        S_BOUNDS["Bounded Allocation & FIFO Queue Limits"]
        S_ESC["ANSI Escape & JSON/Attr Sanitization"]
    end

    subgraph CORE_SAFE["Safe Shared Model (Ui, WidgetSpec)"]
        WIDGETS["Retained State & Typed Signals"]
        DISPATCH["Non-Reentrant Event Dispatch"]
        REFUSAL["Typed Refusals (UnsupportedCapability)"]
    end

    subgraph PLATFORMS["Platform Substrates & FFI Seam"]
        OS_CTL["OS Controls (HWND, GtkWidget, NSView)"]
        DOM_CTL["DOM Backend (HTML5 Elements, CSP, Host Bridge)"]
        TUI_CTL["TUI Backend (Cell Grid, Bounded Viewport)"]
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
The repository records this audit in the [security audit entry](../../memories/repo/security-audit-2026-10-14.md)
and re-runs it as an adversarial pass through the repository's `pen-test` skill
(defined in `.agents/skills/pen-test/SKILL.md` and executed during composite development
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

Keep the dependency graph understandable. The default library dependencies
provide layout and serialization; platform bindings are target-gated, and
application image codecs are not part of the shared core. Review dependency
updates for source, native build requirements, feature activation, and advisory
status. A small dependency graph reduces exposure but is not proof that the
remaining dependencies or application inputs are safe.

## Web and TUI substrate threat models

*The Native Contract* spans beyond traditional desktop FFI to include the Web (HTML5 DOM via WebAssembly) and Terminal (cell-grid ANSI) substrates. As documented in [Chapter 41 — WebAssembly and Terminal Substrates](../part-3-backends/ch-41-wasm-and-tui.md) and [Chapter 22 — Parity and Capabilities](../part-3-backends/ch-22-parity-and-capabilities.md), each substrate introduces distinct trust boundaries and attack surfaces that application authors must manage.

### The Web (DOM / WASM) boundary

In the Web substrate, the application compiles to WebAssembly and drives the browser's Document Object Model through typed `web-sys` bindings:

1. **Markup and attribute injection:** The backend maps `WidgetKind` variants to native DOM elements (such as `<button>`, `<input>`, and `<div>`). The implementation sets properties using typed accessors (`node.set_text_content(Some(text))`, `element.set_attribute(name, val)`) rather than raw `inner_html`. This ensures that user-supplied text cannot break out into script execution or attribute injection.
2. **Event origin checks and bridge security:** In a browser context, events dispatched to the application may originate from synthetic DOM dispatches. The backend validates event targets and extracts only structured event data into `UiEvent`. Where `postMessage` or JS host bridges communicate with an embedding page, message origins must be verified explicitly before applying UI mutations.
3. **Content Security Policy (CSP):** The application cannot assume network or resource isolation by default. Deployments must configure HTTP CSP headers (`script-src 'self' 'wasm-unsafe-eval'`, `connect-src 'self'`) to constrain script execution, worker instantiation, and outbound connections.
4. **Typed refusals:** Operations requiring desktop-exclusive OS integration (direct filesystem access, modal system pickers, tray icons, child process spawning) refuse safely with `GuiError::UnsupportedOperation` or `GuiError::UnsupportedWidget` rather than causing runtime panics.

### The TUI (terminal cell-grid) boundary

In the Terminal substrate, the application renders through an in-memory cell matrix using `crossterm`:

1. **ANSI escape injection:** User-provided strings (labels, text inputs, table cells) rendered to a terminal can potentially contain raw escape codes (`\x1b[...]` or CSI sequences). Malicious sequences could reposition the cursor, overwrite adjacent screen regions, alter terminal titles, or trigger OSC 52 clipboard writes. The TUI backend treats text as pure visual runes, sanitizing or stripping unescaped control codes before rasterizing into the cell grid.
2. **Terminal bounds and resize spikes:** Terminals dynamically emit resize events (`Event::Resize(cols, rows)`). The backend clamps dimensions against minimum and maximum bounds before triggering layout solves, preventing integer overflows or buffer allocation panics when a terminal reports 0 columns or an extreme size.
3. **OSC 52 and terminal clipboard access:** Clipboard interactions in terminals often rely on OSC 52 escape sequences, which may be disabled or restricted by user terminal emulators. The backend handles clipboard refusals gracefully, returning `GuiError::Backend` without blocking the event loop.

### Shared typed refusals across substrates

Across all five backends (Mock, Win32, GTK4, Cocoa, Web, and TUI), the shared `Ui` contract guarantees that security and boundary violations are reported as strongly-typed `GuiError` values rather than silent corruptions or unchecked panics:

- `GuiError::LayoutDepthExceeded`: Refuses widget hierarchy attachments that would exceed `MAX_LAYOUT_DEPTH` (128), preventing stack exhaustion.
- `GuiError::UnsupportedWidget` / `GuiError::UnsupportedOperation`: Refuses substrate-incompatible capabilities with clear error context.
- `GuiError::InvalidOperation`: Refuses cyclic or unparented attachments before mutating the widget tree.
- Transactional rollback: Any property mutation refused by a backend leaves the shared spec and model completely reverted to its pre-mutation state.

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
  sanitizer, native runtime, or screenshot?
- Does packaging enforce the intended OS permissions, and does the
  application still validate each granted resource?
- Has the surface been evaluated under the adversarial pen-test suite (`docs/quality/pen-test-audit.md` and the `pen-test` skill) for input injection, format fuzzing, resource chaos, and typed refusal validation?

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
- Treat Mock as an in-process behavior oracle, not a sandbox.
- Match security claims to the exact Miri, sanitizer, native, and packaging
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

*Sources:* `docs/quality/v1-security-and-sbom-audit.md`,
`docs/quality/safety-evidence.md`, `scripts/safety_evidence.sh`, `crates/native-gui-core/src/ui.rs`,
`crates/native-gui-core/src/widgets.rs`, `crates/native-gui-core/src/declarative.rs`, `crates/native-gui-core/src/async_ui.rs`,
`examples/common/file_manager_core.rs`.