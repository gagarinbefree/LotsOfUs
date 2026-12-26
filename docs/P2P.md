# LotsOfUs peer exchange v1

The application 0.75.0 profile complements [block 0.2](CLIENTS.md) and [LOT v1](LOT.md). Peers exchange individual signed records unchanged. Keep local offsets, filenames, decryption keys and recovery words off the network.

## Connection

The CLI and [Client API 1.23.0](API.md#peer-network) share the same wire protocol. Embedded sessions use direct IPv4 multiaddresses with explicit dials, optional startup peers and separately authorized mDNS. The API adds local controls only. Explicit retry targets are scoped to a single listener lifetime and keep the original peer ID. A local cutoff change restarts inventory comparisons. Use separate directories for independent peers.

Use libp2p multiaddresses ending in `/p2p/<PeerId>`. Verify the specified PeerId on connect.

| Address before PeerId | Transport |
|---|---|
| `/ip4/127.0.0.1/tcp/PORT` | TCP with Noise and Yamux |
| `/ip4/127.0.0.1/udp/PORT/quic-v1` | QUIC v1 with built-in secure streams |

Replace PORT with the desired port. Listen port 0 lets the OS allocate one. The console prints the resolved port. A PeerId identifies a transport independently of the message author. It is ephemeral unless a console node explicitly uses a [profile](../node/README.md). Repeat `--peer` for multiple addresses and reconnection attempts during this process. Since 0.29.0 the adapter groups routes by destination identity and rotates the preferred address after a scheduled attempt. See [ADR 0031](adr/0031-routes.md).

The default listener uses TCP on 127.0.0.1. Explicitly select a reachable interface for cross-machine tests. Optional `--mdns` enables standard local libp2p mDNS discovery and direct dialing. For [mDNS discovery](adr/0019-discovery.md), the lower PeerId initiates the dial. Both sides can initiate explicit connections. Explicit addresses work without mDNS. Any connected protocol participant can access the retained archive. There is no private group access control.

## Circuit Relay v2

The optional transport extension in application 0.75.0 preserves the v1 wire profile. Use libp2p Circuit Relay v2 (hop and stop), Identify and DCUtR. Start with a direct IPv4 TCP endpoint pinned to the relay PeerId. Reserve a circuit, then advertise the returned address to an intended peer privately. Use exactly one hop. For example, replace R and D with actual relay and destination PeerIds in `/ip4/127.0.0.1/tcp/4101/p2p/R/p2p-circuit/p2p/D`. Require a matching relay address and authenticated destination. Use Noise and Yamux over the circuit. Limit encoded addresses to 256 UTF-8 bytes.

The relay operator supplies a separately reachable TCP listener. Endpoints share observed address candidates with libp2p Identify and use Direct Connection Upgrade through Relay (DCUtR) to coordinate hole punching. Permit the existing circuit and a new direct connection to coexist during upgrade. A direct path may be unavailable. The underlying listener, explicit peers and message journal remain independent of relay availability. See [ADR 0020](adr/0020-circuits.md).

## Request synchronization

Negotiate `/lotsofus/sync/1.0.0` on a fresh bidirectional libp2p stream for each exchange. Write one request, half-close the write side, then read one response to EOF. The server closes its side after replying. Omit outer length, JSON, LOT header and newline. Reject empty packets, unknown operations, trailing bytes, bad lengths and unsupported versions. Never interpret transport failure as an empty page.

Codes are hexadecimal. Sizes are bytes. All integers are unsigned big-endian.

### Record descriptor K

| Range | Size | Source in signed block B |
|---|---:|---|
| [0,4) | 4 | UTC Unix send time in seconds, B[41:45] |
| [4,12) | 8 | Sequence starting at 1, B[33:41] |
| [12,44) | 32 | Public journal key, B[1:33] |
| [44,76) | 32 | BLAKE3 of all B including signature |

Compare all 76 bytes lexicographically as unsigned bytes. Serve strictly descending by time, sequence, key and hash. Within one journal and timestamp, higher numbers come first. Comparing bytes avoids JavaScript Number precision limits.

### Requests and responses

| Request | Size | Expected response |
|---|---:|---|
| `00` | 1 | First page |
| `00` + K | 77 | Page strictly below K even if the server lacks K |
| `01` + K | 77 | Exact block or missing response |

| Response | Size | Meaning |
|---|---:|---|
| `02` + concatenated K values | 1 + 76 × N | Page of 0 through 16 descriptors |
| `03` + B | 495..65967 | One block 0.2 of 494..65966 bytes |
| `04` | 1 | Requested block unavailable |

Bound reads before accumulation to 77 request bytes and 65,967 response bytes. The reference node allows ten seconds per request, up to eight concurrent request streams per connection and one active scan per peer.

### Client algorithm

1. Start with `00` on connect. Both sides may independently start a scan. Validate the entire page length, strictly decreasing descriptors and nonzero sequences. The first K must be below any supplied cursor.
2. Keep the final K as the cursor even when skipping records. Compare with verified local descriptors. Skip timestamps more than 300 seconds beyond local Unix time. A later scan can retrieve them. Never set the local clock from peer time.
3. Request unknown K values sequentially with `01`. Treat `04` as missing at this peer. For `03`, verify signatures and binding, recompute K, compare all 76 bytes to the request and recheck time.
4. Before storing, validate adjacent numbers, sender, time and hashes under [archive rules](LOT.md). Suppress duplicates. Preserve existing records and stop scanning the peer on conflict. Discard pending requests on invalid response, timeout or disconnect. Keep accepted blocks.
5. For 16 descriptors request another page with `00` and the last K. A shorter page ends this scan. A single byte `02` is a valid empty page. A peer's inventory cannot establish global completeness.
6. The reference node checks idle connections on a ten-second timer. After two matching complete single-page inventories it may skip one timer tick. Explicit refresh and reconnection bypass that delay. This catches changes during scans and missed announcements. When the verified first page matches and the next request would be a cursor, the reference client may defer the tail for five consecutive probes. It resumes a full comparison on the sixth probe or sooner on change. See [the reference policy](adr/0029-inventory.md). Known blocks are skipped. Concurrent transfers can still deliver duplicates.

Since 0.24.0 the reference adapter closes the affected connection on a current request timeout for an explicit retry target. A new connection repeats inventory from the newest page within the local window. This [local retry policy](adr/0026-stalled-peers.md) introduces no packet or protocol negotiation changes.

### Optional directory

Use standard libp2p Kademlia with the isolated protocol name `/lotsofus/kad/1.0.0` and Identify. Start a fresh routing table only on explicit consent. Advertise direct public IPv4 TCP listeners for public sessions. The default loopback binding uses a separate local scope for tests. Accept only addresses in the same scope with a nonzero port. Add identified peers that support the protocol. Limit candidates to three per lookup target and discard incoming records and provider announcements. Never publish application records. Discovery has no bundled peers, grants no messaging trust and ends at stop. The existing authenticated sync protocol applies to discovered peers.

### Relay rotation

Only try approved TCP endpoints. A traversal session can select up to three in order. Rotate to the next on a closed or stalled reservation at the maintenance interval. Status may be temporarily empty. Preserve verified direct paths. A new circuit address has to reach the remote contact separately. Never substitute the pinned destination identity or discover unapproved relays.

### Optional reachability checks

AutoNAT v1 is an optional libp2p protocol alongside Identify and DCUtR. A client opts in for one session and requests dial-back only from its selected relay. Candidate endpoints can include private interfaces. Clients refuse inbound probes. The dedicated relay serves at most twelve probes per throttle window and one per peer, with at most four addresses and global source IPs only. This check provides a reachability hint. Preserve the circuit even when no public address is confirmed. Older nodes can ignore the protocol. No message identity or archive data is part of a probe.

### Day limits since 0.5.0

The wire format stays unchanged. Each side chooses a local period without sending that setting. Apply the [UTC cutoff](adr/0007-history.md).

- Omit expired descriptors from inventory and return `04` for exact requests outside the window, including records in files kept for diagnosis.
- Validate the whole page. Fetch missing in-window blocks only. If any timestamp is strictly below the cutoff, process the eligible prefix and stop without requesting another page.
- Changing retention invalidates cursors. Check responses against the current cutoff again. Ignore outdated responses and old GossipSub messages. Restart at page one after extending the window.
- One peer may have no records for the requested period. Version 0.4.0 peers remain compatible but cannot apply a local window.

## New messages

Subscribe to the literal GossipSub topic `/lotsofus/blocks/1.0.0`. Use B as payload and the 32 raw BLAKE3(B) bytes as message ID. Leave author, sequence, key and signature absent in the GossipSub wrapper (StrictNoSign). The device signature inside B is mandatory. Network addresses and public block fields remain visible. The reference GossipSub packet limit is 70,000 bytes.

Store a local import before publishing. Verify incoming B and chain links before authorizing forwarding. Later scans cover missed announcements and times without subscribers. Do not republish a whole backfill.

## Independent tests

[Vectors](../interop/vectors.json) use `bobToAliceHex`. Decode all Hex fields to bytes.

| Input | Expected bytes |
|---|---|
| `syncFirstHex` | `syncPageHex` |
| `syncNextHex` | `02` |
| `syncGetHex` | `syncBlockHex` |
| `syncGetHex` with an empty archive | `syncMissingHex` |

The [JavaScript codec](../interop/sync.mjs) illustrates the exchange on preverified fixtures. The [integration test](../interop/network.test.mjs) checks requests, responses and publication both ways over TCP with Noise and Yamux. QUIC tests use two Rust processes. A compatible client may support requests alone and forgo immediate announcements. Negotiate protocol versions independently. Breaking changes require a new protocol or topic name.
