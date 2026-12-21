//! Versioned, transport-independent client operations for LotsOfUs.
//! Flutter, other native bindings and local tools share this boundary.
/// Optional, explicitly temporary web bindings to Client API v1.
#[cfg(feature = "browser")]
pub mod browser;
/// JSON values shared with the local process adapter.
#[cfg(feature = "browser")]
mod client_json;
pub mod v1;
