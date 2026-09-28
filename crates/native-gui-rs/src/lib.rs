//! # Deprecated: `native-gui-rs` is now `nrg`
//!
//! The `native-gui-rs` project has been rebranded to **NRG** (Native Rust GUI).
//! This crate re-exports the complete `nrg` API so existing projects continue
//! to compile seamlessly.
//!
//! Please update your `Cargo.toml` to depend directly on `nrg`:
//!
//! ```toml
//! [dependencies]
//! nrg = "1.0"
//! ```

#![deprecated(
    since = "1.0.0",
    note = "native-gui-rs has been rebranded to nrg v1.0.0. Please update your dependencies to 'nrg = \"1.0\"'."
)]

pub use nrg::*;
