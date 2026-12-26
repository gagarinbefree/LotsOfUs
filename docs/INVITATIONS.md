# Limited invitations

## Threat model

The current public invitation is a contact card with optional route suggestions. Its holder can copy it without the sender's involvement. A valid signature authenticates a device binding. It cannot verify the human who handed over a screenshot.

| Situation | Desired behavior | Limit of protection |
|---|---|---|
| An unsolicited code arrives | Preview locally, inspect the account and decline without saving or dialing. | This does not stop someone from sending codes or messages. |
| A code is copied before use | Use v2 to restrict opening to the intended account. | An authorized reader can still redistribute the contact card. |
| Someone substitutes an identity | Display the verified sender ID for comparison over a trusted channel. | An attacker can create a genuine invitation from a different account. |
| An author floods an archive | Keep verification, replication and retention independent of contact choices. | A valid signed record needs no invitation. Limiting code use cannot cap traffic or storage. |

Registration, recovery and reading replicated history require no invitation. No activity budget is allocated, tracked or transferred. Contact acceptance must not grant permission to send, expose local route settings or mark a message delivered. No invitation data belongs in diagnostics.

## Comparison

Suppose Robin sends a code to Casey and someone forwards a screenshot to another person. The question is whether that person can recover Robin's card. A second question is whether Casey can open the same invitation on a new device.

| Candidate | Who checks it | Effect on a copy | Information and operational cost |
|---|---|---|---|
| Name the intended account in plain text | The importing client compares IDs | A different client can read the card or ignore the check. | The screenshot identifies the parties. No prior key exchange beyond the ID is needed. |
| Encrypt to a verified recipient card | Core on the receiving device opens the invitation and verifies its sender | An unrelated account cannot open the captured code under the assumed key protection. Another device with the same account keys can. | The issuer needs the other person's public card in advance. The outer code can omit both IDs. Possession of recovery words gives the same access. |
| Signed expiry | The receiving device compares its clock with a signed deadline | A cooperating reader can reject a stale code. Offline clocks may disagree and a modified reader can ignore the time. | Introduces a deadline and a trusted time assumption. Expiry cannot erase an earlier copy. |
| Local reuse detection | One installation records accepted identifiers | Suppresses repeat prompts locally. Disconnected devices and fresh restores have separate state. | Requires a local record of use and a retention rule. A list of used codes can reveal relationships. |

A plain card remains useful for first contact. The encrypted option fits an introduction in the opposite direction after one person has already shared a card. It cannot revoke that original disclosure. Do not silently downgrade an invitation to a public code when the recipient is unknown.

## Offline checks

Run `node --test --test-name-pattern "Invitation offline" interop/client-api.test.mjs` after building the stdio API. One scenario uses three independent accounts or device sessions and no network listener. Two installations share a disposable account identity, receive the same ordinary code and preview it independently. A later restore gets a new journal. A local list of accepted codes does not follow the recovery words.

A separate model compares a strict deadline against two sample clocks. At the same instant, clocks a minute apart can report different eligibility. It models the rejected expiry proposal, not an expiry field in v1. Neither wall clocks nor local history can tell which disconnected device opened a code first. Reconciliation can identify duplicate actions later, but it cannot take back a card already displayed.

