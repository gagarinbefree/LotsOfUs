# LotsOfUs LOT v1 segments

A segment holds unchanged signed [0.2 blocks](CLIENTS.md) from any number of devices on a single UTC day. Each signature and hash covers the block independently of the filename, segment header, placement and length prefix. The file contains no passwords, private keys or offset table.

## File bytes

Limit the complete file to 8,388,608 bytes (8 MiB), including the header. All integers are unsigned big-endian.

| Offset | Bytes | Field |
|---|---|---|
| 0 | 3 | ASCII `LOT`, hex `4c 4f 54` |
| 3 | 1 | Version `01` |
| 4 | To EOF | Zero or more contiguous records |

Each record has a four-byte length S followed by exactly S bytes of signed block. S excludes the length prefix. There is no alignment, terminator, record count or trailing directory. The message profile permits S from 494 to 65,966 inclusive. Check bounds and remaining bytes before allocating. Never append to an unsupported version.

## Reference vector

In [vectors.json](../interop/vectors.json), `lotSegmentHex` contains 524 bytes. The first eight bytes are `4c 4f 54 01 00 00 02 04`. The remaining 516 equal `bobToAliceHex`. Extract the block, check both signatures and open it under [profile 0.2](CLIENTS.md). Timestamp 1700000000 belongs to 2023-11-14 UTC. Use the existing signed bytes for a byte-for-byte comparison.

The [JavaScript codec](../interop/segment.mjs) strictly reads and writes complete files. The [reference client](../interop/reference.mjs) verifies signatures. The [bidirectional test](../interop/rust.test.mjs) sends a segment to Rust and extracts both the original and the signed reply. Local crash recovery must additionally handle incomplete files.

## Local archive layout since 0.3.0

- Use `history/YYYY-MM-DD.PPPP.lot`. The signed UTC send time determines the day, regardless of download date. Part numbers from 1 through 4,294,967,295 have four to ten decimal digits. Pad to four digits only. Part 10000 follows 9999.
- Scan by ascending day, numeric part and byte offset. Append to the last usable part of the day. Start a new part if the full record would exceed the cap or if the tail is damaged. Writers may rotate earlier. The 0.22.0 native writer rotates at 128 KiB and seals parts with rejected records or conflicts. Never split a block across files.
- The reference implementation creates `history` and opens an empty `.lot-archive.lock` in the archive root for exclusive locking. Only one instance may open it. The file may remain after closing, so its existence does not prove a live lock.
- Sync the file and update the in-memory table before acknowledging a write. Reopen after a write error before reading or retrying. Reimport identifies a duplicate if the full record reached disk.

In 0.22.0 a [native commit](adr/0024-archive-writes.md) replaces the verified active part with its original bytes followed by a single new frame. Only complete, published `.lot` files participate in replay. A crash can leave a hidden `.lot-stage-*` file with encrypted records and public metadata. Exclude these files from transfers.

Since 0.5.0 an optional root file `history-days` records [local retention](adr/0007-history.md). To transfer records alone, close the archive and copy only `history`. A fresh unconfigured node retains all available history. Applying a shorter window to an existing directory can immediately remove old files.

## Verification and recovery

The 0.23.0 native reader checks the file length before allocating a frame buffer. It consumes signed records in order, reusing that buffer. A read failure within the measured size or a length change during replay aborts the scan. A stable file that already ended inside a frame follows the incomplete-tail rules below. The [local memory strategy](adr/0025-streaming-replay.md) does not change file bytes or exchange limits.

1. Scan all segments at startup. The reference client refuses to open invalid `.lot` names, unsupported headers, oversized files and I/O failures. Leave unrelated files unchanged.
2. If EOF interrupts a valid header prefix, length or block, preserve earlier complete records, increment `incomplete` and stop scanning this part. An empty file is a truncated header. A complete header with zero records is valid.
3. For an out-of-range length increment `rejected` and stop until the next part. Do not guess the next boundary. For a valid length with a bad signature, other verification failure or wrong day, increment `rejected` and continue at the declared boundary. Do not truncate files automatically.
4. Accept the first verified block at each (device key, sequence). Identical bytes increment `duplicates`. Different signed bytes at the same position increment `conflicts`. Check known neighbors on both sides for sequence, sender, hash and nondecreasing time. Mismatches are conflicts. Missing neighbors leave unverified gaps. Only accepted unique blocks count towards `indexed`.
5. Read a journal range in descending sequence order, inclusive at both ends, up to the requested count. Reading the newest record does not require decrypting older messages.

The format leaves sync, retention and offset table representation to separate policies. Devices can pack the same records into different segments.
