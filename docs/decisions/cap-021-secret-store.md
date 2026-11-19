# CAP-021 decision: secret store and credential access

- **Backlog row:** B-174 (CAP-021), lane L12 of the 2026-09-25 wave
- **Status:** decision recorded 2026-09-25 - **conditional go, security-review-gated**: the
  recommended shape is a thin, optional, capability-reported credential-store capability over a
  *reviewed* provider crate (not bespoke per-platform FFI), with a test-only Mock provider, no
  plaintext fallback, and no silent no-ops. Implementation may not start until a dedicated
  security review accepts the threat model and rules below.
- **Sources read:** `docs/audits/wxwidgets-sample-audit.md` (`secretstore` row),
  an internal research catalog of the upstream wxWidgets samples (2026-09-12; no longer kept in the repo),
  `book/part-2-building-applications/ch-16-persistence-settings.md`, `docs/quality/safety-evidence.md`,
  `docs/backlog.md` (B-268 echo-modes context), `crates/native-gui-core/src/error.rs`, `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs`.

## 1. Problem statement

The wxWidgets `secretstore` sample is a small but security-critical application class: save,
load, and delete a password by service/user through the operating system credential store, and
*"fail explicitly where no native secret-store backend is available."* The audit keeps it
**API first** with the entry condition recorded on B-174: *"Threat model and zeroization rules
first"* and, for the row's plan, *"no plaintext fallback, no silent no-op, and a Mock provider
for tests only."*

This decision must produce: a threat model, zeroization and lifetime rules, provider mapping
(Win32 Credential Manager/DPAPI, Secret Service, Keychain), permission/UX rules, and a test
strategy - and answer whether the library ships this as an optional capability at all.

## 2. Evidence from the current repository

- **Nothing exists and the current guidance is explicit about the gap.** `src/` has no secret,
  credential, or keychain types (source audit 2026-09-25); the book's persistence chapter tells
  readers: *"Anything containing secrets in plain files without the platform's credential
  facilities; this library does not ship a keychain yet, and pretending a JSON file is one
  would be dishonest"* (`book/part-2-building-applications/ch-16-persistence-settings.md`).
- **The gap is already sanctioned as a future capability, not a widget.** The upstream catalog
  research recommends: *"Add as an application example using a mature credential-store crate
  and capability errors, not as a mandatory GUI backend method."* This points at an optional
  service surface plus examples - not a `WidgetKind`, not a `Backend` trait method every
  backend must implement.
- **The failure vocabulary already exists.** `GuiError::UnsupportedCapability(String)`
  (`crates/native-gui-core/src/error.rs`) is the established typed error for missing platform services (used by
  display metrics and other capability-gated features); "no silent no-op" maps directly onto
  it.
- **The optional-family pattern exists.** `crates/native-gui-core/src/advanced.rs` (`AdvancedFamily`, feature-gated
  extension contracts) and the RFC (`docs/spikes/advanced-control-architecture-rfc.md`)
  define how the project ships optional, provider-backed capabilities without growing the
  baseline.
- **Safety posture matters here.** The safety boundary (`docs/quality/safety-evidence.md`) is
  "zero `unsafe` in the shared core and Mock; all FFI confined to backends". A secret store
  that stays in the shared core must therefore sit on safe provider crates; bespoke FFI would
  import a new unsafe surface into a security-critical path - a strong argument against
  Option A below.
- **Input-surface dependency.** Masked secret entry needs password echo modes on text widgets,
  which the audit lists as a current `text`-family gap (echo modes are tracked separately,
  B-268 class). The storage contract can land before the input-mode work, but no "type a
  secret into an ordinary `TextInput`" example may ship as if it were secure.

## 3. Threat model

**Assets:** user credentials and tokens managed by the application (service + account +
secret triples).

**Adversaries in scope:**

