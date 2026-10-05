# Chapter 7: App Bootstrap and Typed Routing

You bootstrap an nrg app with `Ui::new(backend)` and a typed `Routes` enum (lifted from the DX prototype, DX-004). This gives you compile-time checked navigation and message passing.

```rust
#[derive(Routes)]
enum Route {
    Home,
    Settings,
    Editor { path: String },
}

fn update(ui: &mut Ui<impl Backend>, msg: Message, route: Route) {
    // step-based update pattern (DX-005)
    match route {
        Route::Editor { path } => editor_step(ui, msg, &path),
        _ => {}
    }
}
```

The `Bindings` helper (also lifted) keeps model and view in sync without manual boilerplate. See `crates/nrg/src/routes.rs` and `src/bindings.rs` for the implementation.

**Advantages over raw event handlers:** No lost updates, clear ownership, easy testability with Mock.

**Sources:** `apps/nrg-examples/examples/dx_api_prototype.rs` (now integrated), `crates/nrg/src/lib.rs` re-exports, `part-2-building-applications/ch-08-state-lifecycle.md`, claim-evidence-ledger DX rows.

(Chapter updated with concrete DX lift details, step update example, and ties to PhD DX findings.)