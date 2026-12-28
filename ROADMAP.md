# LotsOfUs roadmap

LotsOfUs 0.82.0 uses [Client API 1.25.0](docs/API.md). Browser sessions remain temporary.

## Recipient controls

[ADR 0037](docs/adr/0037-inbox.md) keeps filtering local. Each stage requires the [quality gates](QUALITY.md). No valid journal is excluded from replication. Activity budgets remain deferred.

| Version | Scope | Acceptance check |
|---|---|---|
| 0.81.0, implemented | Inbox architecture | Classify verified incoming history without mutation. |
| 0.82.0, implemented | Requests | Show requests outside ordinary chats. |
| 0.83.0 | Local decisions | Accept or decline without automatic card or route trust. |
| 0.84.0 | Blocking | Suppress a sender using the authenticated account ID. |
| 0.85.0 | Block list | Review and undo local decisions. |
| 0.86.0 | Privacy | Choose the policy for new senders. |
| 0.87.0 | Mute | Silence individual chats and groups independently. |
| 0.88.0 | Alert bursts | Coalesce repeated background notifications. |
| 0.89.0 | Recovery | Verify restart, restoration and legacy behavior. |
| 0.90.0 | Qualification | Repeat load and network tests with Linux Docker. |

## Limited invitations (0.71.0 to 0.80.0)

