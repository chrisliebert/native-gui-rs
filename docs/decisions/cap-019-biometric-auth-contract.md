# CAP-019 contract: biometric and credential authentication prompts

- **Backlog row:** B-172 (CAP-019), lane L14 (cap-contracts-c) of the 2026-09-28 wave-16 concurrent dispatch.
- **Status:** **design contract landed 2026-09-28 - implementation NOT started.** This document
  is the acceptance contract an implementation row must satisfy. No API named in section 3 exists
  in `src/` yet unless section 2 explicitly records it as shipped.
- **Sources read:** `docs/decisions/cap-021-secret-store.md` (secret store & credential access, threat
  model, zeroization), `docs/decisions/cap-018-modal-progress-cancel-contract.md` (modal ownership,
  cancellation semantics), `docs/decisions/cap-008-extended-windows-contract.md` (transient window ownership),
  `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `crates/native-gui-core/src/async_ui.rs` (`TaskToken`, `UiProxy`), `crates/native-gui-core/src/error.rs`
  (`UnsupportedCapability`), `crates/native-gui-mock/src/lib.rs`, `docs/backlog.md` (B-172, B-174).

## 1. Problem statement

Modern desktop security workflows—such as unlocking a password vault, approving a cryptographic signing
operation, accessing credential stores (CAP-021), or confirming an administrative setting change—demand
**hardware-backed user authentication**.

Users expect platform-native verification flows:
- macOS **Touch ID** or **Apple Watch** authorization via `LocalAuthentication`;
- Windows **Windows Hello** (fingerprint, facial recognition, or PIN) via `UserConsentVerifier`;
- Linux **Polkit** or **PAM** agent authentication dialogs.

Currently, `native-gui` has:
1. **No biometric or secure user verification surface.** Applications wanting to verify user identity
   are forced to build custom in-window password text boxes. Custom password boxes cannot access secure
   enclaves, biometrics, hardware security keys, or system-managed PIN verification.
2. **No standardized prompt lifecycle.** Native authentication prompts are asynchronous, can be cancelled
   by the user, can fall back from biometrics to system passwords/PINs, or can fail when attempts are
   exhausted. There is no unified model for these states.
3. **No threat model for in-process authentication.** An ad-hoc FFI binding risks exposing sensitive
   credentials in memory or blocking the GUI thread during slow biometric sensor reads.

This contract specifies a zero-external-dependency, default-deny biometric and credential authentication
contract that maps directly to OS-provided secure verification dialogs with full Mock determinism.

## 2. Source audit - what exists today (verified symbols)

| Area | Exists today | Where |
|---|---|---|
| Secret storage & credentials | CAP-021 contract (threat model, zeroization, provider mapping for Credential Manager/Secret Service/Keychain) | `docs/decisions/cap-021-secret-store.md` |
| Asynchronous task / worker bridge | `UiProxy`, `TaskEvent`, `TaskToken` (`cancel`, `is_cancelled`), `Ui::drain_task_commands` (B-149) | `crates/native-gui-core/src/async_ui.rs`, `crates/native-gui-core/src/ui.rs` |
| Window ownership & modals | `Ui::show_confirm_dialog` (monotonic token), `UiEvent::DialogResponse`, CAP-018 modal progress contract | `crates/native-gui-core/src/ui.rs`, `crates/native-gui-core/src/events.rs`, `docs/decisions/cap-018-modal-progress-cancel-contract.md` |
| Structured error contract | `GuiError::UnsupportedCapability(String)`, `GuiError::Backend(String)` | `crates/native-gui-core/src/error.rs` |
| Mock inspection & state injection | `MockBackend` records calls and supports scripted responses (e.g. `confirm_requests`) | `crates/native-gui-mock/src/lib.rs` |
| Biometric verification | **Not shipped.** No biometric API exists in `src/`. | — |

## 3. Contract vocabulary (proposed - validated at implementation)

The biometric and credential prompt surface is declared in a portable module (`src/auth.rs`):

```rust
/// Capabilities report for biometric and system credential authentication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BiometricCapabilities {
    /// Host supports biometric verification (fingerprint, facial recognition).
    pub biometrics_available: bool,
    /// Host supports falling back to the user's OS account password or device PIN.
    pub device_credential_fallback: bool,
    /// Host supports custom rationale / reason strings displayed inside the native prompt.
    pub custom_prompt_reason: bool,
    /// Host prompt can be attached modally to a parent native window handle.
    pub modal_window_binding: bool,
}

impl BiometricCapabilities {
    pub const fn none() -> Self {
        Self {
            biometrics_available: false,
            device_credential_fallback: false,
            custom_prompt_reason: false,
            modal_window_binding: false,
        }
    }

