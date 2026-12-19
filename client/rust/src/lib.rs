//! Native entry points for the LotsOfUs Flutter client.
/// Typed operations exposed to Dart.
pub mod api;
/// Generated FFI boundary. Keep unsafe glue separate from the safe API.
#[expect(
    clippy::unwrap_used,
    clippy::unimplemented,
    reason = "FRB 2.13 emits codec unwraps and a stub for serializing an input-only StreamSink"
)]
mod frb_generated;
