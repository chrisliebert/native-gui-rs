//! In-process host implementation.

use std::collections::BTreeMap;
use std::future;

use crate::{AppHost, HostCall, HostCapabilities, HostError, HostFuture, HostMode, HostResponse};

/// A host operation implemented in-process.
pub type LocalHandler = Box<dyn Fn(&str) -> HostResponse + 'static>;

/// Standalone host backed by closures.
///
/// This is the pure-browser or single-process desktop implementation. Handlers
/// receive the call's JSON arguments and return JSON text. Any operation not
/// registered is reported as [`HostError::unsupported`].
pub struct LocalHost {
    handlers: BTreeMap<String, LocalHandler>,
    label: Option<String>,
    mode: HostMode,
}

impl LocalHost {
    /// Creates an empty standalone host.
    pub fn new() -> Self {
        Self {
            handlers: BTreeMap::new(),
            label: None,
            mode: HostMode::Standalone,
        }
    }

    /// Registers one operation.
    pub fn with_operation<F>(mut self, operation: impl Into<String>, handler: F) -> Self
    where
        F: Fn(&str) -> HostResponse + 'static,
    {
        self.handlers.insert(operation.into(), Box::new(handler));
        self
    }

    /// Sets the provider label reported by [`AppHost::capabilities`].
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Marks the host as full stack.
    ///
    /// Use this for a local adapter that fronts remote state (for example a
    /// local cache that also calls a BFF). Plain in-process hosts should stay
    /// [`HostMode::Standalone`].
    pub fn with_mode(mut self, mode: HostMode) -> Self {
        self.mode = mode;
        self
    }

    /// Returns the registered operation names.
    pub fn operations(&self) -> impl Iterator<Item = &str> {
        self.handlers.keys().map(String::as_str)
    }
}

impl Default for LocalHost {
    fn default() -> Self {
        Self::new()
    }
}

impl AppHost for LocalHost {
    fn capabilities(&self) -> HostCapabilities {
        let mut capabilities =
            HostCapabilities::with_operations(self.mode, self.handlers.keys().cloned());
        capabilities.label = self.label.clone();
        capabilities
    }

    fn invoke(&self, call: HostCall) -> HostFuture {
        let response = match self.handlers.get(&call.op) {
            Some(handler) => handler(&call.args),
            None => Err(HostError::unsupported(&call.op)),
        };
        Box::pin(future::ready(response))
    }
}
