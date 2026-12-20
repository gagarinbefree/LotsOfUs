# ADR 0014. Local archive sessions and device checkpoints

Accepted for LotsOfUs 0.10.0 and [Client API 1.2.0](../API.md#local-archives).

## Context

A resumed device retains its signing key. Choosing its next sequence number from the largest local number alone could continue a stale or incomplete journal. Clients also need to share the same verification and retention rules.

## Decision

An account session owns at most one locked archive. Opening it rebuilds offsets in memory without pruning. Close, logout and session disposal release the lock. Messenger selects a private directory for a saved device. API callers can also attach an archive to a confirmed temporary session.

Core examines the current device journal newest first in pages of 16 records. It verifies the sender, signed sequence, predecessor digest and nondecreasing UTC time. Conflicts, rejected records or incomplete tails anywhere in the scan prevent advancement. An older archive cannot lower the trusted position.

With full retention, verification must reach block one and include any existing checkpoint. With limited retention, a missing prefix is acceptable only if the contiguous suffix includes the checkpoint or its first record directly extends an expired checkpoint. A missing internal link remains a gap. Recheck after importing a new local journal block.

The [protected credential](0013-device-storage.md) can hold one checkpoint. A temporary session keeps it in memory. Core reads the original `LOU1` credential and stores `LOU2` when a trusted position is available. The private extension contains a big-endian sequence number (8 bytes), big-endian UTC timestamp (4 bytes) and signed block digest (32 bytes). It contains no archive offsets. The local credential format is independent of LOT and the network.

## Consequences

The checkpoint cannot establish freshness before the first verification or after both copies are rolled back. Restoring from the phrase creates a new journal. A downgrade may require recovery from words. Replaying a large journal costs time on open and after imports from that device. Failed writes can require reopening the archive. Message composition and crash-safe retries across the archive and credential stores remain separate work.
