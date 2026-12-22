# ADR 0032. Local reading progress

Accepted in 0.38.0. Extended in 0.39.0.

## Composer drafts

Use the separate purpose `drafts-v1` and a separate device-local file. Store up to 4,096 entries sorted by 32-byte recipient ID. Each ID precedes a little-endian u16 length and 1 to 1,024 UTF-8 bytes. Empty text removes that entry. A local save never signs or sends a record. Only clear a submitted draft after the append succeeds. A crash between append and cleanup can leave an older draft, so a client must never submit a restored draft automatically.

Use the same file protection and failure rules as reading progress. Search only retained, readable messages on demand. Do not retain search terms, disk offsets or search results in the preferences.

## Reading progress

A device can receive older messages after the newest page has already been opened. A single high-water mark would silently mark those messages read. Store acknowledged sequence ranges for each incoming journal. Merge adjacent ranges and preserve holes. Count only currently retained, readable incoming records. Repeated imports do not change progress. Keep the ranges across local expiry in case the user later expands the window.

The native API owns these preferences inside its exclusive archive lock. Keep at most 65,536 ranges. Store no message text, file offsets or derived conversation index. Record 32 journal bytes followed by the inclusive start and end as little-endian u64 values in sorted order. At capacity refuse writes that exceed the bound. The browser has no device store.

Core uses HKDF-SHA256 with the device signing seed and the separate information string `LotsOfUs/local-preferences/v1`. Each save uses XChaCha20-Poly1305 with a fresh random 24-byte nonce, the purpose `read-v1` as associated data, and the ciphertext with its tag. Write the nonce and authenticated ciphertext to a temporary file, synchronize and atomically replace the device's file. Reject links and authentication failures. A missing file starts fresh. A damaged file suppresses counts without blocking message reads. Never send these preferences to a peer.

The file name reveals the purpose and public journal ID. Size and modification times remain visible. Deletion or rollback of the local state can reset progress. Restoring from the phrase creates a new device without previous reading progress. Only reopening the same saved device and archive continues it. This local format is private to the reference implementation and is independent of LOT v1.
