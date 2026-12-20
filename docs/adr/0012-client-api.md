# ADR 0012. A public API for Messenger and third-party clients

Accepted for 0.8.0. Extends [ADR 0009](0009-bridge.md) and preserves [ADR 0003](0003-independent-clients.md).

## Context

Developers need a way to reuse account and verification behavior without studying engine internals. Messenger must consume the same contract. The owner chose one repository with Flutter in `client/`.

## Decision

Keep the engine, [public API](../API.md) and Messenger together. Version `lotsofus-api` independently. Build it without Flutter. Rust v1 owns session creation, backup state, recovery input handling, public identifiers, nickname previews, record inspection and error classification. Keep protocol logic in the engine.

Messenger uses a typed Dart port. Only its native adapter accesses generated bindings. The bridge depends on the public API. Enforce dependency boundaries in CI. Other runtimes can launch the optional private process using the same Rust operations. Exercise it with Node.js and Python. Continue publishing independent protocol profiles and vectors.

## Alternatives and consequences

Separate repositories would require coordinated releases for changes spanning the adapter and API. Direct engine calls would expose internal types. A mandatory network service would introduce authentication, deployment and availability requirements. In-process calls suit mobile builds. Private pipes require a trusted parent and careful handling of secret copies.

The first version covers current client features. Future storage, messaging and networking operations require documented API additions and contract tests before use by Messenger. The console node and simulator remain engine consumers. No account, LOT, block or network migration is required.
