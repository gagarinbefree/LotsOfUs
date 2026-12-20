# ADR 0008. Reproducible synchronization tests

Accepted for 0.6.0.

## Context

After a partition, two peers can legitimately retain different sets. Equal counts cannot prove equality. Test UTC time, request and response loss, duplicates and per-peer retention reproducibly.

## Decision

The [simulator](../../simulator/README.md) runs 10 to 1000 replicas in one process with separate disk archives. Each group holds a complete copy of its local journal. Archive nodes form the only bridge. Other nodes retain all history or 1, 7 or 30 days.

Pause Tokio time and advance it explicitly. Break delivery ties by sequence. Seeded ChaCha8 controls only transport faults. Compare two journals of fixed signed blocks. Original key generation remains random.

Events carry actual sync v1 requests, replies and publication bytes. A lost reply ends an attempt without advancing that request. The next round repairs gaps with the ordinary `Pull`. After midnight calculate expected hashes independently from known ages. Eight blocks fit one descriptor page. A larger fixture must support pagination.

Build and run only in Docker on Linux. On the owner's workstation use the host from local Git configuration. Other developers use their own Linux machines. Public CI checks the engine, client API, node, interoperability and Flutter. Attach simulation results separately.

## Alternatives and consequences

Separate processes exercise real transports with less repeatable order. Keep separate-process libp2p tests. A simplified archive could hide pruning and validation errors. Temporary files consume memory and open descriptors. The simulator requires no migration, protocol change or third-party client dependency.