| Adversary | Capability | What actually defends against it |
|---|---|---|
| Other users on the machine | Reads files, other user's processes | OS store ACLs + at-rest encryption (Keychain / Credential Manager / Secret Service) |
| Offline / backup / disk thief | Reads raw disk, backups, swap | At-rest encryption by the OS store; this is the main protection DPAPI/Keychain/Keyring provide |
| Same-user malware / hostile process | Runs as the user, can call the same APIs | **Nothing the library can add.** OS stores are per-user by design; same-user code can retrieve anything the user can. This must be stated, not implied. |
| Memory inspection / debugger / core dump | Reads process memory | Bounded exposure window via zeroization + minimal copies; cannot be eliminated in-process |
| Application misuse | Logs, dumps, clipboard, UI echo, error messages | Library rules: redacted `Debug`, no `Serialize`, no secrets in events/specs/errors, masked input rules, clipboard policy |
| The library itself | A bug leaks or falls back silently | Typed errors, no fallback, Mock test-only gating, review gate |

**Out of scope (honest exclusions):** compromised OS/kernel, root/admin attackers, hardware
attacks, timing side channels of the storage providers, and protection of a secret *while the
user is using the application* - the app holding a decrypted secret is inherent to using it.

**Library-specific failure classes to prevent** (each maps to a rule in sections 4-5):

1. plaintext fallback to a file/env var when the OS store is unavailable;
2. silent no-op (store claims success, nothing stored; delete claims success, item remains);
3. secret leakage through `Debug`/`Display`/error strings/`Serialize`/telemetry/Mock state;
4. secret leakage through UI surfaces (echoed text, tooltips, accessibility names, clipboard);
5. over-broad access patterns (enumerating the store, wildcard services) beyond the app's keys.

## 4. Zeroization and lifetime rules

Numbered, normative for any implementation:

1. **A dedicated secret type.** One wrapper (`Secret`-class) carrying the value; `Drop`
   zeroizes its own buffer (best-effort, via a vetted zeroization facility); **no `Clone`
   without an explicit, documented opt-in**; `Debug`/`Display` always render a redacted form
   (e.g. `Secret(<redacted>)`); no `Serialize`; no `PartialEq` that leaks content through
   compare semantics documentation (comparisons are the provider's or constant-time where a
   comparison is genuinely needed - noted, not claimed here).
2. **Minimal copies.** A secret is moved through at most: provider buffer -> secret wrapper ->
   consumer callback/return. No intermediate `String` copies, no formatting, no
   collection caching by the library.
3. **Never in shared structures.** Secrets never appear in `WidgetSpec`, `UiEvent` payloads,
   `Ui` state, logging, error strings, or Mock fixtures (tests use obviously fake values).
4. **Short lifetimes.** Retrieval is explicit and scoped to the call site; the library holds no
   cache; documentation requires callers to drop secrets as soon as possible and states the
   limit honestly (Rust gives no hard guarantee against moves/copies by consumers).
5. **Provider copies are the provider's contract.** What the OS store keeps (by design,
   persistently) is documented; the library's zeroization covers only its own memory.
6. **Failure leaks nothing.** Error paths must not include partial secret material, and must
   not reveal whether a *different* user's item exists (no incidental enumeration behavior).

## 5. Provider mapping and capability contract

Portable operations (the bounded surface): `store(service, account, secret)`,
`retrieve(service, account) -> Option<Secret>`, `delete(service, account)`. No enumeration,
no search, no bulk import/export in v0.

| Platform | Backing store | Mapping | Notes the spike must prove |
|---|---|---|---|
| Windows | Credential Manager (generic credentials) | service -> target name; account -> user name; secret -> credential blob (`CredWriteW`/`CredReadW`/`CredDeleteW` in the already-used `windows` crate) | Storage is per-user and silent (no prompt); roaming behavior documented; item size limits handled as typed errors |
| Linux | Secret Service (D-Bus `org.freedesktop.secrets`) | service/account -> attributes; secret -> item secret | Runtime presence is **not** guaranteed (headless, minimal desktops, CI/Xvfb): absence must be `UnsupportedCapability`, never a fallback; collection locking surfaces as a typed `Locked` error. Candidate provider crates must be reviewed (e.g. a maintained Secret Service crate; a general keyring umbrella crate is an option) |
| macOS | Keychain Services (Security.framework, generic passwords) | service -> `kSecAttrService`; account -> `kSecAttrAccount` | User-consent/keychain-prompt behavior is part of UX; access-group and signing identity semantics documented; candidate crates reviewed |

