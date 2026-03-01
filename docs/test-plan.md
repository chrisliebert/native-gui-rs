# Test Plan

## Scope

Validate:

- Shared abstraction API behavior
- Backend contract behavior via mock backend
- Native backend compile wiring and examples

Out of scope for current phase:

- Pixel-perfect visual assertions
- Accessibility audits
- Performance benchmarking

## Test levels

### 1) Unit tests (`src/**/*.rs`)

Focus:
- `WidgetSpec` builder behavior
- Enumerated abstractable widget list
- `Ui` manager create/attach/show/setters
- Error returns for invalid IDs

Success criteria:
- All unit tests pass on default build (`cargo test`).

### 2) Functional tests (`tests/functional_flow.rs`)

Focus:
- Build a realistic widget tree with multiple widget types.
- Validate parent-child relationships and visibility flow.
- Verify deterministic failure on invalid IDs.

Success criteria:
- Functional tests pass with no platform GUI dependencies.

### 3) Native backend smoke tests (manual)

#### Linux (GTK4)

Command:
```bash
cargo run --features gtk-backend --example linux_gtk_counter
```

Checks:
- App window opens.
- Label and button appear in container.
- No panic during `show` and backend `run`.

#### Windows (Win32)

Command:
```bash
cargo run --features windows-backend --example windows_win32_minimal
```

Checks:
- Native window opens.
- Label child is visible.
- Message loop exits cleanly when window closes.

## Regression checklist

When adding a new shared widget abstraction:

1. Add type to `WidgetKind` and abstraction list.
2. Implement creation/update behavior in each native backend.
3. Add/extend unit tests for builder and manager behaviors.
4. Add functional test scenario that includes the new widget.
5. Add manual smoke test expectations for both platforms.

## Risk areas and mitigations

- **Risk:** Native APIs differ in parenting/layout semantics.
  - **Mitigation:** Keep abstraction minimal; validate parent-child operations with manual smoke tests.
- **Risk:** Platform dependencies unavailable in CI.
  - **Mitigation:** Core automated tests use mock backend; native checks are documented smoke tests.
- **Risk:** Backend feature-gating drift.
  - **Mitigation:** Keep examples behind matching cfg/feature gates and run platform-specific builds during release checks.
