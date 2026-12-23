# LotsOfUs protocol 0.2

In 0.52.0 the engine and console node support offline accounts, device bindings, signed blocks, [LOT v1 segments](docs/LOT.md) and [P2P v1](docs/P2P.md). The [independent client profile](docs/CLIENTS.md) specifies normative offsets, cryptographic labels and compatibility rules. See the [vectors](interop/vectors.json). Retention is configurable in Messenger and the console. Session retries and view updates are local controls. Flutter uses [Client API v1](docs/API.md) for local nickname checks, registration, recovery, optional device persistence, local archive verification and [local text messaging](docs/API.md#local-messaging). Reopening local keys preserves the original journal. Restoring from the phrase creates a new one. Local credentials and [device checkpoints](docs/adr/0014-archive-session.md) never enter LOT or P2P. A text body uses UTF-8 with the unchanged 0.2 encryption and framing. The client send limit is 1024 bytes. The [session transport](docs/API.md#peer-network) uses the same P2P v1 profile over direct connections. There has been no independent security audit.

## Goals and scope

Keep conversations possible when public entry points are blocked, traffic is filtered or the network partitions. Each device has its own signed journal. There is no mining, fee, shared block producer or global message queue. Nodes propagate encrypted records even for conversations they do not participate in.

A complete replica aims to obtain every valid record in every known journal within its chosen window. Backfill newly discovered journals over the same period without a per-contact subscription. An isolated node cannot prove it knows all authors, has the latest records or has seen everything peers could provide.

## Retention and storage

Apply one [retention policy](docs/adr/0007-history.md) to the local archive. By default keep all history. A choice of N days includes today and the previous N minus one UTC calendar days. Include the cutoff second. Use the local system clock and signed record timestamps. Never accept a peer's cutoff as your own.

- On shortening, stop requesting expired data. Remove verified old local segments and keep damaged files for diagnosis. There is no message recall or deletion command.
- On expansion, fetch older data. Recovery requires both keys and surviving blocks. No phrase can reconstruct a missing final copy.
- Full archives retain and serve accumulated records indefinitely. Short-window nodes also serve everything available within their windows.
- A period limits depth only. Daily traffic and byte count remain unbounded. Future clients must report gaps, warn on low space and pause downloads without marking incomplete archives as complete.

A segment such as `history/2026-12-19.0001.lot` contains records from any device in any order for a single signed UTC day. [LOT v1](docs/LOT.md) prefixes each unchanged 0.2 block with a four-byte length. Rebuild offsets in memory at open. No database or disk index is needed. Keep private keys separately.

## Registration and level 1 privacy

A nickname is required at registration. Trim outer whitespace and validate 1 to 255 UTF-8 bytes before creating an account. Preserve case, script and Unicode composition. Names can repeat. Select and verify contacts by account identifier.

Each account certifies a distinct signing key per device. Each device key maintains one chain. The sender's account binding can be checked at any history depth. A recovered device starts a new chain.

End-to-end encryption protects the content. Every replica can see the sender's nickname, device key, recipient account identifier, timestamp and size. This can reveal communication patterns. Public fields may survive indefinitely on other devices. Explain this before registration. Level 1 provides no IP address concealment.

## Device chain and block layout

Each message forms exactly one signed block appended immediately to the sending device chain. Number from 1. Link only to the previous block of the same device. A single `.lot` file may contain many separate blocks.

Write fields in table order. Unsigned integers are big-endian. The signature covers the network context and all preceding block fields including nickname and recipient. Hash the entire preceding block including its signature.

| Field | Bytes |
|---|---:|
| Format version, `0x02` | 1 |
| Sender device Ed25519 public key | 32 |
| Journal sequence | 8 |
| UTC timestamp in Unix seconds | 4 |
| Previous block hash, all zeros for the first block | 32 |
| Nickname byte length | 1 |
| Sender nickname in UTF-8 | N |
| Recipient account identifier | 32 |
| Encrypted body byte length | 2 |
| One encrypted message including envelope fields | M |
| Ed25519 signature | 64 |

Total size is `176 + N + M` bytes. The private message profile includes the device binding and encrypted data in M, at least 317 bytes. An eight-byte nickname and 100 plaintext bytes yield a 601-byte block and a 605-byte segment entry. The file adds a single four-byte header. The 284-byte `opaqueBlockHex` fixture tests only outer framing and signing. It is unsuitable for a message archive.

Check size bounds before allocation. Verify key authorization, signature, sequence and hash links to available neighbors. Report different signed records at the same device sequence as a conflict. Preserve the first record. Never silently choose the longest fork. Conflict proofs and UI warnings are planned. Deduplicate by hash.

Native clients can carry [G1 group text](docs/CLIENTS.md#group-text-profile-g1) inside the same encrypted payload. A group send creates a separate signed record per recipient. All block, retention, LOT and replication rules remain unchanged.

## Newest-first synchronization

[P2P v1](docs/P2P.md) serves full and limited histories. Request descriptor pages of 16 newest first. Download missing blocks individually. On crossing the lower cutoff request only in-window records and stop pagination. Announce new local records via GossipSub. Keep synchronization state in memory and include previously accepted blocks in reconciliation after restart.

The following design targets future signed-tip exchange and conversation views.

1. Accept new messages first. Background backfill must allow sending.
2. Ask several peers for journals, signed tips and available ranges. Compare with known local tips. Investigate decreases in known sequence numbers.
3. Alternate authors while fetching small recent ranges across journals. Move backwards to the cutoff or beginning. Use in-memory bounds to skip empty intervals. Peer hints cannot prove completeness.
4. Verify each block independently. Check the signature before its predecessor arrives. When moving backwards compare the predecessor hash with the known successor's link. Keep the boundary hash. Distinguish a verified signature, a contiguous range and a gap.
5. Display readable messages immediately. Insert older entries above without moving the reading position. Indicate pending keys, gaps and unavailable ranges. Resume from recovered boundaries after restart.
6. Treat author clocks as untrusted. Require nondecreasing journal timestamps and isolate far-future entries in the target design. Never derive local policy from peer clocks. After long isolation use the signed day and warn that delayed messages may fall outside the window.

Measure inventory traffic at scale. Author metadata may grow even after older messages expire. Limits for inactive entries must allow key verification and rediscovery.

## Account and history recovery

The [24-word BIP39 phrase](docs/adr/0002-recovery.md) is the sole user secret required on a clean device. Restore the original account with a new chain without an old installation or additional password.

Both parties can open individual records from the end of the archive offline. The account ID is the Ed25519 account public key. Profile `0x01` inside M holds two protected copies of the message key as specified by [ADR 0004](docs/adr/0004-offline-envelope.md).

The owner must safeguard the phrase. Anyone with the words and archive access can assume the account and read surviving messages. Show the [registration warning](SECURITY.md).

## Resilience and observation

These are design goals. Local direct connection tests did not simulate filtering.

| Failure or threat | Intended response | Limit |
|---|---|---|
| Known entry points blocked | Cached peers, QR or file address exchange and independent entry points | A new node needs a reachable contact |
| Direct connection unavailable | Independent relays, multiple transports and replaceable connection methods | Protocol fingerprinting may work despite encryption |
| Internet outage | Local Wi-Fi exchange and later transfer across networks | Groups cannot exchange data until a path exists |
| Peer conceals history | Compare independent sources and retain known bounds | Complete isolation from honest peers may go undetected |
| Participant observation | End-to-end encryption of content | Public metadata can be correlated with network activity |

Use rust-libp2p while keeping discovery and transport replaceable independently of journals. Public DHT participation and local announcements may reveal presence. Require informed opt-in. Never promise anonymity or immunity to blocking. Spam protection is deferred. Full replication lets even one prolific author exhaust storage and bandwidth.

## Prototype acceptance scenarios

1. Partition two groups, let both write, reconnect through one peer and compare hash sets over the common window.
2. Block original entry points. Test cached reentry and first contact by QR, then repeat on a LAN without internet.
3. Prepare 90 days. Recover the newest seven by phrase on a clean device, expand to 30 and then all. Read recent messages without the first day.
4. Shrink to seven days. Check local disk recovery and preservation of the archive peer. Remove the last older source and check gap display.
5. Submit an invalid signature, two signed versions of one sequence, a stale tip, duplicates and a future record. Check for silent replacement.
6. Measure bytes per message, repeat synchronization traffic, time to first readable message and disk use per window.
7. Reject empty and whitespace-only names. Test 255 and 256 UTF-8 bytes including Cyrillic. Identical names must preserve distinct accounts.
8. Send three consecutive messages to two recipients from one device. Read three separate LOT records with sequential numbers, links and nicknames. Mutating the recipient or nickname must invalidate the signature.
9. Confirm a third node sees sender, recipient and nickname without obtaining plaintext.

## Design references

- [Secure Scuttlebutt signed feeds](https://ssbc.github.io/scuttlebutt-protocol-guide/)
- [libp2p transports, discovery and relaying](https://libp2p.io/docs)
- [Briar outages and threat model](https://briarproject.org/how-it-works/)
- [RFC 8032 Ed25519 signatures](https://www.rfc-editor.org/rfc/rfc8032.html#section-5.1)
- [Signal Double Ratchet key evolution and deletion](https://signal.org/docs/specifications/doubleratchet/)
