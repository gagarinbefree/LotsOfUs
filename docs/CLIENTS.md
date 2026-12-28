# Independent LotsOfUs clients, profile 0.2

For a ready-made engine, start with the [local API](API.md). This guide covers a separate path. You can implement compatible software in Kotlin, Swift, Go, Python, C#, JavaScript or another language without Rust, FFI or Flutter.

| Layer | Current interoperability tests |
|---|---|
| Account, device and card | Reproduce an account ID and authenticate a device binding |
| Binary message | Parse, verify signatures, encrypt and read from either side |
| Local chain | Verify sequence numbers and predecessor hashes, recover newest first |
| [LOT v1](LOT.md) | Encode, parse, recover complete records and exchange files with Rust |
| [P2P v1](P2P.md) | TCP sync and GossipSub between JavaScript and Rust, QUIC between Rust nodes |
| Discovery | Explicit addresses and optional mDNS in Rust. Public discovery is pending |

## 1. Run the example

Use Node.js 24 and npm. From the repository root run

```sh
cd interop
npm ci --ignore-scripts
npm run test:js
node -e "const v=require('./vectors.json'); require('node:fs').writeFileSync('sample.bin',Buffer.from(v.bobToAliceHex,'hex'))"
node check-block.mjs sample.bin
```

Expect seven passing tests and `LotsOfUs 0.2: ok`. The checker also accepts a single raw block on stdin and waits for EOF. Failure prints `LotsOfUs 0.2: rejected` and exits with status 1.

Test your own binary file with the final command. Use the public Bob and Alice test identities, Bob to Alice, and the UTF-8 bytes of `Привет!` without a newline. Supply exactly one raw block without LOT framing, a length prefix, JSON or hex encoding. Never submit real keys or correspondence.

[Public vectors](../interop/vectors.json) include synthetic BIP39 entropy, identifiers, a card, records and a segment. Decode both IDs and fields ending in Hex using two digits per byte. Preserve leading zeros. These identities are public and unsuitable for real accounts.

## 2. Derive a test account ID

