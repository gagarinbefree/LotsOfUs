# LotsOfUs Client API 1.2.0

LotsOfUs 0.10.0 supports local accounts, protected devices, signed block inspection and local LOT archives. It has no network listener, message delivery or history download. For an implementation of the protocol in another language see [Independent clients](CLIENTS.md).

## Choose an adapter

- Rust clients can use [lotsofus_api::v1](../api/src/v1.rs) directly. Add `lotsofus-api = { path = "../LotsOfUs/api" }` under `[dependencies]` for a sibling checkout. Each `Session` owns one device. Dropping it ends the session. Use `cargo doc --locked --no-deps -p lotsofus-api` from the repository root.
- Flutter uses [ClientApi](../client/lib/client_api.dart) through [openNativeCore](../client/lib/native_core.dart). The adapter handles native calls and lifetimes. `verifiedNicknames` accepts a sequence of binary records. Generated bindings are internal.
- For other runtimes build the local executable below. Start it as a child of a trusted application with private pipes for standard input and output. It refuses terminals. Run one process per independent live account. No Flutter SDK or daemon is needed.

```sh
cargo build --locked -p lotsofus-api --features stdio
python examples/python/check_client.py target/debug/lotsofus-api
```

On Windows append `.exe` to the executable path. The [Python 3.10+ example](../examples/python/check_client.py) registers a temporary account, confirms the backup and checks recovery in another process. See the [wrapper](../examples/python/lotsofus.py) and [Node.js tests](../interop/client-api.test.mjs) for full exchanges.

## Compatibility and framing

The API uses semantic versioning independently of the application, [block format](../PROTOCOL.md), [LOT](LOT.md) and [P2P](P2P.md). Check the major version before handling secrets. Reject unsupported major versions. Check required methods against the capability list. Allow additional methods and result fields in compatible updates. Breaking changes require a new major version and interoperability tests.

Use the following request-only JSON-RPC 2.0 profile. Write one UTF-8 object followed by LF and flush. The maximum is 135168 bytes before LF. Read one LF-terminated reply per request, in order. An oversized line is discarded through LF. EOF closes the session and drops any incomplete final line. Treat a broken pipe as loss of the session.

Send exactly `jsonrpc` with value `"2.0"`, `id` as an unsigned 64-bit integer, `method` as a string and optionally `params` as an object. Use unique IDs representable by your runtime. Do not send duplicate fields, batches, notifications, positional arrays or extra fields. Omit `params` or use `{}` for methods without arguments. Named arguments below are mandatory strings. Replies contain `jsonrpc`, the request `id` and either `result` or `error`.

```json
{"jsonrpc":"2.0","id":1,"method":"core.getVersion"}
{"jsonrpc":"2.0","id":1,"result":{"apiVersion":"1.2.0"}}
{"jsonrpc":"2.0","id":2,"method":"account.getProfile"}
{"jsonrpc":"2.0","id":2,"error":{"code":-32001,"message":"NO_SESSION"}}
```

## Methods

Both public identifiers encode 32 bytes as 64 lowercase hexadecimal characters. A profile has `accountId` and `journalId`. A nickname is public display text. Never use it to identify an account.

| Method | Argument | Result and effect | Rust equivalent |
|---|---|---|---|
| `core.getVersion` | None | Object with `apiVersion` | `v1::VERSION` |
| `core.getCapabilities` | None | Object with `methods`, an array of supported method names, and boolean `deviceStorage` | Transport discovery |
| `account.previewNickname` | `nickname` | Object with trimmed `name` and boolean `tooLong`. Empty or oversized input yields an empty name. Only oversized input sets the flag. | `v1::preview` |
| `account.register` | `nickname` | New profile and a pending backup | `Session::register` |
| `account.getProfile` | None | Active profile | `account_id` and `journal_id` |
| `account.getRecoveryPhrase` | None | Object with secret `words` while backup is pending | `reveal` |
| `account.confirmRecoveryPhrase` | None | Discards the pending backup and returns an object with `accountId` | `confirm` |
| `account.restore` | `words` | Recovered profile with a fresh journal and no pending backup | `Session::restore` |
| `account.rememberDevice` | `slot` | Boolean `true` after protected storage and readback | `remember` |
| `account.resumeDevice` | `slot` | Saved profile or `null` for an empty slot | `Session::resume` |
| `account.forgetDevice` | `slot` | Boolean `true` when the credential is absent after removal | `forget` |
| `account.logout` | None | Releases the device and any pending backup. Returns the boolean `true`. | Drop session |
| `messages.verifiedNickname` | `block` | Object with authenticated public `nickname` | `v1::verified_nickname` |
| `archive.open` | `root` | Lock the absolute directory, scan LOT files and return a status snapshot | `open_archive` |
| `archive.status` | None | Current snapshot including successful imports | `archive_status` |
| `archive.importBlock` | `block` | Verify a signed block and return `"stored"` or `"duplicate"` | `import_block` |
| `archive.readBlock` | `journalId`, `number` | Object with `block` in hex or `null` if missing or expired | `read_block` |
| `archive.close` | None | Release the directory lock and return `true` | `close_archive` |

