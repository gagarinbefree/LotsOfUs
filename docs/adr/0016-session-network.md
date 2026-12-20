# ADR 0016. Explicit peer networking on an open archive

Accepted in 0.12.0.

## Context

The [client boundary](0012-client-api.md) must let embedded and independent clients connect without starting the console, opening a second LOT writer or handling private signing material in a transport task.

## Decision

Expose start, status, dial and stop through [Client API 1.4.0](../API.md#peer-network). Keep protocol 0.2, LOT v1 and [P2P v1](../P2P.md) unchanged. The node package exports a Rust transport library. Its console and embedded runners drive the same swarm events, packet validation and inventory protocol. The API owns the embedded runner. Flutter sees only public snapshots and errors.

An open archive owns one mutex-protected replica and at most one network worker. Serialize local writes, checkpoint operations and verified network inserts. Release the lock before waiting on a command or joining the worker. The worker receives signed bytes and access to the replica. The session retains device keys and participant decryption. Network inserts do not advance the saved signing checkpoint. Reconcile before signing. Archive status reports the most recent local chain check.

Keep the listener off until explicitly started. Default to IPv4 loopback on a random TCP port. Generate a fresh transport ID at startup. A dial requires a concrete address and peer ID. Never advertise via mDNS from Messenger. Close the worker on stop, detached storage, logout or process shutdown. Discard addresses at shutdown.

## Consequences

The [send reservation](0015-local-messaging.md) precedes publication. A missed announcement is repairable by inventory exchange. Connections expose retained signed records across all journals. Clients refresh views explicitly and cannot infer delivery from a local commit. The client's serving window follows saved UTC policy without pruning files. The CLI retains responsibility for explicit history configuration and cleanup.

This introduces libp2p dependencies in host and mobile API builds. Keep the bridge dependency restricted to the public API and verify the host and packaged libraries separately. A stopped client needs another explicit connection to fetch more history.