1. Read 32 bytes from `aliceEntropyHex` or `bobEntropyHex`. Use the English [BIP39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki) list, 24 words and checksum validation. Use the original order, one space between words and an empty BIP39 passphrase.
2. Derive the 64-byte BIP39 seed. Apply HKDF-SHA256 with salt `LotsOfUs/v1` and separate info strings `account` and `archive` to produce two 32-byte values. All labels here use ASCII without quotes, line endings or a terminating zero.
3. Use the first value as an Ed25519 seed. Compare its raw 32-byte public key with `aliceId` or `bobId`.
4. Pass the second value as IKM to DHKEM(X25519, HKDF-SHA256) DeriveKeyPair in [RFC 9180](https://www.rfc-editor.org/rfc/rfc9180.html#section-7.1.3). Using it directly as an X25519 private key gives a different result.
5. Generate a fresh random Ed25519 signing key per installation. Recovery needs no old device. A fresh journal starts at 1. Choose a nickname before sending. It does not contribute to the ID.

Expected Alice ID

```text
c01c3a231446010de8d050fdc1e22aeb5dfc7da45e1e0ed38bd908ced74ed45c
```

## 3. Verify a contact card

Offsets start at zero and exclude the right endpoint. `||` concatenates bytes. Keys are fixed-length raw bytes without DER, PEM or Base64.

| Card bytes | Contents |
|---|---|
| [0,32) | D, device Ed25519 public key |
| [32,33) | Binding version 0x01 |
| [33,65) | A, account ID |
| [65,97) | E, account X25519 encryption public key |
| [97,161) | S, account Ed25519 signature |

Check length 161 and version first. Verify S with A over `"LotsOfUs/device/v1" || 0x01 || A || E || D`. Define `B = 0x01 || A || E || S`. The card is `D || B`.

This authenticates the binding. Check the expected account ID over a trusted channel to identify a person. Names can repeat. Use strict Ed25519 verification and reject invalid or weak keys. Never serialize private keys in the card.

## 4. Read a block

See [PROTOCOL.md](../PROTOCOL.md). Integers are unsigned and big-endian. The block contains header H, body M and a 64-byte device signature.

| Offset | Size | Field |
|---:|---:|---|
| 0 | 1 | Block version 0x02 |
| 1 | 32 | D |
| 33 | 8 | Sequence starting at 1, use uint64 or BigInt |
| 41 | 4 | UTC Unix seconds |
| 45 | 32 | BLAKE3-256 of the full signed predecessor or 32 zero bytes for the first block |
| 77 | 1 | N, nickname byte length |
| 78 | N | Nickname, 1 to 255 UTF-8 bytes after trimming Unicode White_Space |
| 78+N | 32 | Recipient account ID |
| 110+N | 2 | L, body length |
| 112+N | L | M |
| 112+N+L | 64 | Device signature |

Validate bounds before reading or allocating. Require exactly `176 + N + L` bytes. Reject invalid UTF-8, surrounding whitespace, unknown versions and trailing bytes. H ends immediately after L. Verify ordinary Ed25519 with D over `"LotsOfUs/block/v2" || H || M` without an external prehash.

Run this Python 3 framing example in interop. It does not authenticate the record.

```python
import json
from pathlib import Path

v = json.loads(Path("vectors.json").read_text(encoding="utf-8"))
packet = bytes.fromhex(v["bobToAliceHex"])
assert packet[0] == 2
n = packet[77]
length = int.from_bytes(packet[110+n:112+n], "big")
assert len(packet) == 176 + n + length
assert packet[78:78+n].decode("utf-8") == "Борис"
assert packet[78+n:110+n].hex() == v["aliceId"]
body = packet[112+n:-64]
assert (packet[1:33] + body[:129]).hex() == v["bobCardHex"]
print(len(packet), n, length)
```

Expect `516 10 330`. The 284-byte `opaqueBlockHex` fixture tests only the outer signature. Its nickname is `Анна` and its artificial body contains 100 bytes of 0x09. Outer verification passes, but opening as an encrypted message must fail.

## 5. Open M

| Body bytes | Contents |
|---|---|
| [0,129) | Binding B including version 0x01 |
| [129,209) | Sender's wrapped content key |
| [209,289) | Recipient's wrapped content key |
| [289,301) | 12-byte message nonce |
| [301,L) | Ciphertext followed by a 16-byte tag |

Require L from 317 through 65535. Verify the card `D || M[0:129]`. If both your ID and E match the sender, select the first copy and info `LotsOfUs/out/v1`. Otherwise require your ID to match the recipient and select the second copy and info `LotsOfUs/in/v1`. For self-messages the sender copy takes precedence.

Each 80-byte copy contains a 32-byte enc and a 48-byte ciphertext including its tag. Use HPKE Base mode with KEM 0x0020, KDF 0x0001 and AEAD 0x0003. These select DHKEM(X25519, HKDF-SHA256), HKDF-SHA256 and ChaCha20-Poly1305. Use a separate single-use context per copy, sequence 0, AAD `H || B`.

Require a 32-byte result. Open `M[301:L]` with this key using ChaCha20-Poly1305, nonce `M[289:301]` and AAD `H || M[0:301]`. Release plaintext to the UI only after authenticating the tag. The fixture yields UTF-8 `Привет!`. A nonparticipant can verify the signature without obtaining a message key.

## 6. Send a test record

Use the vector identities, nickname `Борис`, timestamp 1700000000, sequence 1 and a zero predecessor hash. L is 317 plus plaintext length, allowing at most 65218 plaintext bytes.

Build H and B. Generate a fresh random key and nonce per message. Wrap the same content key separately for both roles with independent randomness. Encrypt, sign and submit to the checker. Compare fields and decrypted contents because ciphertext varies between runs.

Keep the same device key on subsequent sends. Increment the sequence by one, hash the full previous block and never decrease time. While reading backwards, mark missing predecessors as gaps. Later verify D, sequence and hash. Report conflicts separately and never silently replace signed data.

## 7. Exchange LOT files

Parse `lotSegmentHex` using [LOT v1](LOT.md). Compare the single record to `bobToAliceHex`, verify the signatures and reproduce all 524 bytes. Use the actual signed length of each block. Repeat only length and data after the single file header.

Run in interop and expect `1 516`.

```sh
node --input-type=module -e "import {parseSegment} from './segment.mjs'; import v from './vectors.json' with {type:'json'}; const a=parseSegment(Buffer.from(v.lotSegmentHex,'hex')); console.log(a.length,a[0].length)"
```

The [JavaScript parser](../interop/segment.mjs) validates complete files. Local archives must recover interrupted writes too. Remove the last byte in a disposable copy and verify that the incomplete block stays out of history. Exchange files directly without database files.

## 8. Connect via libp2p

Clients using the optional [network API](API.md#peer-network) can delegate connections and replication to the local process. See the [two-process test](../interop/client-api.test.mjs). The direct wire implementation below is unchanged.

Implement [P2P v1](P2P.md) requests first. [sync.mjs](../interop/sync.mjs) constructs descriptors, replies and reads to EOF. Run `node --test sync.test.mjs` in interop to compare exact bytes without Rust.

Use TCP, Noise, Yamux and the full address printed by `lotsofus-node --serve DIR`. Register the inbound handler before connecting. Send 0x00 on `/lotsofus/sync/1.0.0`, half-close the write side and read the reply. Request unknown records and verify each before storing.

For immediate publication use GossipSub as specified. [network.test.mjs](../interop/network.test.mjs) starts a Rust node, exchanges distinct signed records in both directions via requests and verifies two-way publication. It uses disposable storage, TCP on 127.0.0.1 and public fixtures without mDNS or public internet access.

## 9. Limit history

Clients using [history settings](API.md#history-settings) can call `history.get`, `history.set` and `history.maintain`. Use `network.connect` to retry one pinned transport while the listener remains active. Existing one-shot dials remain valid and the wire protocol is unchanged.

Apply [UTC calendar days](adr/0007-history.md) independently on each side without adding request fields. Take a consistent snapshot of local time. Include blocks from midnight UTC on the first retained day. On a page crossing the cutoff, fetch only eligible records and stop pagination. Recheck GossipSub and in-flight responses.

Run `node --test network.test.mjs` in interop with Cargo installed. With a one-day window the 2023 fixture archive returns `02` for the first page and `04` for a direct old-block request. Restore unlimited history and verify an independent source repopulates disk.

## 10. Scope

### Receipt text profile R1

Inside one ordinary encrypted format 0.2 block, use the exact ASCII prefix `lots:r1:` followed by the 64 lowercase hexadecimal characters of BLAKE3 over the full original signed block, including its signature. No trailing newline. Example encoding for the synthetic all-zero digest is `lots:r1:0000000000000000000000000000000000000000000000000000000000000000`. Actual digests are computed in both directions in the [independent caller](../interop/client-api.test.mjs).

Require reversed authenticated account endpoints and the exact retained original. Never acknowledge another control, a group or yourself. Exclude canonical R1 controls from native direct pages and unread counts. Reject reserved canonical R1 text on ordinary native sends. Keep malformed text visible. Legacy readers may display the envelope. The digest is computable from replicated ciphertext. Only the authenticated reverse direction attributes the statement to the recipient account. It cannot prove decryption or human reading. Sharing a confirmation reveals its own public time and nickname.

### Group text profile G1

Native API 1.18 supports the [fixed-roster profile](adr/0034-groups.md). Use exactly the following UTF-8 text inside each standard encrypted message. Do not normalize the name or body. LF means one byte 0x0a.

1. ASCII `lots:g1:`, followed by 3 to 8 distinct account IDs in strictly increasing order. Encode each ID in 64 lowercase hex characters. Separate IDs with a single ASCII comma. Include both authenticated endpoints and require them to be different. Append LF.
2. A nonempty name of at most 64 UTF-8 bytes with no Unicode control characters or leading or trailing Unicode whitespace. Append LF.
3. The exact message body with at least one non-whitespace character. The complete payload must fit 1024 bytes.

The name and entire roster identify the conversation. Send a separately encrypted block to each other account in roster order using verified saved cards. On a sender device show only copies for the first other ID. Each receiving account shows its own copy. A roster does not establish approval or delivery. Unknown prefixes and malformed envelopes remain direct text. See the [synthetic example](../interop/groups-v1.json) and [independent round trip](../interop/client-api.test.mjs).

### Direct text

For the optional [Client API 1.25.0](API.md#local-messaging) text profile, use one raw UTF-8 message per block. The local composer accepts 1 to 1024 bytes with at least one non-whitespace character. The binary wire limit has not changed. The [independent exchange test](../interop/client-api.test.mjs) imports JavaScript records into the API and reads a new API record with the JavaScript codec. Local address books, recovery reservations and pagination cursors never enter a signed block.

The [JavaScript reference](../interop/reference.mjs) uses two public identities, creates the first block and reads individual records. Positive and corruption tests do not constitute an audit or certification.

Full `npm test` in interop requires Cargo. It passes a JavaScript record to Rust and checks two Rust records in reverse order. Four length bytes before the first [test adapter](../core/examples/interop.rs) reply only delimit stdout. The [LOT adapter](../core/examples/lot_exchange.rs) imports a JavaScript segment, opens the archive, verifies and reads a message, appends a reply and returns it to JavaScript. The suite includes network exchange and private invitations.

## Invitation v1

The ASCII string begins with the literal `lots:1:` and the signed 161-byte contact card encoded as 322 lowercase hexadecimal digits. Append zero to three distinct canonical direct [P2P addresses](P2P.md), each preceded by a single `|`. Each address is at most 256 bytes. Maximum total length is 1100 bytes. Reject other versions, uppercase hex, whitespace, empty fields, invalid bindings and invalid or repeated addresses. Do not perform URL decoding. No network request is part of parsing.

For QR exchange encode the same unmodified ASCII bytes in a single QR Code symbol. Scan one code at a time. Reject unrelated schemes, ambiguous frames and oversized content. Use the same offline preview and consent flow as for pasted input.

The card signature covers the device binding only. The optional peer addresses are independent hints and can be altered in transit. Confirm them separately. A nickname, password or recovery phrase has no field here. For clients without this capability share the existing bare card.

In a direct conversation a sender may share an entire invitation as ordinary encrypted text. Use only a reviewed subset of saved addresses. Limit this representation to 1024 ASCII bytes for text senders. An older client can display the text as usual. On receipt, validate the entire invitation and require its account ID to equal the authenticated incoming sender before offering to import any routes. Display distinct new suggestions unselected, explain the exposure and require a second decision before dialing. Never treat a transport pin as proof of the contact identity.

For the reference vector in [vectors.json](../interop/vectors.json), concatenate `lots:1:` and `bobCardHex` literally. The result is 329 ASCII bytes. Expect `bobId`, the unchanged card and an empty array of peers. Appending a trailing pipe must fail. The [independent process tests](../interop/client-api.test.mjs) also cover a fresh journal and one ephemeral pinned endpoint.

For a transport change, clients supporting `network.refresh` may send an empty object to a running native session. No network identifiers enter the request or the wire protocol. See the [API](API.md) for scheduling and failure handling.

For multiple live routes use [alternate routes](API.md#alternate-routes). A valid conformance case pairs an unreachable direct address with a circuit ending at the same identity. Changing the final ID on either must reject the entire request. The [process suite](../interop/client-api.test.mjs) verifies exchange through the circuit and continued direct traffic after relay shutdown.

For a local reading conformance check, import two incoming messages, mark only the newer cursor twice, reimport the same block and reopen the same device. The unread count must remain one. Recovery onto a new device starts with two. See [reading progress](API.md#reading-progress).

For [drafts and local search](API.md#drafts-and-retained-search), round-trip a Unicode draft, reopen the same device, then clear it with an empty string. Searching for `SAMPLE` should return a retained message containing `sample` without changing the unread count. These operations have no wire representation.

For recipient-bound codes, implement [private invitation v2](INVITATIONS.md#private-invitation-v2). It has a distinct prefix and does not change public invitations, block 0.2, LOT v1 or P2P v1.

Version incompatible changes under [ADR 0003](adr/0003-independent-clients.md). Application 0.82.0, Client API 1.25.0, block 0x02, binding 0x01 and segment 0x01 evolve separately. Use test data only. Possession of the phrase gives access to available history.
