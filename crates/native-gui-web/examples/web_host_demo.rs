//! Host-service demo entry point.
//!
//! Build with the opt-in `host` feature:
//!
//! ```console
//! cargo build --target wasm32-unknown-unknown -p native-gui-web \
//!   --features host --example web_host_demo
//! ```
//!
//! The runnable browser page is [`web/host.html`](../web/host.html); it installs
//! either a local JS host or an MCP adapter on `window.nativeGuiHost` before
//! calling [`native_gui_web::host::start_web_host_demo`].

#[cfg(target_arch = "wasm32")]
fn main() {
    native_gui_web::host::start_web_host_demo().expect("start the host-service demo");
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    println!("web_host_demo: build for wasm32 with `--features host` and open web/host.html");
}