These observations apply to the existing public format. The [release review](#release-review) also covers disconnected readers and rejection of an unrelated account under v2.

[ADR 0036](adr/0036-invitations.md) selects recipient-bound encryption and deliberately allows reuse by the same account.

## Private invitation v2

The canonical text is the literal ASCII prefix `lots:2:` followed by 546 lowercase hexadecimal digits. Total length is 553 ASCII bytes. Reject other lengths, whitespace, additional fields, uppercase hexadecimal, suffixes and unknown versions. Do not retry failed v2 input as an ordinary invitation. QR and text carry the identical string. No route, clock, nickname or message is included.

Use the [identity profile](CLIENTS.md) and its byte order. Concatenation is literal with no length bytes, terminators or separators. Labels below are ASCII bytes excluding quotes. The recipient ID is the raw 32-byte account signing public key. Verify the intended recipient's 161-byte contact card and compare the ID independently before using its X25519 public key.

1. Let C be the issuer's verified contact card. Its first 32 bytes are the Ed25519 journal key. The remaining 129 bytes are the account-signed device binding.
2. With the issuer's journal key sign `LotsOfUs/invitation-sign/v2` followed by the recipient ID and C, using ordinary Ed25519. The plaintext is C followed by the 64-byte signature. Signing an invitation never advances a journal.
3. Use HPKE base mode per RFC 9180, DHKEM(X25519, HKDF-SHA256) 0x0020, HKDF-SHA256 0x0001, ChaCha20Poly1305 0x0003. Set info to `LotsOfUs/invitation/v2` and associated data to the recipient ID. Use a fresh sender context for each invitation, sealing once at sequence zero.
4. Encode the 32-byte encapsulated key followed by the 241-byte ciphertext including tag. Do not include an explicit nonce. Fresh outputs normally differ.

The recipient derives the existing archive private key from its account, opens with its own account ID as associated data, requires exactly 225 plaintext bytes, validates the card and verifies the signature against the embedded journal key, the same label, its ID and C. Return no card on any failure. A successful preview authenticates a device and its card, not the human sender. Save only after separate consent.

### Reference cases

[Public synthetic vectors](../interop/invitation-v2.json) use Bob (32 entropy bytes of 0xff) as issuer and Alice (32 zero bytes) as recipient. Decode `accepted` with Alice and compare the complete `card` and issuer ID. Alice must reject every `rejected` entry. A new journal restored from Alice's words must still open the accepted example. These examples contain no live credentials.

From the repository root run `cargo test --locked -p lotsofus-core --test invitation` and `node --test --test-name-pattern "Invitation v2" interop/rust.test.mjs`. The latter submits binary envelopes to a test adapter, checks issuer identity and opens a fresh reply in JavaScript. No Flutter or RPC binding is required to implement this profile. Interoperability is not an independent security audit.

## Recovery and upgrades

Account keys restored from the same words open the same private code, even when the new device has a fresh journal. Recovery alone does not populate local contacts. Recheck the sender and save explicitly. On an existing installation, acceptance for a known account preserves its original verified card. The operation never rewrites LOT history or increments the message sequence.

Use `node --test --test-name-pattern "Private invitation recovery" interop/client-api.test.mjs` with the stdio API. This scenario checks retained cards and encrypted bytes after archive reopen, fresh recovery, local reacceptance and ordinary v1 compatibility. Old software must reject unknown codes. Exchange ordinary cards separately only with explicit consent.

## Release review

The native Messenger supports both public and private codes. The browser does not support private invitations. No archive migration, new journal record, online lookup or shared usage counter is required.

| Check | Evidence and scope |
|---|---|
| Interoperability | Rust and JavaScript open each other's envelopes. Negative fixtures cover invalid packets. The independent process client checks strict parameters, capability discovery and failed acceptance. |
| Consent | Flutter widget tests cover camera candidate filtering, paste, recipient review, QR labelling, cancellation and explicit saving. The typed bridge test uses a real Core session. Camera hardware and screen readers still need device checks. |
| Recovery | The process test reopens the original archive, preserves an existing verified card and reads the old message after restoration. Older clients can use ordinary cards. Never downgrade a code automatically. |
| Partition | Linux Docker checks two copies in disconnected groups, refuses a different account and verifies that the envelopes do not enter either inventory. Normal catch-up and load checks still apply. |

On an Android 15 x86_64 emulator the signed 0.69.1 build rejected the accepted v2 fixture and reopened its saved account. After an in-place upgrade to signed 0.77.0, the same account could preview, cancel and accept the invitation offline. One contact remained after a cold restart and its chat opened. This covers a disposable emulator only.

For a signed upgrade, install an earlier build on a disposable device. Save a synthetic account. Update in place, confirm that it reopens, then preview and cancel the matching test code. Save it on a second attempt, restart and verify one contact. Repeat with the wrong account. Do not copy any real credentials into fixtures or reports.

A compromised recovery phrase also compromises invitations to that account. The application cannot erase screenshots, clipboard history or a disclosed card. The tests do not establish protection against archive flooding or replace an independent security review.

The [roadmap](../ROADMAP.md) tracks the alternatives and decision. The [existing invitation format](CLIENTS.md) remains available.