### Account lifecycle

1. Start with no active device. Preview and validate a nickname in any script. After trimming outer whitespace the name must contain 1 to 255 UTF-8 bytes. Case and Unicode composition are preserved.
2. Register once. Show a warning before requesting the phrase. The phrase can be read repeatedly until confirmation. Confirm only after the user has recorded the words. Confirmation does not test the backup. Losing the process before saving the words can permanently lose access.
3. Alternatively, restore using the 24 English BIP39 words. The input limit is 1024 UTF-8 bytes before whitespace folding. Validation includes the checksum. Recovery requires no nickname, password or previous device. A different valid phrase identifies a different account. Check the returned account ID. The journal ID must change even when the account ID matches.
4. Log out before registering or restoring another account. Failed requests do not replace the active session. Recovery never reopens the original backup. Exiting releases live handles. A saved device remains available.

Version lookup, discovery, preview and record inspection work with or without a session. For inspection pass exactly one complete format 0.2 signed block as even-length hexadecimal text, with no prefix, whitespace or LOT framing. Rust and Dart accept raw bytes. Success verifies the outer record and returns its signed display name. It says nothing about decryption, continuity with an archive or real-world identity.

## Protected device storage

Version 1.1.0 adds three operations and the `deviceStorage` field. Clients supporting 1.0 should treat a missing flag as false. It indicates that the platform adapter was compiled in. An individual operation can still fail. The Windows process uses local Windows Credential Manager. Android support requires a native embedding that initializes the Android application context before access, as in Messenger. Do not call Android storage from a standalone terminal process. Other targets keep temporary accounts and reject credential operations without any plaintext fallback.

Choose a stable application-specific `slot` matching `^[a-z0-9-]{1,48}$`. Slot names are public selectors within the local OS security context. They confer no access rights. Messenger reserves `messenger` by convention. Use a separate name for your client and a unique one for each test. Keep credentials outside LOT and the network. The internal credential format is private.

1. With no active session call `account.resumeDevice`. A missing slot returns `null`. A saved device returns a live session with both original IDs and no pending words. On storage failure show retry and temporary access separately. Never silently replace a record.
2. If starting fresh, register and confirm the written backup or restore the account with words. Ask before saving because the next launch needs no extra secret. Call `account.rememberDevice` only after consent. Saving the same device is idempotent. A different journal conflicts even if its account ID matches.
3. Log out or close the process. Launching another process and resuming the same slot must reproduce the profile exactly. Recovery from words always creates another journal.
4. To remove local access, confirm with the user, call `account.forgetDevice` on the matching live session and then `account.logout`. Forgetting an absent slot succeeds. Forgetting never deletes messages, revokes another copy or closes another process.

For example, the following exchange assumes a fresh process and an empty disposable slot on a supported host.

```json
{"jsonrpc":"2.0","id":3,"method":"account.resumeDevice","params":{"slot":"example-test"}}
{"jsonrpc":"2.0","id":3,"result":null}
```

See [Node.js](../interop/client-api.test.mjs) for the complete two-process check and [ADR 0013](adr/0013-device-storage.md) for design limits.

## Local archives

Version 1.2.0 adds five `archive.*` methods. Check `core.getCapabilities` before offering them. All require a live account. Finish the backup before opening a directory. Restored and resumed accounts are ready immediately. Temporary sessions can use an archive even when `deviceStorage` is false.

1. Pass `root` as an absolute local directory controlled by your application. Core creates missing directories, obtains the exclusive lock, scans `history/*.lot` and reads the optional `history-days` setting. Opening never prunes files. Use one directory per session at a time. Never accept a path supplied by a peer.
2. Use `archive.importBlock` with the same signed bytes as `messages.verifiedNickname`. Blocks may belong to any journal and arrive newest first. Identical imports are idempotent. A record outside the configured UTC window is rejected. A successful new import for this device also rechecks its chain.
3. For `archive.readBlock` supply `journalId` as 32 bytes in hex and `number` as a decimal **string** from `"1"` through `"18446744073709551615"` with no sign or leading zeros. Read results contain the complete signed block as lowercase hex. Message contents remain encrypted. Rust and Dart use binary block data.
4. Use `archive.status` for current counters. Close and reopen to rescan disk or reload retention. Closing leaves the account active. Logout and process exit also release the lock. After an uncertain append or failed checkpoint the API detaches the archive. Reopen and check the record before retrying.

### Reading a snapshot

`archive.open` and `archive.status` return the same object shape. The following example describes a fresh directory.

```json
{"indexed":"0","rejected":"0","incomplete":"0","duplicates":"0","conflicts":"0","chain":"empty","tip":null}
```