**DPAPI note.** On Windows, DPAPI (`CryptProtectData`) is a *per-user encryption* primitive,
not a named credential store. It is recorded as a non-portable alternative for app-internal
blobs; the portable contract uses the store concept only. Nothing in the shared API exposes
DPAPI.

**Capability reporting:** the service reports availability, backing-store name/kind, and
prompt-behavior class (silent / may-prompt / locked) so applications can present honest UI.
Unavailable -> typed `UnsupportedCapability("secret_store")`; not-found -> `None` (a normal
outcome); permission/locked/provider failures -> distinct typed errors; **never** a plaintext
fallback and **never** a silent success.

## 6. Permission and UX rules

1. **Scoped access only.** Every operation names a concrete service+account pair chosen by the
   application; no enumeration API in v0; no wildcard lookups.
2. **Masked entry by contract reference.** Examples and docs must not accept secrets through
   ordinary visible text widgets; the design references the password echo-mode work rather than
   approximating it. (Until that lands, examples store generated/console-supplied values.)
3. **No echo surfaces.** Secrets must not be set as tooltips, window titles, accessibility
   names/help, error text, or status labels; an accessibility contract note ("value hidden")
   accompanies entry widgets.
4. **Clipboard policy.** The library never copies a secret to the clipboard on its own;
   copy/paste on secret fields is an explicit application decision (and a documented risk).
5. **Deletion UX.** Delete is idempotent at the API level but reports accurately (deleted /
   not-found), and destructive flows use the existing confirm-dialog vocabulary
   (`Ui::show_confirm_dialog`, B-032).
6. **Prompt passthrough.** Where the OS prompts (Keychain unlock/consent, Keyring unlock), the
   library must not try to suppress or bypass it; the prompt is surfaced as the operation's
   observable behavior, with a typed error on denial.

## 7. Test strategy

- **Mock provider - tests only, provably so.** An in-memory provider implemented in the test
  configuration (Mock backend lane / test fixture), never selectable as a production fallback.
  The spike must prove the gating mechanism (dependency/feature boundary, not a runtime flag),
  and Mock capability fixtures must cover: available, unavailable, locked, denied, not-found.
- **Contract tests (headless, CI-default):** store/retrieve/delete round-trip; not-found is a
  normal `None`; unavailable is typed `UnsupportedCapability`; delete of a missing item is
  accurate; no fallback under any injected provider failure.
