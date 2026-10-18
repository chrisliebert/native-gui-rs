//! Scripted host for deterministic tests.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::future;
use std::rc::Rc;

use crate::{AppHost, HostCall, HostCapabilities, HostError, HostFuture, HostMode, HostResponse};

/// A host whose responses are queued by operation.
///
/// Every call is recorded in order. When an operation runs out of scripted
/// responses the host returns [`HostError::unsupported`] rather than inventing
/// a result, so a test cannot silently pass on an unplanned call.
#[derive(Clone)]
pub struct MockHost {
    responses: Rc<RefCell<BTreeMap<String, VecDeque<HostResponse>>>>,
    calls: Rc<RefCell<Vec<HostCall>>>,
    mode: HostMode,
    label: Option<String>,
}

impl MockHost {
    /// Creates an empty host in `mode`.
    pub fn new(mode: HostMode) -> Self {
        Self {
            responses: Rc::new(RefCell::new(BTreeMap::new())),
            calls: Rc::new(RefCell::new(Vec::new())),
            mode,
            label: None,
        }
    }

    /// Creates a standalone host.
    pub fn standalone() -> Self {
        Self::new(HostMode::Standalone)
    }

    /// Creates a full-stack host.
    pub fn fullstack() -> Self {
        Self::new(HostMode::FullStack)
    }

    /// Sets the provider label.
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Queues one response for `operation`.
    pub fn script(self, operation: impl Into<String>, response: HostResponse) -> Self {
        self.responses
            .borrow_mut()
            .entry(operation.into())
            .or_default()
            .push_back(response);
        self
    }

    /// Queues a successful JSON response for `operation`.
    pub fn script_json(self, operation: impl Into<String>, response: impl Into<String>) -> Self {
        self.script(operation, Ok(response.into()))
    }

    /// Queues an error response for `operation`.
    pub fn script_error(
        self,
        operation: impl Into<String>,
        code: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        self.script(operation, Err(HostError::new(code, message)))
    }

    /// Returns the calls observed so far, in order.
    pub fn calls(&self) -> Vec<HostCall> {
        self.calls.borrow().clone()
    }

    /// Returns the number of observed calls.
    pub fn call_count(&self) -> usize {
        self.calls.borrow().len()
    }

    /// Clears the recorded calls while keeping queued responses.
    pub fn clear_calls(&self) {
        self.calls.borrow_mut().clear();
    }
}

impl AppHost for MockHost {
    fn capabilities(&self) -> HostCapabilities {
        let mut capabilities =
            HostCapabilities::with_operations(self.mode, self.responses.borrow().keys().cloned());
        capabilities.label = self.label.clone();
        capabilities
    }

    fn invoke(&self, call: HostCall) -> HostFuture {
        self.calls.borrow_mut().push(call.clone());
        let response = self
            .responses
            .borrow_mut()
            .get_mut(&call.op)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| Err(HostError::unsupported(&call.op)));
        Box::pin(future::ready(response))
    }
}
