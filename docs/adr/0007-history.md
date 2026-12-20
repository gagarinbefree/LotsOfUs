# ADR 0007. Local history retention

Accepted for 0.5.0. Each archive applies one period to every journal. Signatures, block encoding, [files](../LOT.md) and [network protocol](../P2P.md) remain unchanged.

## Window

Default `all` retains all available history. An integer N from 1 through 4294967295 selects N UTC calendar days including today. Use the signed timestamp regardless of arrival time. For local Unix time T in whole seconds, the first included second is

```text
max(0, floor(T / 86400) - (N - 1)) * 86400
```

For T = 7777234 and N = 7 the cutoff is 7257600. Include that second and skip the preceding one. Calendar days allow whole daily segments to be removed.

Time zones do not affect the calculation. An advanced local clock can prune early. Moving it back cannot restore deleted files. Test only with disposable archives.

## Preference and pruning

Read `history-days` in the archive root under exclusive lock. Accept ASCII `all` or a positive decimal integer without leading zeros followed by a single LF. Absence means `all`. Invalid settings abort network startup before pruning. This file contains no pointers to messages. The index stays in memory.

Write the new choice to a temporary file in the same directory, sync it and replace the old preference before pruning. Check at startup, on changes and at UTC rollover in the event loop. An idle timer runs every ten seconds.

Before pruning check record boundaries, signatures, segment day and known hashes. Remove only eligible old local `.lot` files. Keep identifiable damaged or truncated parts for diagnosis and exclude expired entries from network service. Unsupported headers or I/O errors can abort opening. Leave unrelated files, keys and contacts alone.

Removal across files is not atomic. After an error fix the cause and reopen to retry with the saved choice. File deletion cannot guarantee physical erasure.

## Replication

Rebuild the in-memory view and reset outstanding requests. On expansion restart newest first and skip known records. Preserve the signature and predecessor hash at the oldest available record. Check the link when the predecessor arrives.

Never instruct peers to prune. Neither extending a window nor restoring a phrase recovers a lost final copy. Volunteer full archives support long-term availability.
