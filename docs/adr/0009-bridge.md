# ADR 0009. Typed Flutter and Rust boundary

Accepted for 0.7.0. [ADR 0012](0012-client-api.md) updates the adapter dependency.

## Context and decision

Duplicate editor and registration rules could disagree on Unicode whitespace and length. Future archive operations also need binary data and typed failures.

The [adapter](../../client/rust/src/api.rs) has its own Cargo workspace and lockfile. Its original engine path dependency now points to the public API. The node and simulator need no client tools. flutter_rust_bridge 2.13.0 generates FFI and typed Dart bindings. Commit both sides together and check compatibility on startup.

`preview_nickname` invokes registration validation synchronously without disk, secrets or network. A second operation accepts binary test records and streams verified public names in order until the first error. It never decrypts content. After cancellation the next failed send stops processing.

Load the Windows DLL beside the executable. Gradle packages selected Android ABIs. Block editing when loading fails. Keep the UI in English for every locale and preserve nickname script, case and Unicode composition.

## Alternatives and consequences

Handwritten FFI would require explicit buffer lifetime and error mappings. Dart duplication risks divergent validation. Build and test a native library for each architecture. Generated bindings are internal. The [independent profile](../CLIENTS.md) remains available without Flutter or Rust.