- **Redaction tests:** `Debug`/`Display`/error strings/panic messages of every public type never
  contain fixture secret material (assert on the fake value's bytes in formatted output).
- **Zeroization contract tests:** hold the wrapper, drop it, and assert the *contract* (no
  copies exposed, redacted output, drop semantics documented). Honest limit, recorded: safe
  Rust cannot portably prove memory erasure; tests assert API semantics, and the review notes
  the residual risk.
- **Platform smoke lanes (gated, CI/platform-bound):** Win32 Credential Manager round-trip on
  the Windows lane; Secret Service round-trip on the Linux lane *where a keyring daemon is
  available* (if CI cannot provide one, record the exclusion rather than papering over it);
  Keychain round-trip on the macOS lane with the documented prompt behavior. Each lane states
  exactly what it could not run (the `docs/quality/safety-evidence.md` convention).
- **Security review artifact.** The entry gate: a review that walks sections 3-5 against the
  chosen provider crate(s) and the concrete design; its findings are recorded, and acceptance
  is required before implementation starts.

## 8. Options and recommendation

| Option | Shape | Trade-offs |
|---|---|---|
| **A. Bespoke per-platform FFI in the library** | Direct Win32/D-Bus/Security.framework calls in backend/shared code. | Three security-critical FFI implementations to own and review forever; imports unsafe surface into the shared core (violating the current safety posture); highest maintenance. Rejected. |
| **B. Thin optional capability over a reviewed provider crate (recommended)** | A small safe-Rust surface (`store/retrieve/delete` + capability report) delegating to one reviewed crate (or one per platform behind a single internal trait), feature-gated (`secret-store` class), with the Mock provider for tests only. | Keeps FFI out of this repository; one reviewable dependency; matches the research recommendation ("application example using a mature credential-store crate and capability errors"); the library still owns the rules (redaction, no fallback, capability semantics). Costs: dependency selection/review effort; provider behavior differences must be documented. |
| **C. Application-pattern only** | Ship no library capability; document the composition pattern with an external crate in `apps/native-gui-examples/examples/common`. | Zero library risk; but every app re-rolls redaction/zeroization/fallback rules, and the audit's `secretstore` example stays unported. Acceptable fallback **only if** no provider crate passes review (see kill criteria). |
| **D. Defer** | Status quo (book already says "no keychain yet"). | Honest but leaves an ever-green gap for auth-bearing apps; not recommended given a bounded shape exists - provided the review gate holds. |

**Recommendation: Option B, gated.** Bounded surface as in section 5; rules in sections 4 and 6
are normative; the security review (section 7) is the entry gate and may veto any part. If the
review cannot clear a provider crate per section 9, fall back to Option C (documented pattern,
no library API) rather than improvising.

## 9. Gates and kill criteria

**Entry gate:** a security review accepts the threat model (section 3), rules (sections 4, 6),
provider mapping (section 5), and the chosen crate(s) - license/maintenance/security posture
included - before any implementation row starts.

**Kill criteria:**

- **Kill (to Option C)** if no provider crate passes review on all three platforms, or if the
  chosen path requires unsafe FFI in the shared core.
- **Kill the capability** if "no plaintext fallback, no silent no-op" cannot be enforced
  structurally (e.g. a provider design that cannot distinguish failure from success).
- **Kill the example** if masked-input behavior (echo modes) is not available or explicitly
  scoped - no demo may invite typing secrets into a visible field.
- **Kill the Rust 1.0 timing**: none needed - this is not on the v1 critical path; it proceeds
  only when the review and a lane are both available.

**Acceptance criteria for this record:** this document exists and is referenced from the B-174
result row; the audit row's condition ("threat model and zeroization rules first") is satisfied
by the model and rules above; no code, dependency, or example is added by this decision.

## 10. Consequences

- The book's ch-16 line ("this library does not ship a keychain yet") remains true until an
  implementation lands; when it does, the book, widget-reference-adjacent docs, and the claim
  ledger need updates in the same change (book-update skill).
- Adopters get either a small reviewed capability (Option B path) or a documented composition
  pattern (Option C path); in neither case does the library ever persist secrets in plaintext
  or pretend a store exists.
- `UnsupportedCapability` semantics widen to credential access on platforms/runtimes without a
  store; capability reporting makes that honest and testable.

## 11. Open questions

1. **Provider crate selection** - one umbrella crate vs per-platform crates: decide in the
   review with maintenance/security evidence; no crate is endorsed by this document.
2. **Secret type ownership** - does the wrapper live in the shared core (`src/` safe Rust) or
   beside the provider module? Leaning shared core; confirm during review.
3. **Echo-mode dependency** - B-268-class password input work must land before any interactive
   secret-entry example; track the dependency explicitly.
4. **Prompt UX** - per-platform prompt frequency/consent differences need a short support
   matrix so applications can set expectations (and tests can assert the right typed errors).
5. **Roaming/sync semantics** (Windows credential roaming, iCloud Keychain) - documentation
   item, not a contract item; never claim cross-device sync.

## 12. References

- `docs/audits/wxwidgets-sample-audit.md` - `secretstore` row and capability register entry (B-174).
- Internal wxWidgets upstream samples research catalog (2026-09-12; no longer kept in the repo) -
  `secretstore` sample scope (fail explicitly without a native backend); recommendation 12
  ("application example using a mature credential-store crate and capability errors, not as a
  mandatory GUI backend method").
- `book/part-2-building-applications/ch-16-persistence-settings.md` - "no keychain yet" rule.
- `docs/quality/safety-evidence.md` - safety boundary and lane evidence conventions.
- `crates/native-gui-core/src/error.rs` (`UnsupportedCapability`), `crates/native-gui-core/src/advanced.rs` + `docs/spikes/advanced-control-architecture-rfc.md`
  (optional capability pattern), `crates/native-gui-core/src/ui.rs` (confirm dialogs).
