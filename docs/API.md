# LotsOfUs Client API 1.25.0

LotsOfUs 0.81.0 supports accounts, protected devices, signed blocks, LOT archives, public contacts, encrypted text, local retention controls and optional reconnects. The API works offline until the caller starts a listener. See [Independent clients](CLIENTS.md) to implement the protocol in another language.

## Choose an adapter

- Rust clients can use [lotsofus_api::v1](../api/src/v1.rs) directly. Add `lotsofus-api = { path = "../LotsOfUs/api" }` under `[dependencies]` for a sibling checkout. Each `Session` owns one device. Dropping it ends the session. Use `cargo doc --locked --no-deps -p lotsofus-api` from the repository root.
- Flutter uses [ClientApi](../client/lib/client_api.dart) through [openNativeCore](../client/lib/native_core.dart). The adapter handles native calls and lifetimes. `verifiedNicknames` accepts a sequence of binary records. Generated bindings are internal.
- For other runtimes build the local executable below. Start it as a child of a trusted application with private pipes for standard input and output. It refuses terminals. Run one process per independent live account. No Flutter SDK or daemon is needed.

```sh
cargo build --locked -p lotsofus-api --features stdio
python examples/python/check_client.py target/debug/lotsofus-api
```

On Windows append `.exe` to the executable path. The [Python 3.10+ example](../examples/python/check_client.py) registers a temporary account, confirms the backup and checks recovery in another process. See the [wrapper](../examples/python/lotsofus.py) and [Node.js tests](../interop/client-api.test.mjs) for full exchanges.

## Browser sessions

