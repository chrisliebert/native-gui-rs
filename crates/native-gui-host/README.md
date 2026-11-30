# native-gui-host

Application-level host services for Native GUI. This crate is **not** a
rendering `Backend`; it is the seam between a UI event handler and whatever
provides the app's domain operations:

- `LocalHost` — in-process handlers (standalone browser or desktop app).
- `MockHost` — scripted responses and call recording for deterministic tests.
- A host injected by the page (`native-gui-web::JsHost`) — a local JS module,
  a BFF, or an MCP server reached over Streamable HTTP.
- Any application-defined implementation of `AppHost`.

The browser keeps the `Ui`, the `WebBackend`, and event dispatch. Host calls
return futures; their results are turned into `HostCommand`s and applied by the
web runner on a later animation frame, so the handler never blocks.

```rust
use native_gui_host::{HostCall, HostCommand, HostContext, LocalHost};

let host = LocalHost::new().with_operation("demo.double", |args| {
    let value: i64 = args.parse().unwrap_or(0);
    Ok((value * 2).to_string())
});

// Inside an event handler:
// ctx.invoke(HostCall::with_args("demo.double", "21"), |result| {
//     vec![HostCommand::SetText { widget: status, text: result.unwrap() }]
// });
```

MCP is a service provider here, never a `Backend` implementation. The
protocol is JSON strings (`args` and response), which keeps the Rust side free
of transport/auth dependencies and lets the host page choose local, BFF, or MCP
without recompiling the app.

## License

Licensed under the [MIT License](LICENSE).
