# HOST-001 ADR: Application host services are separate from the rendering backend

- **Date:** 2026-10-17
- **Status:** Accepted; implementation in B-1207
- **Owner:** Native GUI maintainers
- **Related:** [WASM/DOM backend spec](../design/wasm-dom-backend.md), [E2E-001](e2e-001-in-process-driver-contract.md), [Async UI commands](../../crates/native-gui-core/src/async_ui.rs)

## Context

The WebAssembly backend (`native-gui-web`) runs the `Ui`, the `WebBackend`, and
event dispatch in the browser main thread. Applications may be deployed in two
shapes:

1. **Standalone** — all domain operations are local to the page or the Rust
   module. No network.
2. **Full stack** — the same UI calls a remote service layer (a BFF, an MCP
   server, or another HTTP/WebSocket backend).

The proposed “MCP backend” must not become a `Backend` implementation. The
`Backend` trait is synchronous, local, thread-affine, and owns native or DOM
handles; MCP is an asynchronous, session-oriented tool protocol. A
`Backend`-over-MCP would make every widget mutation a network round trip and
violate the contract’s ownership and ordering guarantees. It would also force
every app to embed an MCP client, even when it runs standalone.

What applications actually need is a **service seam**: a way for an event
handler to call an application operation and receive a result without knowing
whether it was served locally, by a BFF, or by MCP.

## Decision

1. **MCP is a service provider, never a `Backend`.** The rendering backend,
   `Ui`, and `UiEvent` model stay local. MCP supplies application operations.
2. **Add `native-gui-host`** as a backend-agnostic leaf crate:
   - `AppHost`: `capabilities()` plus `invoke(HostCall) -> HostFuture`.
   - `HostCall` / `HostResponse`: operation name plus JSON-text arguments and
     result.
   - `HostCapabilities`: mode (`standalone` or `fullstack`), operation set, and
     optional label.
   - `HostCommand` / `HostQueue`: UI-thread mutations produced by host results.
   - `HostRunner`: a cooperative frame runner that dispatches events through
     `Ui::dispatch_events_with`, then applies queued host commands.
   - `LocalHost` and `MockHost`: in-process and scripted implementations.
   - No mandatory third-party dependency: the wire format is JSON text, so the
     crate depends only on `native-gui-core`.
3. **Keep the browser seam optional.** `native-gui-web` exposes the bridge behind
   an opt-in `host` feature. The base `run_web` entry point has no host
   dependency; applications that never use services pay nothing at compile time.
4. **One wasm artifact, runtime selection.** The page installs
   `window.nativeGuiHost` before starting the app. The same binary runs
   standalone when no host is installed and full stack when one is. The host
   object is `{ mode, operations, label, invoke(op, argsJson) }`.
5. **Host results are commands, not events.** A handler starts a host call and
   returns immediately. The result is mapped to `HostCommand`s and applied by
   the runner on a later tick. Host results never masquerade as `UiEvent`s, and
   a JS/network callback never touches the `Ui`.
6. **Transport is the host page's choice.** The library ships a transport-free
   JS adapter (`web/host.js`) with local and MCP Streamable-HTTP clients.
   Browser-reachable MCP requires Streamable HTTP (or a BFF); stdio is a
   child-process transport and cannot be used from a page. Production should
   default to a same-origin BFF that allowlists tools and owns auth; direct
   browser-to-MCP is for local development or read-only cases.
7. **Capability-gated UI.** Applications gate remote-only actions on
   `HostCapabilities::supports`, not on compile-time flags. An absent host, a
   failed handshake, or a dropped session degrades to standalone or read-only
   mode instead of failing startup.
8. **Security boundaries.** The e2e/automation MCP surface (driving the UI) is
   separate from the domain service surface. Never ship repo-development or
   exec tools in an app MCP server. Prefer httpOnly BFF sessions over tokens in
   wasm memory; allowlist tools, origins, and operations.

## Alternatives considered

| Alternative | Why not |
|---|---|
| `Backend` implemented over MCP | Chatty, asynchronous, stateful, and incompatible with the synchronous thread-affine backend contract; forces an MCP client into every build. |
| Server-hosted WASM rendering | `WebBackend` needs DOM/JS handles; wasmtime has no DOM. A DOM shim is a headless browser, not a deployment shortcut. |
| Move the `Ui` and event handler to a server | The handler mutates `Ui`; every event and command would need serialization, and DOM readback/focus/dialog state would be lost. A thin-client architecture is a different product. |
| Compile a Rust MCP client into every wasm build | Larger bundle, auth/token handling in wasm, and two artifacts (standalone vs full stack). Keep it optional; the default path is a page-injected JS/BFF host. |
| Let every application invent its own remote harness | Locators, capabilities, ordering, and security diverge; the “test anywhere” and full-stack stories stop being portable. |

## Consequences

- Existing `run_web` applications behave the same, except that events now flow
  through `Ui::dispatch_events_with`, so pre-dispatch layout/focus work, async
  command draining, and registered callbacks run. This is a correctness fix.
- Applications that opt into `host` can switch between local, BFF, and MCP
  providers by changing only the page bootstrap.
- Full-stack mode makes E2E distributed: a test must wait for
  `pending_host_calls == 0` (or an explicit settled signal) in addition to the
  UI event queue. `MockHost` and recorded transcripts cover the deterministic
  cases.
- `UiEvent` remains non-serializable. A remote business-logic layer needs its
  own DTOs and a command protocol; `HostCommand` is the UI-side half of that
  pattern, not a general state-sync format.
- The `host` feature is additive and off by default; the WASM bundle and the
  pure-browser path do not include the bridge unless requested.

## Verification

- `cargo test -p native-gui-host`
- `cargo test -p native-gui-web`
- `cargo test -p native-gui-web --features host`
- `cargo check --target wasm32-unknown-unknown -p native-gui-web`
- `cargo check --target wasm32-unknown-unknown -p native-gui-web --features host --example web_host_demo`
- `node --test crates/native-gui-web/web/host.test.mjs`
