# ADR 0003. Independent clients

Accepted by the owner for all stages.

## Goal

Developers must be able to implement compatible clients using any language or stack from documentation and public fixtures alone, without Flutter, Rust, FFI or reading Messenger source.

## Rules

- The [specification](../../PROTOCOL.md) and versioned profiles define compatibility. Rust is the reference implementation. Other conforming implementations are equal peers. Native types, indexes and Dart bindings are implementation details.
- Describe fields, units, byte order, encodings, limits, signed bytes, algorithm identifiers, errors, unknown versions and compatibility conditions for each implemented layer.
- Publish reproducible synthetic inputs and expected bytes alongside the specification. Exclude real keys and correspondence.
- Verify both directions with independent code in another language. For encrypted records compare verification and decryption results. Fresh randomized ciphertexts may differ.
- Update specifications, versions and tests in the same change. Never silently redefine a released format. Version breaking changes, describe migration and retain reader tests for supported versions.
- Define LOT, synchronization, discovery and transport separately as implemented. Single-block verification alone cannot establish network compatibility.

## Consequences

A second client requires additional CI checks and exposes accidental SDK dependencies. Publication outside the workspace is a separate action.