This cycle proceeds independently of the pending physical checks for 0.70.0. Native clients now support a [private invitation](docs/INVITATIONS.md#private-invitation-v2) readable by one recipient account, including restored devices. The limit applies to who can open the code. It does not impose a usage count, expiry or activity budget. Existing contact cards and `lots:1` invitations keep their current meaning.

Registration and recovery remain free. A contact invitation must never silently authorize a connection, grant permission to send messages or determine which valid journals a node replicates. Limiting invitations alone cannot bound the volume of signed messages in a fully replicated network.

| Version | Scope | Acceptance check |
|---|---|---|
| 0.71.0, implemented | Define the problem | Distinguish unwanted contact invitations, copied codes and archive flooding. State which cases the proposal addresses. |
| 0.72.0, implemented | Compare limits | Evaluate recipient binding, expiry and local reuse detection. Identify who verifies each limit and which information it exposes. |
| 0.73.0, implemented | Offline behavior | Test the same invitation on disconnected devices, after recovery and with mismatched clocks. Document where a global single-use guarantee is impossible. |
| 0.74.0, implemented | Design review | Record the selected semantics, failure modes and compatibility in an ADR. Defer implementation if the promised limits cannot be enforced. |
| 0.75.0, implemented | Independent clients | Specify the proposed format and compatibility rules. Add accepted and rejected examples and bidirectional tests in a second language. |
| 0.76.0, implemented | Core and public API | Test creation, preview and acceptance through the public API. A failed or cancelled preview must leave contacts and network settings unchanged. |
| 0.77.0, implemented | Messenger | Show the scope of each invitation before sharing or accepting it. Check QR and pasted text against the same rules. |
| 0.78.0, implemented | Recovery and compatibility | Verify behavior across restart, device replacement and older clients. Keep existing contacts, history and ordinary invitations usable. |
| 0.79.0, implemented | Adverse conditions | Exercise copied invitations and network partitions in Linux Docker. Verify that archive replication and catch-up still work. |
| 0.80.0, implemented | Release review | Repeat interoperability, privacy and upgrade checks. Document verified guarantees and outstanding risks before enabling the feature. |

[ADR 0036](docs/adr/0036-invitations.md) records the decision. See the [release review](docs/INVITATIONS.md#release-review) and [quality gates](QUALITY.md).

### Future spam protection work

These ideas have no assigned release. Revisit them separately before implementation.

- **Activity budgets.** Defer allocation, accounting and transfer through invitations. Open questions include initial distribution without a central issuer and conflicting transfers from devices that were offline.
- **Signed permissions.** Evaluate permission to correspond separately from device-local recipient controls.
- **Resource protection.** Evaluate per-account activity limits, traffic and disk limits, local peer scoring, fair scheduling and priority for the user's own conversations. Distinguish authors from relays and historical synchronization from new traffic.
- **Alternative network designs.** Keep independent communities and a network-wide data cap as research topics. Both would require revisiting existing replication assumptions. Proof of work remains outside the current design.

## Reliable connections and device privacy

| Version | Scope | Acceptance check |
|---|---|---|
| 0.61.0, implemented | Automatic connections | Retry temporary startup errors without bypassing consent or restarting a stopped listener. |
| 0.62.0, implemented | Available peer exchange | Distinguish connected routes from untested saved addresses. Share only reviewed choices. |
| 0.63.0, implemented | Route selection | Prefer a working approved path on reconnect while keeping all approved alternatives. |
| 0.64.0, implemented | Offline outbox | Keep pending direct messages across restart without signing a second copy. |
| 0.65.0, implemented | Recovery | Start history retrieval on a healthy new archive with explicit route consent. |
| 0.66.0, implemented | Navigation | Improve chat and contact navigation on small and wide displays. |
| 0.67.0, implemented | Contact verification | Compare account fingerprints and check a scanned card against the expected contact. |
| 0.68.0, implemented | App lock | Require local authentication on supported devices before opening or resuming Messenger. |
| 0.69.0, implemented | Diagnostics | Export a reviewed report without account identifiers, addresses, text or keys. |
| 0.69.1 | App lock fix | Handle a system PIN result delivered before the app regains focus and reject stale results. |
| 0.70.0 | Beta qualification | Repeat full checks including Linux Docker and physical device tests. |

## From alpha to beta

| Version | Scope | Acceptance check |
|---|---|---|
| 0.51.0, implemented | Guided account setup | Review and correct a nickname before creating keys. Preserve explicit backup and storage consent. |
| 0.52.0, implemented | One QR invitation | Review the account and select an address before a one-time connection. |
| 0.53.0, implemented | Network handover | Refresh approved routes after transport changes without restarting a stopped session. |
| 0.54.0, implemented | NAT traversal | Use libp2p AutoNAT and DCUtR on explicitly enabled public listeners. Preserve relay fallback. |
| 0.55.0, implemented | Relay selection | Select a reachable relay from an approved pool and handle failure. |
| 0.56.0, implemented | Optional Kademlia discovery | Require consent and bootstrap from approved contacts. Keep account data out of discovery. |
| 0.57.0, implemented | Group activity | Refresh history, notify privately, preserve drafts and track unread messages. |
| 0.58.0, implemented | Delivery receipts | Distinguish local writes from authenticated recipient acknowledgement. |
| 0.59.0, implemented | Android resource use | Measure idle work and bound retained data while preserving catch-up. |
| 0.60.0, implemented | Public beta preparation | Repeat recovery, interoperability, fault, load and release checks. Document limitations. |

## Network autonomy and everyday messaging

| Version | Scope | Acceptance check |
|---|---|---|
| 0.41.0, implemented | Connect on launch | Review the complete saved list. Revoke on replacement and remain offline without explicit consent. |
| 0.42.0, implemented | Peer address exchange | Share selected addresses only. Inspect received suggestions before saving or connecting. |
| 0.43.0, implemented | Route discovery | Find another reachable route within approved choices when the current route fails. |
| 0.44.0, implemented | Android background sync | Improve notifications and recovery while preserving consent and privacy. |
| 0.45.0, implemented | Material 3 home and chat list | Test compact and wide layouts, navigation and unread state. |
| 0.46.0, implemented | Replies, quoting and copying | Preserve context across restart and interoperate with older clients. |
| 0.47.0, implemented | Encrypted groups | Verify membership, message confidentiality and independent clients. |
| 0.48.0, deferred | Images and file transfers | No attachment implementation or release in this cycle. |
| 0.49.0, implemented | Storage, traffic and energy | Validate measurable improvements with unchanged retention semantics. |
| 0.50.0, implemented | Public alpha preparation | Check recovery, fault handling, builds and published packages. Document limits. |

## Priorities after 0.30.0

Network autonomy and everyday Messenger usability are the priorities. Work on both in the same releases. The first goal is for two people to exchange messages without typing network addresses, keep writing offline and catch up when an approved route becomes available. No central account server, mandatory bootstrap service or always-online participant is required. A first connection still needs a reachable peer or a shared local network.

The table tracks delivery against the agreed plan. Rows without an implementation label remain planned.

| Version | User outcome | Acceptance check |
|---|---|---|
| 0.31.0, implemented | Share one invitation as text. | Preview a verified contact card and optional peer addresses. Saving a contact must never start a connection or implicitly trust an endpoint. Reject malformed input without changing saved data. |
| 0.32.0, implemented | Scan the same invitation as a QR code. | Scanning and pasting yield identical previews. Denying camera access leaves paste available. Exclude credentials and recovery words. |
| 0.33.0, implemented | Start a conversation on shared Wi-Fi without Internet access. | With consent on both devices, exchange messages on an isolated LAN without a public server. Explain when local discovery is unavailable and offer manual connection. |
| 0.34.0, implemented | Reconnect to approved peers without retyping addresses. | Offer a reviewed startup list and a single start action. Retry unavailable peers during the session. Stop cancels retries and reopening stays offline by default. |
| 0.35.0, implemented | Keep chatting through a network change. | Switch between Wi-Fi, offline mode and mobile data. Preserve drafts and reading position, resume authorized connections and verify each signed record appears once. |
| 0.36.0, implemented | Recover when a direct route fails. | Show the active route and try approved alternatives. Test a blocked direct path, a separately authorized relay and rejection of an unexpected peer identity. |
| 0.37.0, implemented | Know what happened to an offline message. | Distinguish local saving, waiting for a peer and synchronization activity. Never infer recipient delivery from a connection or a comparison. |
| 0.38.0, implemented | Find unread conversations after reconnecting. | Count newly readable incoming messages once. Preserve local reading progress across restart and duplicate imports. |
| 0.39.0, implemented | Resume a conversation after an interruption. | Restore drafts safely after a restart and find earlier messages within retained history. Keep private state local and avoid a disk index. |
| 0.40.0, implemented | Validate exchange on two Android emulators. | [Run both apps and a separate archive](docs/ANDROID-JOURNEY.md) with staggered availability. Record catch-up time, duplicates, traffic and virtual charge levels. Physical phones and battery drain remain follow-up checks. |

Keep contact verification, transport identity and [discovery consent](docs/adr/0019-discovery.md) separate. Explain address exposure before sharing routes. A contact alone must work for offline composition. Preserve [local peer preferences](docs/adr/0028-trusted-peers.md) and [alternate route rules](docs/adr/0031-routes.md).

Expose new operations through the [public API](docs/API.md) first. Specify the invitation format for [independent clients](docs/CLIENTS.md) and verify bidirectional exchange in a second language. Continue the [quality checks](QUALITY.md) and platform builds for each release.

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
| 0.29.0, implemented | Alternate pinned routes. |
| 0.30.0, implemented | Integrated load tests. |
| 9. Resilience | Test startup without default peers, LAN connectivity, relays, disk failures, interoperability and simulations at 10, 100 and 1000 peers. Repeat critical flows on real devices. |

Develop the console archive node, simulator and nightly checks alongside the corresponding components. See [platform plans](TECH_STACK.md).
