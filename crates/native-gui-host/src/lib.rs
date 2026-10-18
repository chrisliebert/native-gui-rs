//! Backend-agnostic application host services for Native GUI.
//!
//! An [`AppHost`] is the application's service provider, not a rendering
//! [`Backend`](native_gui_core::ui::Backend). The browser or desktop app keeps
//! its `Ui`, its rendering backend, and its event dispatch; the host answers
//! domain operations such as `orders.list` or `document.save`.
//!
//! This separation is what lets one application run in two deployment modes:
//!
//! - **Standalone** — [`LocalHost`] (or the page's local JS host) answers
//!   synchronously and no network is involved.
//! - **Full stack** — a browser-injected host forwards the same operations to a
//!   BFF or an MCP server. The Rust application does not change.
//!
//! Host calls return a boxed future. A UI handler starts a call and returns;
//! the result is converted into [`HostCommand`] values and applied by the
//! platform runner on a later turn. Handlers never block, and host results are
//! never smuggled through [`UiEvent`](native_gui_core::events::UiEvent): they
//! are task completions, not widget events.
//!
//! # Wire format
//!
//! [`HostCall::args`] and a successful [`HostResponse`] are JSON text. Keeping
//! the ABI string-based means this crate needs no serialization dependency and
//! the same contract works in Rust, JavaScript, a BFF, or an MCP adapter.
//! Applications are free to use `serde_json` at their own boundary.

use std::collections::BTreeSet;
use std::fmt;
use std::future::Future;
use std::pin::Pin;

pub mod context;
pub mod local;
pub mod mock;
pub mod queue;
pub mod runner;

pub use context::{inline_spawn, HostContext, HostSpawn};
pub use local::{LocalHandler, LocalHost};
pub use mock::MockHost;
pub use queue::{apply_host_commands, HostCommand, HostQueue};
pub use runner::{FrameOutcome, HostRunner};

/// A host call result: JSON text on success, a typed error on failure.
pub type HostResponse = Result<String, HostError>;

/// The future returned by [`AppHost::invoke`].
///
/// The future is intentionally not `Send`: browser hosts run on the single UI
/// thread and capture JavaScript handles. Native applications that need to do
/// work off the UI thread should use the existing `UiProxy` command channel and
/// call the host from the UI thread.
pub type HostFuture = Pin<Box<dyn Future<Output = HostResponse> + 'static>>;

/// Which deployment shape the host represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HostMode {
    /// Everything the app needs is available in-process.
    Standalone,
    /// At least one operation is served by a remote host (BFF, MCP, …).
    FullStack,
}

impl HostMode {
    /// Returns the stable lower-case name used by the browser bridge.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standalone => "standalone",
            Self::FullStack => "fullstack",
        }
    }
}

/// Operations the host can serve, plus its deployment mode.
///
/// The UI should gate remote-only actions on [`HostCapabilities::supports`]
/// rather than on a compile-time feature flag. That keeps the same screen
/// usable when the host is absent or a connection drops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCapabilities {
    /// Standalone or full stack.
    pub mode: HostMode,
    /// Operation names the host accepts.
    pub operations: BTreeSet<String>,
    /// Optional human-readable provider label (for example `"local"` or
    /// `"orders-mcp"`). Intended for diagnostics, not authorization.
    pub label: Option<String>,
}

impl HostCapabilities {
    /// Standalone capabilities with no operations.
    pub fn standalone() -> Self {
        Self {
            mode: HostMode::Standalone,
            operations: BTreeSet::new(),
            label: None,
        }
    }

    /// Full-stack capabilities with no operations.
    pub fn fullstack() -> Self {
        Self {
            mode: HostMode::FullStack,
            operations: BTreeSet::new(),
            label: None,
        }
    }

    /// Builds capabilities from a mode and an operation list.
    pub fn with_operations<I, S>(mode: HostMode, operations: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            mode,
            operations: operations.into_iter().map(Into::into).collect(),
            label: None,
        }
    }

    /// Sets the provider label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Returns `true` when `operation` is supported.
    pub fn supports(&self, operation: &str) -> bool {
        self.operations.contains(operation)
    }

    /// Returns `true` when the host serves at least one remote operation.
    pub fn is_fullstack(&self) -> bool {
        self.mode == HostMode::FullStack
    }
}

impl Default for HostCapabilities {
    fn default() -> Self {
        Self::standalone()
    }
}

/// One application-level host operation.
///
/// `op` is a stable name such as `"orders.list"`; `args` is JSON text. The
/// default for [`HostCall::new`] is `{}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCall {
    /// Operation name.
    pub op: String,
    /// JSON-encoded arguments.
    pub args: String,
}

impl HostCall {
    /// Creates a call with empty (`{}`) arguments.
    pub fn new(op: impl Into<String>) -> Self {
        Self {
            op: op.into(),
            args: "{}".to_owned(),
        }
    }

    /// Creates a call with JSON-text arguments.
    pub fn with_args(op: impl Into<String>, args: impl Into<String>) -> Self {
        Self {
            op: op.into(),
            args: args.into(),
        }
    }

    /// Creates a call carrying one integer scalar as `{"value": N}`.
    ///
    /// This is the convention for single-scalar operations. It keeps the wire
    /// format a JSON object (which MCP `tools/call` expects) without pulling a
    /// JSON serializer into this crate.
    pub fn with_value(op: impl Into<String>, value: i64) -> Self {
        Self {
            op: op.into(),
            args: format!(r#"{{"value":{value}}}"#),
        }
    }

    /// Reads the `value` field of a single-scalar call.
    pub fn value(&self) -> Option<i64> {
        Self::value_from_args(&self.args)
    }

    /// Reads the `value` field from JSON-text arguments.
    ///
    /// This is a deliberately small scalar helper, not a general JSON parser.
    /// Applications with richer arguments should use their own serializer.
    pub fn value_from_args(args: &str) -> Option<i64> {
        let args = args.trim();
        let key = "\"value\"";
        let start = args.find(key)? + key.len();
        let rest = args[start..].trim_start().strip_prefix(':')?.trim_start();
        let end = rest.find([',', '}']).unwrap_or(rest.len());
        rest[..end].trim().parse().ok()
    }
}

/// A typed host failure. The message is for humans; `code` is for branching
/// and for mapping MCP/BFF errors at the adapter boundary.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostError {
    /// Stable machine-readable code (for example `"host.unsupported"`).
    pub code: String,
    /// Human-readable detail.
    pub message: String,
}

impl HostError {
    /// Creates an error with an explicit code and message.
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    /// Creates an unsupported-operation error.
    pub fn unsupported(operation: &str) -> Self {
        Self::new(
            "host.unsupported",
            format!("host does not support operation `{operation}`"),
        )
    }

    /// Creates an invalid-argument error.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("host.invalid_argument", message)
    }

    /// Creates a transport or bridge error.
    pub fn transport(message: impl Into<String>) -> Self {
        Self::new("host.transport", message)
    }
}

impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for HostError {}

/// The application service seam.
///
/// Implementations are owned by the UI thread (or the page). A browser host is
/// typically supplied by JavaScript and reached through
/// `native-gui-web::JsHost`; tests use [`MockHost`]; standalone desktop and
/// browser builds use [`LocalHost`].
pub trait AppHost {
    /// Returns the host's mode and supported operations.
    fn capabilities(&self) -> HostCapabilities;

    /// Starts an operation. The returned future resolves with JSON text or a
    /// typed error.
    fn invoke(&self, call: HostCall) -> HostFuture;
}