All five counters are unsigned decimal strings across all journals. `indexed` counts unique verified blocks, including those still on disk outside the read window. The other counters describe rejected records, partial tails, repeated copies and incompatible records found during the scan. Duplicate import attempts do not add copies. `tip` is null until a position is trusted. Otherwise it holds `number` as a decimal string, `timestamp` as an unsigned 32-bit JSON number in UTC Unix seconds and `hash` as the 64 lowercase hex characters of the signed block's BLAKE3 digest.

| `chain` | Meaning |
|---|---|
| `empty` | No position or records for this device |
| `verified` | Contiguous journal matched its starting point or trusted checkpoint |
| `gap` | Missing links prevent verification |
| `behind` | The newest local record is older than the checkpoint or absent |
| `conflict` | Incompatible records or a mismatch with the trusted chain |
| `damaged` | A rejected record or incomplete tail was found |

Warnings preserve the old `tip`, even when it is ahead of local data. Scan damage and conflicts anywhere in the archive can prevent advancement. A verified chain says nothing about other journals being complete. See [checkpoint rules](adr/0014-archive-session.md).

### Try a disposable archive

Run this Python 3.10+ example from the repository root after building the process above. It deliberately discards a test account. Ask a real user to record the words before confirmation. The address comes from the public fixture's format 0.2 journal field.

```python
from pathlib import Path
from tempfile import TemporaryDirectory
from examples.python.lotsofus import Client

block = Path("interop/sample.bin").read_bytes()
with TemporaryDirectory() as root, Client(Path("target/debug/lotsofus-api")) as api:
    api.call("account.register", nickname="Archive test")
    api.call("account.confirmRecoveryPhrase")
    api.call("archive.open", root=str(Path(root).resolve()))
    assert api.call("archive.importBlock", block=block.hex()) == "stored"
    record = api.call("archive.readBlock", journalId=block[1:33].hex(), number="1")
    assert record["block"] == block.hex()
    assert api.call("archive.status")["indexed"] == "1"
    api.call("archive.close")
```

On Windows use `target/debug/lotsofus-api.exe`. The [Node.js test](../interop/client-api.test.mjs) also exercises lock contention and transfers a directory between processes.

## Failures

Branch on `error.code`. The fixed `error.message` contains no input. Parse and envelope errors return a null ID. Dispatch errors echo the validated ID.

| Code | Message | Condition |
|---|---|---|
| -32700 | `PARSE_ERROR` | Cannot decode JSON |
| -32600 | `INVALID_REQUEST` | Invalid envelope, unsupported ID or oversized line |
| -32601 | `METHOD_NOT_FOUND` | Unknown method |
| -32602 | `INVALID_PARAMS` | Incorrect arguments or malformed hex |
| -32001 | `NO_SESSION` | Active device required |
| -32002 | `SESSION_ACTIVE` | Register or restore attempted while signed in |
| -32003 | `INVALID_NICKNAME` | Empty or oversized name at registration |
| -32004 | `INVALID_RECOVERY_PHRASE` | Invalid or oversized phrase |
| -32005 | `BACKUP_UNAVAILABLE` | Backup already confirmed or account restored |
| -32006 | `INVALID_BLOCK` | Decoded bytes failed record validation |
| -32007 | `UNAVAILABLE` | Native resource unavailable |
| -32008 | `INVALID_SLOT` | Invalid credential slot name |
| -32009 | `BACKUP_PENDING` | Confirm the new account backup before saving or opening an archive |
| -32010 | `DEVICE_CONFLICT` | Another journal occupies the slot |
| -32011 | `STORAGE_UNAVAILABLE` | Unsupported, unavailable or invalid credential storage |
| -32012 | `ARCHIVE_CLOSED` | Open an archive first |
| -32013 | `ARCHIVE_OPEN` | Close the current archive before opening another |
| -32014 | `ARCHIVE_BUSY` | Another owner holds the directory lock |
| -32015 | `ARCHIVE_UNAVAILABLE` | Storage, scan, settings or checkpoint failure |
| -32016 | `BLOCK_CONFLICT` | Imported block conflicts with verified data |
| -32017 | `BLOCK_EXPIRED` | Imported block predates the retention window |

A relative root, malformed journal ID or noncanonical block number returns `INVALID_PARAMS`. A well-formed hex string containing an invalid signed record returns `INVALID_BLOCK`.

## Trust boundary

Anyone who obtains the phrase can assume the account and decrypt available past messages. Use disposable accounts only. Keep both pipes private. Do not log, trace, forward or persist requests, replies or phrases. Never pass a phrase on a command line. The adapter assumes a trusted parent and provides no remote authentication. A nonterminal handle alone does not ensure confidentiality. No API exports raw private keys. Memory erasure cannot be guaranteed for JSON, managed strings, pipes or UI buffers. See [Security](../SECURITY.md).