    pub const fn all() -> Self {
        Self {
            biometrics_available: true,
            device_credential_fallback: true,
            custom_prompt_reason: true,
            modal_window_binding: true,
        }
    }
}

/// Parameters for initiating an authentication prompt.
#[derive(Debug, Clone)]
pub struct AuthPromptOptions {
    /// Human-readable explanation presented in the OS prompt dialog (e.g. "Unlock your password vault").
    pub reason: String,
    /// Whether the prompt allows fallback to system PIN / OS account password.
    pub allow_fallback: bool,
    /// Optional parent window to which the prompt should be modal.
    pub owner_window: Option<WidgetId>,
}

/// The outcome of an authentication prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthResult {
    /// Authentication succeeded.
    Success { method: AuthMethod },
    /// The user explicitly dismissed or cancelled the prompt.
    Cancelled,
    /// Authentication failed (e.g. unrecognized biometric, incorrect PIN).
    Failed { attempts_exhausted: bool },
    /// Hardware or service error (e.g. biometric daemon unavailable).
    Error(String),
}

/// The specific mechanism that satisfied authentication.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AuthMethod {
    /// Fingerprint verification (Touch ID, Windows Hello Fingerprint, fprintd).
    BiometricFingerprint,
    /// Facial recognition (Windows Hello Face).
    BiometricFace,
    /// Device PIN or system account password.
    DeviceCredential,
}
```

### Typed Refusal Identifiers

When an authentication operation is attempted on an unsupported backend, `GuiError::UnsupportedCapability(id)`
is returned with one of the following stable identifiers:

- `"auth_biometrics"`: Biometric hardware is unavailable, unconfigured, or unsupported.
- `"auth_device_credential"`: Device PIN / system password fallback prompt is unsupported.
- `"auth_prompt_modal"`: Window-modal binding of the authentication prompt is unsupported.

## 4. Key architectural & behavioral specifications

### 4.1 Default-deny security model and zero raw biometric exposure

1. **Zero template access:** The library and calling application NEVER receive biometric templates,
   facial hashes, or raw sensor data. All biometric matching occurs exclusively within the hardware
   secure enclave (Apple Secure Enclave, Windows TPM / Virtualization-Based Security, Linux kernel driver).
2. **Boolean assertion boundary:** The library only receives an assertion outcome from the operating
   system (`Success`, `Cancelled`, or `Failed`).
3. **Default-deny:** If any step fails, if the user cancels, or if the hardware enters a lockout state,
   the outcome must be strictly `AuthResult::Failed` or `AuthResult::Cancelled`. No positive authorization
   is ever assumed or synthesized.

### 4.2 Non-blocking event integration

Because biometric prompts require physical user interaction that may take several seconds:
- Calling `Ui::prompt_authentication(options, callback)` accepts a completion callback that receives
  `AuthResult` on the UI thread without blocking the main event pump.
- The underlying backend dispatches the OS prompt on a dedicated helper thread or uses native async
  mechanisms (e.g. `LAContext evaluatePolicy:localizedReason:reply:` on macOS, `IAsyncOperation<UserConsentVerificationResult>`
  on Windows), posting a synthesized `UiEvent::UserAuthenticated { result }` back into the event loop.

### 4.3 Window ownership and modal arbitration

If `options.owner_window` is provided:
- On macOS, the prompt centers over or acts as a sheet relative to the target `NSWindow`.
- On Windows, the `HWND` of the owner window is passed to `UserConsentVerifierInterop` so the prompt
  maintains modal focus over the application window.
- If the owner window closes while the prompt is active, the prompt is immediately cancelled with
  `AuthResult::Cancelled`.

### 4.4 Deterministic Mock semantics

`MockBackend` provides deterministic simulation for test suites:
```rust
impl MockBackend {
    pub fn auth_capabilities(&self) -> BiometricCapabilities;
    pub fn set_auth_capabilities(&mut self, caps: BiometricCapabilities);
    pub fn recorded_auth_prompts(&self) -> Vec<AuthPromptOptions>;
    pub fn script_next_auth_result(&mut self, result: AuthResult);
}
```
- Test cases can script expected outcomes (`Success`, `Cancelled`, `Failed { attempts_exhausted: true }`).
- Tests can verify that `allow_fallback` and `reason` strings are correctly forwarded.
- Refusal tests verify that requesting biometrics when `biometrics_available: false` returns
  `GuiError::UnsupportedCapability("auth_biometrics")`.

## 5. Per-backend support matrix

`T` = implementation target, `G` = typed gate, `-` = structurally unavailable.

| Capability | Mock | Win32 | GTK4 (Linux) | Cocoa (macOS) |
|---|---|---|---|---|
| `biometrics_available` | T | T (`UserConsentVerifier`) | G / T (`fprintd` / PAM)* | T (`LAContext canEvaluatePolicy:`) |
| `device_credential_fallback` | T | T (`UserConsentVerifier`) | T (`polkit` / `pkexec` agent) | T (`kLAPolicyDeviceOwnerAuthentication`) |
| `custom_prompt_reason` | T | T (`message` parameter) | T (`action_id` / Polkit message) | T (`localizedReason:`) |
| `modal_window_binding` | T | T (`UserConsentVerifierInterop`) | G (Polkit dialog is session-modal) | T (`NSWindow` parenting) |

*\*Note on Linux GTK4:* Desktop Linux typically delegates biometric enrollment to `fprintd` and system
authorization to `polkit-1` (via D-Bus `org.freedesktop.PolicyKit1.Authority`). If no Polkit agent or
biometric daemon is registered, the GTK4 backend reports `biometrics_available: false` and cleanly
gates to `auth_biometrics`.

## 6. Honesty rules and error contract

1. **No simulated password dialogs.** The library must never render a mock password entry box inside an
   ordinary window to simulate an OS prompt. All authentication prompts must come from the genuine OS
   security authority.
2. **Capability honesty.** If the host machine lacks a fingerprint reader, Face ID/Windows Hello camera,
   or configured PIN, `biometrics_available` must be `false`.
3. **No blocking event pumps.** The backend must never execute a synchronous blocking loop on the UI
   thread that stalls window repainting or user input while waiting for biometric verification.

## 7. Implementation plan (Mock first)

- **Phase 1: Shared vocabulary & Mock implementation.**
  - Add `src/auth.rs` with `BiometricCapabilities`, `AuthPromptOptions`, `AuthResult`, `AuthMethod`.
  - Add `Backend::biometric_capabilities` and `Backend::prompt_authentication`.
  - Implement full Mock state recording and scripted results.
  - Add unit tests in `crates/native-gui/tests/functional_flow.rs` proving success, cancellation, and refusal paths.
- **Phase 2: macOS Cocoa implementation.**
  - Link `LocalAuthentication.framework`.
  - Check `[LAContext canEvaluatePolicy:LAPolicyDeviceOwnerAuthenticationWithBiometrics:error:]`.
  - Prompt via `[LAContext evaluatePolicy:localizedReason:reply:]` and translate reply block on the main queue.
- **Phase 3: Windows Win32 implementation.**
  - Query `UserConsentVerifier::CheckAvailabilityAsync()`.
  - Request consent via `RequestVerificationAsync(message)`.
  - Bind owner window via `IUserConsentVerifierInterop`.
- **Phase 4: Linux GTK4 implementation.**
  - Connect to Polkit Authority via D-Bus (`zbus` or glib `GDBusConnection`).
  - Request system authorization. Map agent cancellation and dismissal to `AuthResult::Cancelled`.

## 8. Acceptance criteria (traceable to B-172)

1. `BiometricCapabilities` accurately reflects host platform biometric availability.
2. `AuthPromptOptions` allows passing a custom reason string and fallback policy.
3. `AuthResult` distinguishes between `Success` (with `AuthMethod`), `Cancelled`, and `Failed`.
4. In headless test runs, `MockBackend` records all prompt invocations and allows scripting outcomes.
5. Unsupported capability requests return typed errors: `"auth_biometrics"`, `"auth_device_credential"`,
   `"auth_prompt_modal"`.
6. No raw secrets or biometric data are handled or stored by `native-gui`.

## 9. Boundaries (explicitly out of scope)

- **Biometric enrollment:** Enrolling new fingerprints or training facial recognition models is the
  sole responsibility of the OS settings; the library provides no enrollment API.
- **Custom credential hashing / storage:** Secure storage of passwords and tokens is governed by the
  CAP-021 secret store contract, not the authentication prompt.
- **WebAuthn / FIDO2 hardware token negotiation:** FIDO2 WebAuthn ceremony exchanges are out of scope
  for standard OS GUI prompts and belong to specialized cryptographic crates.
- **Multi-factor SMS/TOTP challenge dialogs:** Third-party 2FA/MFA flows belong in application-level
  forms, not native OS biometric prompts.

## 10. Open questions and risks

1. **Linux Polkit dependency surface.** D-Bus communication with Polkit can be handled via lightweight
   glib bindings in GTK4 without adding large external crates. The implementation must ensure headless
   or minimal Linux test runners do not panic when D-Bus is absent.
2. **WinRT / Windows App SDK compatibility.** On Windows 10/11, `UserConsentVerifier` is standard in
   WinRT. The implementation should verify whether older Windows 10 versions require special interop
   initialization.
3. **App Store & Sandboxing permissions.** On macOS, apps utilizing Touch ID generally do not require
   special entitlements for basic `LocalAuthentication`, but must declare a valid reason string.
