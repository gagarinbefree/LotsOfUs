# ADR 0005. File archive without a disk index

Accepted for 0.3.0 by the owner.

## Decision

[LOT v1 segments](../LOT.md) are the sole source of persisted blocks. Use no SQLite or other persistent index. The Rust `Archive` port covers both memory and disk and hides the table layout.

On open, `DiskArchive` verifies segments and maps device key and sequence to path, offset, length and hash in memory. Reads recheck length and hash. Contacts and private keys stay outside the archive. Leave any unrelated `catalog.sqlite` file untouched, including on reads.

## Consequences

Crashes require no reconciliation between persistent sources. To transfer an archive, close the instance and copy `history`. Messages remain encrypted and require keys to read.

Each open scans available history and checks signatures. Memory grows with record count. The prototype's 8 MiB limit applies per segment and needs mobile validation.

Consider a persistent cache only after measuring startup, peak memory and energy on large archives. Any cache must be rebuildable from segments. Internal changes must preserve signed blocks and exchange formats.
