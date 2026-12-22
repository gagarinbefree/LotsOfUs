# LotsOfUs architecture

Every participating node can receive, store and relay encrypted records belonging to other accounts. The goal is to keep conversations available across outages and partitions. Volunteer archive nodes have no special authority.

## Components and dependency direction

```text
Messenger screens -> Dart ClientApi -> native adapter -> Rust Client API v1 -> engine
Other applications -> private JSON-RPC process ------> Rust Client API v1 -> engine
Rust clients ----------------------------------------> Rust Client API v1 -> engine
Console node and Linux simulator -----------------------------------------> engine
```

| Location | Responsibility |
|---|---|
| [client/](client/README.md) | Flutter views, state, accessibility, themes and English UI resources |
| [client/rust/](client/rust/) | Typed native adapter for the public API |
| [api/](api/) | Public account and archive sessions, validation results, errors and optional process adapter |
| [core/](core/) | Identity, messages, block verification, storage ports, adapters and synchronization |
| [node/](node/) | Headless node, archive access and real libp2p transport |
| [simulator/](simulator/README.md) | Repeatable experiments with multiple engine instances |
| [interop/](interop/) and [examples/](examples/) | Cross-language checks and client examples |
| [.github/workflows/](.github/workflows/) | Automated checks and builds |

The domain owns block, chain, identity, message and synchronization rules. Use narrow interfaces for clocks, transports, cryptographic operations and storage where environments vary. Run the same contract tests against real adapters and test doubles. The [standalone node](node/README.md) has its own Linux Docker image.

## Client boundary

Core and Messenger share a repository and release process. The [Client API](docs/API.md) has its own version. The Flutter adapter depends on `lotsofus-api`. Only the native adapter imports generated bindings in handwritten Dart. Screens never open LOT files, access engine types or manage keys. [ADR 0012](docs/adr/0012-client-api.md) explains the boundary.

Before enabling input the app loads the [bridge](docs/adr/0009-bridge.md) and checks the API major version. `ClientApi` extends `AccountCore` with version information and signed-record inspection. Registration and [recovery](docs/adr/0011-recovery-ui.md) are asynchronous. `AccountSession` exposes two public identifiers and device disposal. Only [registration](docs/adr/0010-registration.md) provides the initial backup. The device remains in Rust. After confirmation or recovery, users can opt in to [protected device storage](docs/adr/0013-device-storage.md). The [network controls](client/lib/network.dart) use the optional `NetworkSession` interface.

[DeviceHome](client/lib/device.dart) uses `DeviceStorage` to check for a saved device. `DeviceSession` exposes save and forget through the typed adapter. The [engine](core/src/identity/vault.rs) alone encodes and verifies private credential records. The native store owns at-rest protection. The UI can keep a temporary session if the platform is unavailable. Reopening preserves the journal. Recovery creates another one. Neither the bridge nor the JSON process exports device or archive keys.

[ArchivePanel](client/lib/archive_panel.dart) requests an [archive session](docs/adr/0014-archive-session.md) for a saved device. The client supplies a private directory. The API owns the lock, history policy and scan results. The engine verifies the device journal against its checkpoint. Clients see counters, a continuity state and the last trusted position. They can import and read signed bytes through the same public API. The session optionally starts a [private libp2p worker](docs/adr/0016-session-network.md) on the same locked replica. The console remains a separate application and must use its own directory.

[Messenger navigation](docs/adr/0022-messenger.md) keeps the attached session above Chats, Contacts and Settings. Public names and account IDs are filtered in memory. [History retrieval](client/lib/retrieve.dart) reuses the saved session, selected history policy and pinned network endpoints. Restoring an account never starts a listener by itself.

The optional `ReconnectSession` schedules pinned retries through Rust. `HistorySession` reads and applies the archive policy. Visible conversation routes poll the archive snapshot and reload only on change. See [ADR 0017](docs/adr/0017-foreground-sync.md).

## Message lifecycle

