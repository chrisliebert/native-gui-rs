//! Host invocation context and synchronous test spawner.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use crate::{AppHost, HostCall, HostCapabilities, HostCommand, HostQueue, HostResponse};

/// Platform spawner for host futures.
///
/// The web crate supplies `wasm-bindgen-futures::spawn_local`; tests and
/// standalone synchronous hosts use [`inline_spawn`].
pub type HostSpawn = Rc<dyn Fn(Pin<Box<dyn Future<Output = ()> + 'static>>)>;

/// Context handed to an application event handler.
///
/// `invoke` starts a host call and maps its response into UI commands. The
/// handler returns immediately; the commands are applied by the runner on a
/// later turn.
#[derive(Clone)]
pub struct HostContext {
    host: Rc<dyn AppHost>,
    queue: HostQueue,
    spawn: HostSpawn,
}

impl HostContext {
    /// Creates a context with an explicit spawner.
    pub fn new(host: Rc<dyn AppHost>, queue: HostQueue, spawn: HostSpawn) -> Self {
        Self { host, queue, spawn }
    }

    /// Creates a context for hosts whose futures are already ready.
    ///
    /// This is the right choice for [`LocalHost`](crate::LocalHost),
    /// [`MockHost`](crate::MockHost), and host-side tests. A pending future
    /// panics rather than silently hanging the UI.
    pub fn inline(host: Rc<dyn AppHost>, queue: HostQueue) -> Self {
        Self::new(host, queue, Rc::new(inline_spawn))
    }

    /// Returns the host's capabilities.
    pub fn capabilities(&self) -> HostCapabilities {
        self.host.capabilities()
    }

    /// Returns `true` when the host serves `operation`.
    pub fn supports(&self, operation: &str) -> bool {
        self.host.capabilities().supports(operation)
    }

    /// Returns the UI command queue used by this context.
    pub fn queue(&self) -> &HostQueue {
        &self.queue
    }

    /// Starts `call` and maps its response into commands.
    ///
    /// `map` runs when the host future resolves, on whichever executor the
    /// spawner uses. It must not touch the `Ui`; return [`HostCommand`]s
    /// instead and let the runner apply them.
    pub fn invoke<F>(&self, call: HostCall, map: F)
    where
        F: FnOnce(HostResponse) -> Vec<HostCommand> + 'static,
    {
        let host = Rc::clone(&self.host);
        let queue = self.queue.clone();
        let future = async move {
            let response = host.invoke(call).await;
            queue.extend(map(response));
        };
        (self.spawn)(Box::pin(future));
    }
}

/// Runs a future to completion, panicking if it is pending.
///
/// Used for ready-only hosts on hosts without an async executor. Browser
/// builds use `wasm-bindgen-futures` instead.
pub fn inline_spawn(future: Pin<Box<dyn Future<Output = ()> + 'static>>) {
    let waker = std::task::Waker::noop();
    let mut context = Context::from_waker(waker);
    let mut future = future;
    match future.as_mut().poll(&mut context) {
        Poll::Ready(()) => {}
        Poll::Pending => panic!(
            "native-gui-host: inline_spawn received a pending future; \
             use a platform spawner for asynchronous hosts"
        ),
    }
}
