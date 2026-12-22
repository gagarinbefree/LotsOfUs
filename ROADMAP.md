# LotsOfUs roadmap

LotsOfUs 0.28.0 suspends hidden screen timers and spaces idle Android notification checks. The temporary Flutter Web client continues to use [Client API 1.10.0](docs/API.md#browser-sessions).

## First checkpoint

Synthetic tests cover registration, identity recovery and reading recent incoming and outgoing records on a clean instance. The archive stores bytes without participant private keys. Checks cover independent devices, a different phrase, modified signed fields, two-way exchange and an [independent implementation](docs/CLIENTS.md). Physical device trials, field tests on filtered networks and long-duration battery testing remain open.

## Milestones

| Stage | Acceptance criteria and progress |
|---|---|
| 3. Storage, complete | Reopen intact [LOT v1](docs/LOT.md) records, skip a torn tail and rebuild offsets in memory. Run shared contracts in memory and on disk. |
| 4. P2P, local | Three loopback processes passed [profile v1](docs/P2P.md). A receiver fetched missing data from a third node while the sender was offline. Rejoined partitions converged. QUIC and GossipSub passed separate checks. |
| 5. History, local | A [90-day scenario](docs/adr/0007-history.md) fetched 7 records, then another 23 and 60. Shortening kept 7 days locally and 90 at the archive source. Messenger exposes the same preference in 0.13.0. |
| 6. Simulator, complete | The [Linux Docker scenario](simulator/README.md) covers UTC rollover, partitions, reordering and loss. With seed 42 and 20% loss, 10, 100 and 1000 nodes converged in 20, 21 and 25 rounds. The negative control detected permanent isolation. |
| 7.0. Bridge, complete | [Windows and Android bridge](docs/adr/0009-bridge.md), native nickname validation, binary data and error tests. |
| 7.1. Registration, in memory | [Local session](docs/adr/0010-registration.md), warning, separate 24-word display, hiding on blur and public identity after confirmation. |
| 7.2. Recovery, in memory | [24-word recovery](docs/adr/0011-recovery-ui.md) retains the account ID and creates a fresh journal without a network or nickname. |
| Client API, implemented in 0.8.0 | [Public boundary](docs/adr/0012-client-api.md) for existing client operations, typed Messenger adapter and contract tests with other languages. |
| Device continuity, implemented in 0.9.0 | [Protected local storage](docs/adr/0013-device-storage.md) after confirmation or recovery. Test saving, reopening both identifiers, conflicts, corruption and explicit removal. The registration, save, reopen, forget and recovery flow passed on the Android 15 emulator (API 35, x86_64) in 0.10.0. Physical-device validation is pending. |
| Archive sessions, implemented in 0.10.0 | [Verify the device chain](docs/adr/0014-archive-session.md) after reopening. Test lock contention, partial history, conflicts, older copies, retention and signed block exchange across clients. |
| Local messaging, implemented in 0.11.0 | Verify contact cards, store signed text, reopen participant history and request earlier pages. Test duplicate recovery, stale writers and two-way exchange with the JavaScript codec. |
| Direct peers, implemented in 0.12.0 | Start, inspect, dial and stop a [session listener](docs/adr/0016-session-network.md). Test bidirectional exchange between separate processes and catch-up on reconnect. |
| Session controls, implemented in 0.13.0 | [Retry pinned peers, refresh active views and set local history](docs/adr/0017-foreground-sync.md). Verify real stream interruption, a protected expired checkpoint and restoration from a complete peer. |
| Next client work | Test network changes and safe recovery on physical devices. Expand screen reader, battery, long-running background and reading position tests on physical devices. |
| 8. Standalone node, implemented in 0.14.0 | [Configured node](node/README.md) for Linux, Windows and Docker with restart checks. |
| 0.15.0, implemented | Opt-in LAN discovery and bootstrap. |
| 0.16.0, implemented | Relay circuits, NAT traversal and direct connection upgrades. |
| 0.17.0, implemented | Android foreground service and notifications. |
| 0.18.0, implemented | Network history retrieval after phrase recovery. |
| 0.19.0, implemented | Blocked paths and partition tests. |
| 0.21.0, implemented | [Flutter PWA and encrypted file exchange](docs/adr/0023-browser.md), signed Android packages and release archives. |
| 0.20.0, implemented | [Messenger navigation](docs/adr/0022-messenger.md), conversations, contacts and settings. |
| 0.22.0, implemented | [Native LOT commits](docs/adr/0024-archive-writes.md), simulated storage exhaustion, interrupted writes and recovery checks. |
| 0.23.0, implemented | [Streaming replay](docs/adr/0025-streaming-replay.md), compact positions and memory checks with large and small frames. |
| 0.24.0, implemented | [Stalled peer recovery](docs/adr/0026-stalled-peers.md) with an unavailable bootstrap peer, a silent interruption during history transfer and two-way catch-up across independent processes. |
| 0.25.0, implemented | Listener statistics and sync progress. |
| 0.26.0, implemented | Local trusted peer lists. |
| 0.27.0, implemented | Bound repeated inventory traffic. |
| 0.28.0, implemented | Reduce idle Android polling. |
| 0.29.0, planned | Improve recovery across blocked routes. |
| 0.30.0, planned | Integrated load tests. |
| 9. Resilience | Test startup without default peers, LAN connectivity, relays, disk failures, interoperability and simulations at 10, 100 and 1000 peers. Repeat critical flows on real devices. |

Develop the console archive node, simulator and nightly checks alongside the corresponding components. See [platform plans](TECH_STACK.md).