[Local messaging](docs/adr/0015-local-messaging.md) implements creation, reading and history in Messenger. The [public API](api/src/v1/messages.rs) owns participant filtering and public address book access. Rust Core owns the signed write, checkpoint and storage. Flutter uses `MessagingSession`. The API and CLI reuse the [node transport library](node/src/lib.rs). The worker announces committed messages and handles peer inventory exchange without receiving device keys.

1. Validate input and encrypt the message for the participants.
2. Sign one block on the sending device chain. Reserve that exact encrypted record for a saved device. Report local persistence after syncing LOT, updating the in-memory table and verifying the new checkpoint.
3. Announce the record to peers and fetch missing ranges after reconnecting.
4. Verify [format 0.2](PROTOCOL.md) before storage or forwarding. Keep verified records within the local window. Only participants with matching keys can open the message.
5. Distinguish local persistence, transfer to a peer and confirmed recipient delivery in the UI. A peer transfer alone provides no delivery receipt.

## Storage, synchronization and retention

The `Archive` port accepts verified records and reads a journal range newest first. `MemoryArchive` supports testing. `DiskArchive` writes [LOT segments](docs/LOT.md) by UTC day and verifies records while rebuilding an in-memory offset table on open. There is no separate database or disk index. The lock file stores no archive state. Contacts, settings and private keys stay outside the segments. See [ADR 0005](docs/adr/0005-archive.md).

The [streaming reader](docs/adr/0025-streaming-replay.md) orders numeric date and part pairs, then passes one verified frame at a time to the archive. Replay checks signatures, neighbors and dates and incrementally hashes writable tails. The retention pass reuses the same framing code. The index can share identical public participant pairs within a journal. Filtering compares full IDs.

The [native writer](core/src/storage/disk/commit.rs) stages a complete part under the lock, syncs and verifies it, then publishes it in the same directory. Only a confirmed publication advances the index. The active part has an in-memory digest. [ADR 0024](docs/adr/0024-archive-writes.md) describes the space budget, recovery boundaries and compatibility.

[Listener statistics](docs/adr/0027-observability.md) belong to the network worker. Only public, bounded samples cross the API boundary.

The [sync engine](core/src/sync.rs) consumes and emits packets independently of libp2p. `Replica` maintains ordered descriptors for verified entries. Each peer has a `Pull` with a page cursor. The [node adapter](node/src/network.rs) handles QUIC, TCP with Noise and Yamux, mDNS, GossipSub and request correlation. Messenger and the console share this adapter through the public API and the node library. [Stalled connection recovery](docs/adr/0026-stalled-peers.md) correlates a timeout with the current request and the caller's retry list before closing a single connection.

Peers exchange paged inventories across journals, then request missing records. The engine checks signatures and links to available neighbors. Automatic transport selection and signed tip comparison remain planned. See [ADR 0006](docs/adr/0006-p2p.md).

The console calls `Replica::resume` to restore the [local policy](docs/adr/0007-history.md). `Retention` computes a cutoff from the supplied local clock. `Pull` stops there, `Replica` limits incoming and outgoing records, and `DiskArchive` validates old segments before pruning. Embedded sessions attach without deletion. The API handles [local maintenance](docs/adr/0017-foreground-sync.md) separately under the same lock. Messenger applies saved limits on attachment and checks once per minute. Connected sessions restart inventory comparisons when the cutoff changes. Diagnostic reads including `--archive-check` can still see retained damaged parts.

## Simulation and independent clients

The [simulator](simulator/README.md) replaces the network with an event queue and a controlled Tokio clock. Each virtual peer owns its own `Replica` and `DiskArchive` and uses the same `Pull`. An independent check compares each peer's available hash set against the expected subset of eight synthetic blocks. See [ADR 0008](docs/adr/0008-simulator.md).

Clients can also implement the [published protocols](docs/CLIENTS.md) and vectors without Flutter, Rust or FFI. [ADR 0003](docs/adr/0003-independent-clients.md) requires independent interoperability tests for these formats.

## Browser client

The [temporary Flutter Web session](docs/adr/0023-browser.md) calls the public WebAssembly adapter. It shares the message and storage rules of the Rust engine. Only explicit LOT file exchange crosses the device boundary.
