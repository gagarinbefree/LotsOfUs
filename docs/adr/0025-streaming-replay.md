# ADR 0025. Stream native archive verification

Implemented in LotsOfUs 0.23.0.

## Context

A LOT v1 file may contain up to 8 MiB of signed frames. The original implementation loaded all of them before verifying the first. The list of part names also retained multiple strings per path, and every record position stored two full public identifiers inline.

## Decision

Keep the archive lock and scan all parts by date and numeric part number. Validate canonical names before retaining only those two values for sorting. Reconstruct the path for the current part when visiting it.

The [reader](../../core/src/storage/segment.rs) measures offsets from the four-byte LOT header. Validate the segment limit before allocating. Check each declared length against the remaining bytes before reading the frame. Reuse one payload allocation of at most 65,966 bytes for the part. The file adapter adds a buffered reader. Signature verification and comparisons with neighbors use additional memory.

On disk, a stable partial header, length or payload remains a recovery warning. Reject an unexpected short read inside the measured extent. Check file length again after the scan. Verification of an expired file uses the same parser. Keep existing conflict, signature, day and retention checks. Other writers must respect the lock. A length check cannot detect every concurrent edit.

For a writable tail, feed the header and validated frame boundaries with the original payloads into the digest incrementally. Never extend a damaged part. Keep the existing [staged commit](0024-archive-writes.md) with its separate 128 KiB write budget.

Store a shared reference to a pair of full participant IDs. Reuse the pair from the highest indexed sequence in that journal when both IDs match. Never infer a recipient from the journal ID. Each position keeps its own full block digest, offset, length, timestamp and path reference.

## Consequences

The [memory checks](../../QUALITY.md#archive-memory-checks) separate temporary frame storage from long-lived per-record costs. Position size excludes pointed-to allocations. Sharing helps repeated conversations and can cost more per distinct pair. Replay time still includes signature checks. Browser imports keep their existing atomic behavior and require the complete selected file in memory.

No disk index or migration is introduced. Block, LOT, P2P and public API contracts stay unchanged.

## Local observations

The table shows median process peak working set across three fresh launches per version on the same Windows x64 machine. Both used Rust 1.99 development builds without debug symbols or incremental compilation. Each fixture used synthetic blocks from the JavaScript reference with one record per journal. The two versions read identical files and returned the same index counts with zero duplicates, conflicts, rejections or incomplete parts.

| Test process and input | 0.22.0 | 0.23.0 |
|---|---:|---:|
| Node archive check, 128 records in one 8,384,900-byte part | 15.25 MiB | 6.81 MiB |
| Minimal caller of DiskArchive::open, 1,000 records in five 107,804-byte parts | 6.23 MiB | 5.61 MiB |

Compare only within a row. These observations include the process runtime, depend on the allocator and do not predict Android memory use.
