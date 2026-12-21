# ADR 0024. Publish complete native LOT parts

Implemented in LotsOfUs 0.22.0.

## Context

An in-place append can leave a partial header, length or signed block when storage runs out or the process exits. That damage must remain visible during recovery. A saved sender can have a [pending reservation](0015-local-messaging.md) at the same time. Signing a replacement message would risk a fork.

## Decision

Keep the existing single-writer archive lock, [LOT v1 encoding](../LOT.md), UTC naming and volatile index. The following steps apply to native storage only.

1. Rebuild offsets from published parts. Seal a part with a partial frame, rejected record or conflicting record. Keep readable records and the original evidence. Never advance a trusted checkpoint across a warning.
2. Keep the digest of each writable daily tail in memory. Start a new numbered part before appending would exceed 128 KiB. Read older parts up to the existing 8 MiB limit. Check header, record length and digest on indexed reads.
3. For an existing part, verify the prior bytes against the digest. Append one length and one unchanged signed block in memory. Stage this image in a private temporary file in the same directory, sync it and compare its readback digest.
4. Recheck an existing part immediately before replacing it. A new part must use an unused name. Publish by same-directory rename or a no-clobber operation, then sync the directory on Unix. Only then update the in-memory position and acknowledge storage.
5. If a commit is uncertain, block further archive reads of records, writes, inventory replies and retention changes through that handle. Close and reopen. A published block is recognized as a duplicate when replaying a reservation. A missing block can be restored from that reservation. Temporary devices lose their reservation at process exit.

## Consequences

The extra file contains at most 128 KiB of LOT data per active write, plus filesystem overhead. Rewriting the active part increases local I/O. Rotation bounds the cost per message and can increase the number of files. No protocol change, migration, disk index or new permission is required.

A crash before publication can leave a hidden `.lot-stage-*` file. Scans ignore it. Keep the directory private and transfer only published LOT files. A crash after publication may leave the new complete part even when the caller did not receive confirmation. Check history before manually sending again.

Use a private local filesystem with reliable rename and sync semantics. The archive lock coordinates cooperating writers. External modifications that race the last check, hardware faults and storage devices that ignore flushes remain outside this guarantee. Recovery does not repair previously corrupted data.

## Verification

[Commit tests](../../core/src/storage/disk/commit.rs) inject partial writes and storage exhaustion, corrupt the staged file, introduce destination collisions and interrupt a child process. [Archive tests](../../core/tests/resilience.rs) cover changed headers, same-length edits, sealed parts, recovery boundaries and rotation. [Session tests](../../api/src/v1/archive.rs) verify that damage detected before or after publication detaches the archive.
