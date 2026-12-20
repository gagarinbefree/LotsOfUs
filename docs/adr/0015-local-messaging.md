# ADR 0015. Local conversations and interrupted writes

Accepted for LotsOfUs 0.11.0 and [Client API 1.3.0](../API.md#local-messaging). Extends [archive sessions](0014-archive-session.md).

## Context

Writing LOT and storing a protected device checkpoint use different storage services. A crash can happen between the two commits. Signing another message at the same sequence could fork the device journal. An offline client also needs public contact data for a new conversation before any block exists.

## Decision

1. Hold the exclusive archive lock. Validate the text, card and nickname. Check the journal against the last trusted position and reject warnings or a clock regression.
2. Produce one signed format 0.2 block without advancing the trusted checkpoint. For saved devices, compare the protected identity, previous tip and pending state under the credential lock. Reserve that exact encrypted record before appending.
3. The private `LOU3` record contains a two-byte big-endian size, the complete previous `LOU1` or `LOU2` credential with the selected display name, then the signed block. Reject nested reservations, invalid signatures, a different device, sender, name, sequence or previous hash. The 1024-byte UTF-8 send limit keeps the maximum record at 2306 bytes including the four-byte tag. The wire protocol continues to accept larger messages.
4. Sync the signed record to LOT and reconcile. An identical record is already committed to LOT. Replace the reservation with an ordinary checkpoint only after verifying continuity. On reopen replay a pending block through the same authenticated storage path. Retain damaged segments for diagnosis and block new writes while continuity warnings remain. If the device is temporary, only the running session can retry an uncommitted block.
5. The public API returns a local result. Check history after a lost response. Repeating the operation with the same text creates another message. There is no network delivery or receipt in this flow.

Explicit contact additions atomically replace a local `contacts-ACCOUNT.cards` file under the selected root. It stores up to 4096 public 161-byte cards ordered by peer account ID. It contains no messages, offsets or private keys. The address book is local to the root and account and is never replicated. History is derived from signed records, including readable messages from other devices of the same account. Verify a peer's public identity before saving.

## Consequences

The UI uses 20-item pages. Timestamp, sequence and journal provide a deterministic order even when clocks tie. The volatile index stores public sender and recipient IDs to exclude unrelated records. There is no persistent message index, database or plaintext cache. Replaying a journal and listing a large account history can be expensive. Benchmark this before adding another index. Restoring words creates a separate journal and cannot recover an unavailable pending block. Physical device validation and network delivery remain separate work.