API 1.8 adds the optional Rust `v1::PortableSession` and WebAssembly `BrowserSession` binding. The native JSON-RPC method set is unchanged. Initialize the default export of `engine/lots.js` once. Call `version()` to check compatibility. The following calls are synchronous. JSON results are strings using the same message and conversation fields as [local messaging](#local-messaging).

| Call | Result |
| --- | --- |
| `preview(input)`, `verified_nickname(bytes)` | JSON with name and tooLong, or the authenticated nickname of a signed block |
| `BrowserSession.register(name)`, `BrowserSession.restore(words)` | A new handle with an independent journal. Only registration has a pending backup |
| `account_id()`, `journal_id()`, `card()` | Lowercase hexadecimal public identifiers and signed card |
| `reveal()`, `confirm()` | Pending words for display, then permanent backup disposal and the account ID |
| `verify(card, save)` | Verified ID. Save the card in RAM only when requested |
| `send(card, text, nickname, time)` | One JSON message in memory. Pass optional nickname and unsigned UTC Unix seconds |
| `read(journal, number)`, `list(account, before, limit)` | JSON row or null, or up to 50 rows before an optional exclusive cursor. Use decimal string numbers |
| `conversations()` | JSON array of contacts and visible threads |
| `import_lot(bytes)` | Count of new records from a complete LOT v1 Uint8Array. Verify every frame and its neighbors before committing. Reject mixed UTC dates, invalid signatures, conflicting records or files over 8 MiB as a unit |
| `export_lot(journal, number)` | One readable signed message framed as a Uint8Array. No other records are included |
| `free()` | Release the handle exactly once. Discard its in-memory state |

Omit optional arguments with `undefined`. Errors throw public codes, including `BACKUP_PENDING`, `BACKUP_UNAVAILABLE`, `INVALID_RECOVERY_PHRASE`, `INVALID_BLOCK` and the existing input and messaging failures. Confirm before using contacts or messages. Never log inputs or responses. A successful send has no delivery implication. The [browser contract test](../interop/browser.mjs) verifies exchange in both directions.

## Compatibility and framing

The API uses semantic versioning independently of the application, [block format](../PROTOCOL.md), [LOT](LOT.md) and [P2P](P2P.md). Check the major version before handling secrets. Reject unsupported major versions. Check required methods against the capability list. Allow additional methods and result fields in compatible updates. Breaking changes require a new major version and interoperability tests.

Use the following request-only JSON-RPC 2.0 profile. Write one UTF-8 object followed by LF and flush. The maximum is 135168 bytes before LF. Read one LF-terminated reply per request, in order. An oversized line is discarded through LF. EOF closes the session and drops any incomplete final line. Treat a broken pipe as loss of the session.

Send exactly `jsonrpc` with value `"2.0"`, `id` as an unsigned 64-bit integer, `method` as a string and optionally `params` as an object. Use unique IDs representable by your runtime. Do not send duplicate fields, batches, notifications, positional arrays or extra fields. Omit `params` or use `{}` for methods without arguments. Named arguments below are strings and are required unless marked optional. Replies contain `jsonrpc`, the request `id` and either `result` or `error`.

```json
{"jsonrpc":"2.0","id":1,"method":"core.getVersion"}
{"jsonrpc":"2.0","id":1,"result":{"apiVersion":"1.7.0"}}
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
| `account.getContactCard` | None | Object with public `card` as 322 hex characters | `contact_card` |
| `contacts.verifyCard` | `card`, optional `save` | Object with verified `accountId`. Only `"true"` stores the card locally | `v1::verify_card` or `add_contact` |
| `messages.send` | `card`, `text`, optional `nickname` | Committed local message. No delivery receipt | `send_message` |
| `messages.read` | `journalId`, `number` | Participant message or `null` | `read_message` |
| `messages.list` | `accountId`, optional `before` and `limit` | Array of messages, newest first | `list_messages` |
| `drafts.get` | `accountId` | Object with `text` | `draft` |
| `drafts.set` | `accountId`, `text` | `true` after a local update | `set_draft` |
| `messages.search` | `accountId`, `query`, optional `before` and `limit` | Matching messages, newest first | `search_messages` |
| `messages.acknowledge` | Direct incoming `cursor`, optional `nickname` | Boolean indicating a new confirmation | `acknowledge` |
| `messages.receipts` | `accountId`, array of `cursors` | Matched cursor strings | `receipts` |
| `messages.markRead` | `accountId`, `cursors` | `true` after a local update | `mark_read` |
| `inbox.read` | None | Native inbox snapshot | `inbox` |
| `conversations.list` | None | Local contacts and readable threads in activity order | `conversations` |
| `network.start` | Optional `listen` | Listener snapshot after binding | `start_network` |
| `network.discover` | Required array of `peers`, optional `listen` | Listener snapshot | `discover` |
| `network.traverse` | Required relay array `peers`, optional `listen` | Listener snapshot | `traverse` |
| `network.relay` | Pinned TCP relay `address`, optional `listen` | Local listener snapshot | `relay` |
| `network.bootstrap` | Optional `listen`, required `discover` and `peers` | Listener snapshot | `bootstrap` |
| `network.savedPeers` | None | Validated local addresses | `saved_peers` |
| `network.startupPeers` | None | Previously approved launch list or empty | `startup_peers` |
| `network.setStartupPeers` | Array of strings `peers` | Approved list or empty on revocation | `set_startup_peers` |
| `network.setSavedPeers` | Array of strings `peers` | Entire saved list | `set_saved_peers` |
| `network.statistics` | None | Counters for this listener | `network_statistics` |
| `network.connectRoutes` | `peers` array | `true` when the retry group is accepted | `connect_routes` |
| `network.peers` | None | Array of transport identities, flags and routes | `network_peers` |
| `sync.status` | None | Current comparison progress | `sync_status` |
| `network.status` | None | `running`, `addresses` and `peers` | `network_status` |
| `network.dial` | `address` with peer ID | `true` when scheduled | `dial` |
| `network.refresh` | None | `true` when a change hint is queued | `refresh_network` |
| `network.stop` | None | `true` after shutdown. Archive remains open | `stop_network` |
| `network.connect` | `address` with peer ID | `true` when scheduled with retry until stop | `connect` |
| `history.get` | None | Local `days` as a string | `history` |
| `history.set` | `days` as a string | Saved `days`, files `removed` and `preserved` | `set_history` |
| `history.maintain` | None | Cleanup counts for the saved window and `days` | `maintain_history` |

### Account lifecycle

1. Start with no active device. Preview and validate a nickname in any script. After trimming outer whitespace the name must contain 1 to 255 UTF-8 bytes. Case and Unicode composition are preserved.
2. Register once. Show a warning before requesting the phrase. The phrase can be read repeatedly until confirmation. Confirm only after the user has recorded the words. Confirmation does not test the backup. Losing the process before saving the words can permanently lose access.
3. Alternatively, restore using the 24 English BIP39 words. The input limit is 1024 UTF-8 bytes before whitespace folding. Validation includes the checksum. Recovery requires no nickname, password or previous device. A different valid phrase identifies a different account. Check the returned account ID. The journal ID must change even when the account ID matches.
4. Log out before registering or restoring another account. Failed requests do not replace the active session. Recovery never reopens the original backup. Exiting releases live handles. A saved device remains available.

Version lookup, discovery, preview and record inspection work with or without a session. For inspection pass exactly one complete format 0.2 signed block as even-length hexadecimal text, with no prefix, whitespace or LOT framing. Rust and Dart accept raw bytes. Success verifies the outer record and returns its signed display name. It says nothing about decryption, continuity with an archive or real-world identity.

### Retrieval on a clean device

Call `account.restore` locally and check the returned account ID. Open a new directory with `archive.open`. Apply the chosen `history.set` window before networking. After explicit consent call `network.bootstrap` with `discover: false` and a pinned endpoint in `peers`, or use `network.connect` on a running listener. Never send the words to the remote peer.

Native API 1.13 adds optional `network.refresh` (Dart `NetworkRefresh`). Send an empty object after a network becomes available. Reject extra parameters. Return `true` for queue acceptance only. A missing archive, stopped listener or busy worker returns the same errors as `network.connect`. Within two seconds of an accepted tick the worker may ignore further hints. This does not start a listener, introduce a route, retry a one-shot dial or replace an in-flight comparison. Check capabilities before use. Clients without hints retain periodic retries.

Poll `archive.status` for the total block count. Count entries with a non-null timestamp in `conversations.list` to report readable threads. Use `messages.list` to page through each thread. Do not treat an unchanged count or an empty result as proof of completion. Closing the progress view need not stop replication. Expose `network.stop` to disconnect.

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
4. Use `archive.status` for current counters. Close and reopen to rescan disk or reload retention. Closing leaves the account active. Logout and process exit also release the lock. After an uncertain append or failed checkpoint the API detaches the archive. Reopen and check the record before retrying. Make space outside the archive if necessary. A failure before [publication](adr/0024-archive-writes.md) leaves the old file intact. A failure after publication may leave the new block available on rescan.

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

## Native inbox

Since 1.25.0, use `inbox.read` with an empty object on an authenticated native session with an open archive. Check capabilities first. Browser and earlier sessions retain the raw conversation list. The result has four arrays.

- `chats` and `requests` use the same fields and activity order as `conversations.list`. A saved contact remains in chats even without messages. An unsaved peer with authenticated incoming direct text enters requests. Outgoing-only conversations stay in chats.
- `rules` contains device choices as objects with string fields `kind` and `target`. Ignore unrecognized kinds. `actions` lists supported changes. Both arrays start empty on the read-only profile.

Read does not mark, acknowledge or modify any message. Never use a nickname for decisions. Require a separate verified contact card for replies. Errors include `NO_SESSION`, `ARCHIVE_CLOSED`, `ARCHIVE_UNAVAILABLE` and `INVALID_PARAMS`. Return a retry state on failure. Do not silently substitute the raw list. The [decision](adr/0037-inbox.md) describes the security boundary. Run `node --test --test-name-pattern Inbox interop/client-api.test.mjs` after building the stdio API.

## Drafts and retained search

Native API 1.16 exposes two optional capabilities, Dart `DraftSession` and `SearchSession`. All three methods require a session and open archive. Use the same hex account identifiers as `messages.list`. Invalid arguments return `INVALID_PARAMS`. Storage, authentication and capacity errors return `ARCHIVE_UNAVAILABLE`. Browser sessions have no persistent drafts or message search.

- `drafts.get` returns `{"text":""}` if absent. `drafts.set` replaces one value, preserving whitespace and Unicode. Empty text clears it. Text over 1,024 UTF-8 bytes returns `INVALID_TEXT`. Up to 4,096 draft recipients are supported. A successful write returns `true`. Reading and saving are local operations. Never automatically send restored text.
- `messages.search` requires a nonblank `query` of at most 1,024 UTF-8 bytes. Compare literal substrings after Unicode lowercase conversion of both strings. Do not normalize. Return the same records as `messages.list` with the same page size, ordering, cursor, participant and retention rules. Use the final matching cursor for the next page. Searching never marks messages read. A scan may visit the entire retained history.
- Messenger coalesces edits for 300 ms and requests a flush on losing focus or leaving a thread. Forced termination can lose a pending edit. After a successful local append it requests a separate clear. If interrupted, check recent messages before resending. See [local state](adr/0032-local-state.md).

## Reading progress

Native API 1.15 adds `messages.markRead` (Dart `ReadingSession`). Its only inputs are `accountId` in lowercase hex and `cursors`, an array of 1 to 50 exact incoming cursors for that account from `messages.list`. Require a current session and open archive. A batch with an invalid, outgoing, mismatched or unavailable position returns `INVALID_PARAMS` without changes. Success returns `true`, including for repeated positions. A storage, authentication or capacity failure returns `ARCHIVE_UNAVAILABLE`. Discarding an account does not erase the file.

The additive `unread` field of `conversations.list` is the number of unacknowledged, retained, readable incoming records, capped at 4294967295. Older servers may omit it. A null value means progress is unavailable, including in browser sessions. Listing, searching and importing alone never acknowledge anything. Counts are private to the local device and archive.

## Native group conversations

API 1.18 adds a group projection for a confirmed or restored session with an open archive. Check the three capabilities before use. Rust callers pass a `v1::Group` with the exact `name` and a sorted `members` array of 3 to 8 distinct lowercase account IDs, including the caller. Follow [G1](CLIENTS.md#group-text-profile-g1). Mobile and desktop clients use `GroupSession`. The browser retains the original direct-text fallback.

| Method | Parameters | Result | Rust |
|---|---|---|---|
| `groups.activity` | None | Newest active rosters with `localId` and nullable `unread` | `group_activity` |
| `groups.list` | None | Distinct objects with `name` and `members`, newest visible activity first | `groups` |
| `groups.messages` | `name`, `members`, optional `limit` and `before` as for direct pages | Newest-first message array with only the body in `text` | `group_messages` |
| `groups.send` | `name`, `members`, `text`, optional `nickname` | Integer count of locally committed recipient copies | `send_group` |

Incoming `accountId` identifies the authenticated author. Outgoing history uses the first other account in roster order as its representative recipient. The full copy is available from `messages.read`. Recognized copies are excluded from native direct lists, search, unread counts and summaries. No group metadata survives beyond readable history.

An invalid roster or name returns `INVALID_PARAMS`. Missing saved cards return `INVALID_CARD` before any append. The message and full G1 text must fit 1024 UTF-8 bytes or the call returns `INVALID_TEXT`. Other failures follow local messaging. After a clock, journal or storage error some copies may already exist. Reopen, inspect individual records and never retry the batch automatically. No operation implies delivery or changes contact consent.

## Local messaging

Client API 1.3.0 adds six operations. Discover support for each method before use. Rust callers use `Session` and `v1::verify_card`. Dart callers use `MessagingSession` on the same account handle. All other clients can use the process. The signed record, binding, LOT and P2P formats are unchanged.

### Contacts

- `account.getContactCard` requires a session and returns the device's signed [161-byte card](CLIENTS.md#3-verify-a-contact-card) as lowercase hex. Share only this public data. A card contains no display name.
- `contacts.verifyCard` checks the binding. Omit `save` or pass `"false"` for verification without a session. Compare the returned 64-character account ID through a trusted channel. With explicit consent, repeat with `save: "true"` and an open archive. Saving updates one public card per account. A maximum of 4096 contacts per local account is supported.
- `conversations.list` needs an open archive. Each object has `accountId`, `card` (saved card or null), `nickname` (latest readable incoming name or null) and `timestamp` (latest readable Unix time or null). Threads sort by descending time, then ascending account ID. Contacts without messages appear last. Received messages do not automatically add a card. Obtain the peer's public card to reply.

### Direct acknowledgements

Native API 1.23 adds `ReceiptSession`. Call `messages.acknowledge` only after a deliberate choice on an incoming native direct message. A saved sender card is required. Expect `INVALID_CARD` if missing and the same recovery nickname and storage errors as `messages.send`. Never retry an uncertain append automatically. A repeated request returns false when a matching outgoing receipt is still present.

Pass 1 to 50 distinct exact direct message cursors for the same account to `messages.receipts`. Expect a subset of those strings in newest confirmation order. A match for an incoming message shows a locally available confirmation. For an outgoing message it indicates an authenticated recipient response. Both sides of the match must still be readable. Self messages, groups, controls, expired targets, mismatches and invalid positions yield `INVALID_PARAMS`. A status lookup writes nothing. Check capabilities before offering either operation. Use [R1](CLIENTS.md#receipt-text-profile-r1) independently of `messages.markRead`.

### Group activity

Native API 1.22 adds `groups.activity` with empty parameters and the archive errors of `groups.list`. On older versions use the latter without counters. Each result includes the original name and sorted members. The 64-character lowercase `localId` is BLAKE3 over UTF-8 bytes of `lots:group-local:1`, LF, comma-joined member IDs, LF and the exact name. Use this key only in the local `accountId` field of `drafts.get` and `drafts.set`. It cannot address a recipient. Drafts apply to existing groups and clear after a successful send. A null unread count signals unavailable progress. Mark loaded incoming cursors with `messages.markRead` grouped by actual sender. This never sends a network acknowledgement. Compare [independent key derivation and read progress](../interop/client-api.test.mjs).

### Native invitations

Client API 1.12 adds two offline operations to a native session. Both require an active account. Neither requires an archive or starts networking. The browser continues to use public cards.

| Method | Parameters | Result | Rust method |
|---|---|---|---|
| `contacts.createPrivateInvitation` | Recipient `card` | Object with `text` and recipient `accountId` | `create_private_invitation` |
| `contacts.previewPrivateInvitation` | Exact private `text` | Object with issuer `accountId` | `preview_private_invitation` |
| `contacts.acceptPrivateInvitation` | Same `text` and reviewed `expectedId` | Object with saved `accountId` | `accept_private_invitation` |
| `contacts.createInvitation` | `peers` array of zero to three direct addresses | Object with `text` | `create_invitation` |
| `contacts.previewInvitation` | `text` containing the exact invitation | Object with `accountId`, `card` and `peers` | `preview_invitation` |

Expect `NO_SESSION` without an account, `INVALID_PARAMS` for unexpected parameters and `INVALID_ADDRESS` for rejected envelopes, cards or routes. Use [Invitation v1](CLIENTS.md#invitation-v1). Compare the full account ID via an independent channel. Only after explicit consent pass the returned card to `contacts.verifyCard` with `save` set to the string `"true"`. Treat every route as an independent suggestion. An attacker can replace the address list without invalidating the card. Do not store or dial suggestions automatically. For a one-time request, ask for a specific address and explicit permission, save the verified contact, check `network.status` and call `network.start` with defaults only when offline. Call `network.dial` once. Report a queue failure separately from contact storage.

### Text and history

`messages.send` requires an open, writable archive and a verified recipient card. Provide nonblank `text` of at most 1024 UTF-8 bytes. Text, including outer whitespace, is preserved. Use `nickname` to choose a public display name after recovery or change it on a later send. Registration already supplied a nickname. The device supplies the current UTC time. A successful response means local persistence. Never retry a lost response automatically. Reopen and inspect the conversation first. A second explicit send creates a new signed block.

`messages.read` accepts the same `journalId` and `number` strings as `archive.readBlock`. Missing, expired, unrelated, unauthenticated content and non-UTF-8 payloads yield `null`. A storage error is a failure. `messages.list` takes the peer's `accountId` and returns up to `limit` items (a canonical decimal string, 1 to 50, default `"20"`). It skips unreadable messages. The order is descending by signed timestamp, unsigned sequence, then journal bytes. Send the last item's `cursor` as `before` for a strictly older page. Omit `before` for the latest page. A short page ends the current view. Refresh after importing new data.

| Message field | Meaning |
|---|---|
| `accountId` | Other participant's account, including the local ID for a self-message |
| `journalId` and `number` | Sending journal hex and positive decimal sequence string |
| `timestamp` | Unsigned UTC Unix seconds as a JSON number |
| `nickname` | Public sender name signed in that particular record |
| `outgoing` | Boolean, true if signed by any device of the active account |
| `text` | Decrypted UTF-8 text. Do not log requests or responses |
| `cursor` | Exclusive boundary. Concatenate 8 hex timestamp digits, 16 hex sequence digits and 64 hex journal digits, most significant first |

### Exercise a local conversation

Use the Python process wrapper from the repository root with a disposable directory. On Windows append `.exe` to the executable name. This synthetic self-message exercises saving a card, writing and reading after reopening. Do not discard a real backup.

```python
from pathlib import Path
from tempfile import TemporaryDirectory
from examples.python.lotsofus import Client

with TemporaryDirectory() as root, Client(Path("target/debug/lotsofus-api")) as api:
    api.call("account.register", nickname="Sample")
    api.call("account.confirmRecoveryPhrase")
    api.call("archive.open", root=str(Path(root).resolve()))
    card = api.call("account.getContactCard")["card"]
    peer = api.call("contacts.verifyCard", card=card, save="true")["accountId"]
    sent = api.call("messages.send", card=card, text="Local fixture")
    api.call("archive.close")
    api.call("archive.open", root=str(Path(root).resolve()))
    assert api.call("conversations.list")[0]["accountId"] == peer
    page = api.call("messages.list", accountId=peer, limit="1")
    assert page[0] == sent
    assert api.call("messages.read", journalId=sent["journalId"], number="1") == sent
    api.call("archive.close")
```

For manual exchange between two archives transfer only the signed bytes from `archive.readBlock` into `archive.importBlock`. The [Node.js tests](../interop/client-api.test.mjs) cover both directions with another codec. [ADR 0015](adr/0015-local-messaging.md) describes the recovery boundary, public address book and private credential upgrade.

### Private contact exchange since 1.24.0

Check `core.getCapabilities` for all three native methods. A device session is required. Browser sessions do not expose this profile. Previous versions keep public v1 only. Do not retry a rejected [private invitation](INVITATIONS.md#private-invitation-v2) as a public card.

1. Supply a verified contact card (322 hex digits) for the intended recipient. Show the returned full recipient ID before releasing the text. Repeated creation produces different strings. There are no addresses or automatic connections.
2. Preview the exact 553-byte text on the recipient device. Compare the returned lowercase 64-digit issuer ID separately. Preview is offline and stateless. Cancel by discarding the result and text. No address book, journal or preference changes.
3. Only on user confirmation, pass the same text and the full lowercase issuer ID as `expectedId` to acceptance. Core authenticates the code again and saves through the same local address book as `contacts.verifyCard`. Repetition occupies one entry per account. Since 0.81.0 a previously saved verified card for that account is preserved even if another device issued the invitation. A fresh device may use the same code. A contact card is public once saved.

Missing sessions return `NO_SESSION`. Wrong parameter shapes or extra fields return `INVALID_PARAMS`. A malformed card, unauthorized recipient, altered code or unexpected issuer returns `INVALID_CARD` without identifying the failing check. Acceptance requires an attached archive (`ARCHIVE_CLOSED`). Storage failures and unavailable entropy use `ARCHIVE_UNAVAILABLE`. Never log requests, code text, identities or previews. Keep local acceptance separate from transport trust and permission to send.

## Trusted peer preferences

Native API 1.10 adds a local list. Check capabilities before use. An attached archive is required. The account ID and archive directory isolate each list. No list is replicated, restored from words or included in browser data.

- Call `network.savedPeers` with `{}`. A missing list returns `[]`. Loading does not dial.
- With the listener stopped, call `network.setSavedPeers` with `{"peers":[]}` to clear or supply up to 32 canonical direct TCP or QUIC endpoints in the same format as `network.bootstrap`. Include a pinned identity on every line. Version 1.10 requires distinct identities. Version 1.11 accepts distinct addresses for the same identity. The result is the saved array in input order. Confirm replacement with the user. An active listener returns NETWORK_RUNNING.
- Malformed parameters return INVALID_PARAMS. Invalid, duplicate or excessive entries return INVALID_ADDRESS before replacement. Unreadable or invalid local data returns NETWORK_UNAVAILABLE. A closed archive returns ARCHIVE_CLOSED. Starting a network never reads this list implicitly.

For a round-trip vector use the valid bootstrap endpoint below as the only array item, then close and reopen the same archive with the same account. The result must equal the supplied array. See the [JavaScript contract test](../interop/client-api.test.mjs) and [storage decision](adr/0028-trusted-peers.md).

## Listener statistics

Native Client API 1.9 adds three operations. All take an empty object. Extra fields return INVALID_PARAMS. Require a live session and an attached archive, with the same errors as network.status. A worker failure returns NETWORK_UNAVAILABLE. Older clients may keep using network.status unchanged. Browser sessions do not expose these operations.

The following stopped-state vectors are exact JSON results. Stop, close or logout discards all measurements. Reopening an archive starts offline.

```text
{"connected":0,"waiting":0,"receivedBlocks":"0","sentBlocks":"0","receivedBytes":"0","sentBytes":"0","retries":"0","lastError":null}
[]
{"running":false,"active":0,"lastSuccess":null}
```

- `network.statistics` counts distinct connected identities and disconnected explicit retry targets. Decimal strings count newly stored remote blocks, submitted block replies and successful local gossip publications, incoming and submitted application payload bytes and scheduled maintenance dials for retry targets. Byte counts include inventory packets and received duplicates. They exclude transport overhead and per-recipient gossip fanout. Submission cannot confirm delivery. The most recent failure persists until stop. Its category is null, dial, request, timeout or sync.
- `network.peers` returns the union of connected identities and explicit retry targets. Each item has a base58 transport `id`, a boolean `connected` and a boolean `pinned`. No address or message identity is included. A transport identifier is linkable. Avoid diagnostic logging.
- `sync.status` reports a boolean listener flag, the number of peers with outstanding pulls and nullable decimal Unix seconds in UTC for the last completed peer inventory. A zero active count does not guarantee current history. Since application 0.27.0 a [short probe](adr/0029-inventory.md) does not update lastSuccess.

Separate calls may observe different instants. Rust and the typed Messenger bridge can read all three at once with `network_activity`. See the [independent process checks](../interop/client-api.test.mjs).

### Messenger diagnostic export

Messenger 0.69.0 can copy one reviewed listener snapshot as JSON. This is a local presentation format. It adds no method, message or upload to Client API 1.24.0. Other clients can construct the same report from `network.statistics` and `sync.status`.

| Field | Value |
|---|---|
| `format` | Literal string `lotsofus-network-v1` |
| `running`, `completedComparison` | Listener flag and whether `lastSuccess` is present, both booleans |
| `connected`, `waiting`, `active` | Integer peer counts from the snapshot |
| `lastError` | `dial`, `request`, `timeout`, `sync` or null |
| `receivedBlocks`, `sentBlocks`, `receivedBytes`, `sentBytes`, `retries` | Unsigned decimal strings of up to 20 digits without leading zeros except zero itself, or null if malformed |

Build a fresh object with only these fields. Never include a peer list, account, address, timestamp, message, exception or key. Present the exact report before copying and discard it on cancellation. Counts can still reveal activity patterns. Clipboard data may be accessible to other applications.

## Launch consent

Native API 1.17 adds a device-local launch grant. Read `network.savedPeers`, display the exact list, explain that peers can observe launches and call `network.setStartupPeers` only after approval. An empty array revokes the grant. Example request body `{"peers":[]}` returns `[]`. Require a stopped network for writes. Any other nonempty list must match the saved endpoints in order or the call returns INVALID_ADDRESS. Replacing the saved list revokes the grant first, even if the subsequent write fails.

Read `network.startupPeers` with `{}` after a fresh healthy archive open. Missing or mismatched approval yields `[]`. If nonempty, use the result as `peers` in `network.bootstrap` with `discover` false and no explicit listen address. Never enable discovery, relay or background service from this grant. Stop applies to this session. Revoke separately. These calls use the saved peer errors including ARCHIVE_CLOSED, NETWORK_RUNNING on writes and NETWORK_UNAVAILABLE on damaged preferences. Treat missing methods or failures as offline. See [ADR 0033](adr/0033-startup.md).

## Alternate routes

Starting with native Client API 1.11, group distinct direct addresses for the same destination in `network.bootstrap` and `network.setSavedPeers`. No new fields are required. The limit is 32 address entries overall. Identical address strings are invalid in saved lists. An active `network.connect` request replaces the entire retry group for that ID with the supplied endpoint. A one-shot dial does not modify the group. Stop to discard active retry groups. No caller-supplied route authorizes an identity change.

Native API 1.14 adds `network.connectRoutes` (Dart `RouteSession`). Pass only `peers`, an ordered array of one to three distinct canonical direct or circuit addresses for the same final peer. Each circuit must use the relay explicitly selected at startup. A successful call returns `true` and replaces that identity's in-memory retry group until stop. Existing connections may remain open. Invalid addresses or mixed IDs return `INVALID_ADDRESS` before changing the group. A self target or more than 32 total pinned addresses returns `NETWORK_UNAVAILABLE`. Other errors match `network.connect`. Older callers may keep using a single address.

Each `network.peers` item now also includes `routes`, the distinct active transport labels in lexical order. The labels are `quic`, `relay` and `tcp`. A disconnected peer has an empty list. A direct upgrade may briefly show both paths. A direct connection to a relay service is distinct from a circuit to the final peer. Clients should tolerate missing or unfamiliar labels.

Application 0.81.0 also searches approved alternatives promptly after the last active connection closes or a handshake returns the wrong identity. The same retry counter includes these bounded attempts. No new user permission is implied.

For a two-route test, use one live transport ID P in `/ip4/127.0.0.1/tcp/4101/p2p/P` and `/ip4/127.0.0.1/tcp/4102/p2p/P`. Expect one peer in `network.peers`. Alternate path availability and expect both to carry verified history. An unrelated node on either address must receive no history. The [independent process tests](../interop/client-api.test.mjs) allocate temporary ports.

Before using multiple routes, check the API version. A 1.10 reader rejects a saved list with repeated IDs. Save one endpoint per identity before downgrading. Archive access remains available. No change to circuit reservation or the v1 wire protocol is required.

## Peer network

Native API 1.21 adds `network.discover` (Dart `DirectorySession`). Only call after explicit disclosure and consent for one session. Pass a TCP IPv4 binding in `listen` or omit for loopback. Supply zero to 32 unique canonical pinned TCP `peers` in the same scope. An empty array starts a seed without initial outgoing connections. Share its listening address independently. The reference app requires at least one approved seed. Discovery may establish unpinned connections and exchange archives. It never writes saved peers. Call `network.stop` to discard the directory. Responses, lifecycle and errors match `network.bootstrap`. Extra fields yield `INVALID_PARAMS`. Private seeds or mixed scopes yield `INVALID_ADDRESS`. On older versions offer manual dialing. The three-process [interop test](../interop/client-api.test.mjs) exercises discovery through a seed and exchange after it exits.

Native API 1.19 adds `network.traverse` (Rust `traverse`, Dart `TraversalSession`). Require separate approval to send candidate addresses to a relay for dial-back. Use the same optional `listen` and result as `network.relay`, with a required `peers` array. API 1.19 accepts one canonical pinned TCP address. Since 1.20 pass one to three distinct approved addresses in preference order. Reject duplicate or malformed entries before binding. Clients should send only one to 1.19. Relay mode without probes still accepts one endpoint. The listener defaults to loopback. Poll `network.status` for a verified external address and the circuit. Neither is guaranteed. Stop discards the probe state. Expect the same errors as `network.relay`. Empty `peers` gives `INVALID_ADDRESS`, unknown fields give `INVALID_PARAMS`. Check capabilities before use and retain manual relay support for older clients.

Client API 1.7.0 adds `network.relay` and the optional Dart `RelaySession`. Require informed consent to reveal network endpoints for [Circuit Relay v2 and direct upgrades](P2P.md#circuit-relay-v2). Start only when stopped. Pass a pinned direct TCP `address` for the relay plus optional local `listen` using the rules of `network.start`. No discovery or startup list is implied. Local success has the same result as `network.start`. A reservation is asynchronous. Poll `network.status` for a circuit endpoint. A lost reservation is retried on the ten-second timer until stop. Counts include relay connections and do not indicate delivery.

Only a relay-enabled listener accepts a circuit through one of its explicitly approved endpoints in `network.dial` or `network.connect`. Use the exact returned route, including both IDs. A malformed address, wrong relay or nested circuit yields `INVALID_ADDRESS`. Unknown fields yield `INVALID_PARAMS`. Clients on earlier API versions can keep using direct connections. Example negative vector for a stopped session with an open archive follows.

```json
{"jsonrpc":"2.0","id":66,"method":"network.relay","params":{"address":"/ip4/127.0.0.1/tcp/4101"}}
{"jsonrpc":"2.0","id":66,"error":{"code":-32024,"message":"INVALID_ADDRESS"}}
```

See the [independent caller](../interop/client-api.test.mjs) for dynamic addresses, two-way replication and an exchange after relay termination.

Client API 1.6.0 adds `network.bootstrap` and the optional Dart `BootstrapSession`. Pass a JSON boolean `discover` and an array `peers` of 0 to 32 pinned address strings. The optional `listen` follows `network.start`. Check the advertised capability before calling. Earlier clients continue to work unchanged.

With `discover: true`, require explicit user consent, bind IPv4 0.0.0.0, announce via mDNS and dial discovered peers. This can expose your presence and archive across connected interfaces. No discovered endpoint becomes a saved contact. A missing or wrongly typed parameter or extra field returns `INVALID_PARAMS`. An unsupported address, excessive list or discovery on a restricted binding returns `INVALID_ADDRESS` before startup. The entire list is validated first. Each receiver retries a startup group until stopped. A successful snapshot confirms listener startup only. Stopping forgets all targets. Example vectors follow.

```json
{"jsonrpc":"2.0","id":64,"method":"network.bootstrap","params":{"discover":false,"peers":[]}}
{"jsonrpc":"2.0","id":65,"method":"network.bootstrap","params":{"discover":false,"peers":["bad"]}}
{"jsonrpc":"2.0","id":65,"error":{"code":-32024,"message":"INVALID_ADDRESS"}}
```

Run each request on a separate stopped session with an open archive. The first returns the same snapshot as `network.start` on loopback. The second leaves the session offline. See [process tests](../interop/client-api.test.mjs) for two-way traffic with dynamically assigned peers.

Client API 1.4.0 introduced four optional methods. Version 1.5.0 adds `network.connect` without changing `network.dial`. Require an active account and open archive. Check `core.getCapabilities` first. Dart clients use `NetworkSession` and optional `ReconnectSession`. The Rust session owns the listener. It never gives peers access to the API pipes.

| Operation | Contract |
|---|---|
| **`network.start`** | Omit `listen` for `/ip4/127.0.0.1/tcp/0`. Pass a string to bind a specific IPv4 interface. Port zero requests an available port. Starting twice fails. |
| **`network.status`** | Read the same snapshot as start. Before startup and after stopping, return `{"running":false,"addresses":[],"peers":0}`. |
| **`network.dial`** | Pass one `address` string. A `true` result means a single connection attempt was queued. A failed handshake or unreachable peer can leave the count unchanged. Retry explicitly. |
| **`network.stop`** | Shut down the worker and all connections. Return `true` even when already stopped. Closing the archive, logging out or ending the process also stops it. |

Use `/ip4/<IPv4>/tcp/<port>` for Noise and Yamux or `/ip4/<IPv4>/udp/<port>/quic-v1` for QUIC. Append `/p2p/<PeerId>` only when dialing. Use a nonzero destination port and a concrete address. Endpoints are limited to 256 UTF-8 bytes. DNS names, unselected relays, additional protocols, multicast and limited broadcast are rejected. Only use the wildcard bind `0.0.0.0` with explicit consent. Loopback restricts incoming connections, while explicit outbound dials can reach other hosts.

A snapshot contains `running` (boolean), `addresses` (array of local strings with the current transport ID) and `peers` (integer count of connected peers). Refresh after a wildcard bind as interfaces can appear later. A transport ID changes with each start. It does not verify a contact card. The default has no mDNS, peer directory, persisted endpoints or automatic redial.

With explicit permission use `network.connect` and the same `address` syntax as `network.dial`. Success means a retry target was accepted. The worker stores up to 32 explicit address entries in memory. A new endpoint replaces the old address for the same ID. It attempts promptly and retries disconnected targets on the ten-second comparison timer. Starting with application 0.24.0, a timeout on the current sync request to a retry target closes that connection. A later connection starts a fresh comparison from the newest records. Keep the listener open and poll archive status. Do not resubmit local sends to trigger recovery. Peer count alone cannot show transfer progress. See [ADR 0026](adr/0026-stalled-peers.md). A self target or full list returns `NETWORK_UNAVAILABLE`. A one-shot dial does not alter existing retry targets. Stop the listener to cancel all retries. A restarted ephemeral remote has a different identity and needs a new, independently obtained address.

[Profile v1](P2P.md) compares inventories on connect and every ten seconds while connected, extending to twenty seconds on an unchanged single-page inventory. Peers fetch missing signed blocks newest first across all journals. Live announcements after durable sends are best effort. A connection or a local commit cannot prove recipient delivery. No new JSON notifications are emitted. Refresh archive counters and participant lists explicitly. Chain and tip describe the last local journal check. A local send rechecks continuity before signing. An incoming record never advances a signing checkpoint in the transport worker.

Messenger polls counters every two seconds on visible, resumed conversation routes. It refreshes on count or UTC day changes and defers thread replacement while scrolling back, paging or sending. Manual refresh remains available. No protocol events or delivery confirmations are implied.

### Two local processes

After building the API, run this Python example from the repository root. Add `.exe` to the binary path on Windows. The second account catches up with an offline write using two separate temporary archives.

```python
from pathlib import Path
from tempfile import TemporaryDirectory
from time import monotonic, sleep
from examples.python.lotsofus import Client

binary = Path("target/debug/lotsofus-api")
with TemporaryDirectory() as root, Client(binary) as a, Client(binary) as b:
    for peer, name in [(a, "one"), (b, "two")]:
        peer.call("account.register", nickname=name)
        peer.call("account.confirmRecoveryPhrase")
        peer.call("archive.open", root=str(Path(root, name).resolve()))
    account = a.call("account.getProfile")["accountId"]
    card = b.call("account.getContactCard")["card"]
    a.call("messages.send", card=card, text="sample")
    endpoint = a.call("network.start")["addresses"][0]
    b.call("network.start")
    b.call("network.dial", address=endpoint)
    deadline = monotonic() + 20
    while not b.call("messages.list", accountId=account):
        if monotonic() >= deadline:
            raise TimeoutError("No matching record")
        sleep(0.1)
    assert b.call("network.status")["peers"] == 1
    b.call("network.stop")
    a.call("network.stop")
```

## History settings

Version 1.5.0 adds three optional methods for an open archive. Use `HistorySession` in Dart. The value of `days` is a JSON string containing `all` or a positive decimal integer from 1 to 4294967295, with no signs, spaces or leading zeros. Invalid or extra fields yield `INVALID_PARAMS`. The period applies to every journal and includes the current UTC day. See [retention rules](adr/0007-history.md).

- `history.get` takes no parameters and returns the saved choice, for example `{"days":"all"}`. It never removes files.
- `history.set` takes only `days`. Require deliberate consent in your client before submitting a finite value. It saves the local preference, verifies old segments, removes eligible ones, updates the shared inventory and reconciles the device checkpoint. The result has decimal string counters for whole files, for example `{"days":"7","removed":"1","preserved":"0"}`. Preserved expired segments stay off the network.
- `history.maintain` takes no parameters and returns the same result shape. It applies the existing preference on the first check after attachment and when the UTC cutoff changes. Repeated checks in the same window return zero counts. Messenger invokes it after opening the archive and once a minute while active. Other clients can choose when to invoke it. `archive.open` itself remains non-destructive.

Use an absolute, isolated temporary directory for tests. A storage failure may leave the new preference saved and a partial cleanup. The API detaches the archive on such failures. Correct the storage issue and reopen before retrying. Cleanup cannot erase peer copies. An expanded window can fetch missing signed records on subsequent comparisons only if another peer retained them. The protocol and LOT format are unchanged. See [the decision](adr/0017-foreground-sync.md).

```python
from pathlib import Path
from tempfile import TemporaryDirectory
from examples.python.lotsofus import Client

with TemporaryDirectory() as root, Client(Path("target/debug/lotsofus-api")) as api:
    api.call("account.register", nickname="Sample")
    api.call("account.confirmRecoveryPhrase")
    api.call("archive.open", root=str(Path(root).resolve()))
    assert api.call("history.get") == {"days": "all"}
    assert api.call("history.set", days="30")["days"] == "30"
    assert api.call("history.maintain")["removed"] == "0"
    assert api.call("history.set", days="all")["days"] == "all"
```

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
| -32018 | `INVALID_CARD` | Malformed contact card or failed binding |
| -32019 | `INVALID_TEXT` | Blank text or more than 1024 UTF-8 bytes |
| -32020 | `UNSAFE_JOURNAL` | Continuity warning prevents a safe append |
| -32021 | `CLOCK_ERROR` | Invalid system time or time before the signed tip |
| -32022 | `NETWORK_RUNNING` | Stop the active listener before restarting |
| -32023 | `NETWORK_STOPPED` | Start a listener before dialing |
| -32024 | `INVALID_ADDRESS` | Unsupported listener or unpinned or malformed peer address |
| -32025 | `NETWORK_UNAVAILABLE` | Binding, scheduling or worker failure. Stop and retry |

`INVALID_NICKNAME` also applies to a missing or invalid sender nickname. `ARCHIVE_UNAVAILABLE` includes an uncertain commit or a failed address book operation. Reload the protected device when another session changed it.

A relative root, malformed journal ID or noncanonical block number returns `INVALID_PARAMS`. A well-formed hex string containing an invalid signed record returns `INVALID_BLOCK`.

## Trust boundary

Anyone who obtains the phrase can assume the account and decrypt available past messages. Use disposable accounts only. Keep both pipes private. Do not log, trace, forward or persist requests, replies or phrases. Never pass a phrase on a command line. The adapter assumes a trusted parent and provides no remote authentication. A nonterminal handle alone does not ensure confidentiality. No API exports raw private keys. Memory erasure cannot be guaranteed for JSON, managed strings, pipes or UI buffers. See [Security](../SECURITY.md).
