# LotsOfUs changelog

## 0.82.0. Message requests in native Messenger

- **Message requests.** In native Chats, open Requests to review unfamiliar senders by their full account ID. Requests do not trigger Android alerts. Verify a contact card separately to move the sender into Chats. The browser keeps its existing list.
- Native Messenger now uses the [inbox snapshot](docs/API.md#native-inbox) for Chats, Contacts and background checks. Unknown senders stay out of ordinary chat counters. An inbox read error never enables an unfiltered fallback.

## 0.81.0. Native inbox architecture

- **Incoming conversations.** The new native inbox API separates unknown senders from saved contacts. This release keeps Messenger's existing chat list. Opening an inbox summary sends no receipt and does not change read progress.
- [Native inbox](docs/API.md#native-inbox) adds `inbox.read` to Client API 1.25. Older callers keep `conversations.list` and the same raw history.

## 0.80.0. Private invitations in native Messenger

- **Private invitations.** Ask the recipient for their public contact card. In My card, choose Create invitation, turn on Private invitation and paste their card. Compare the full account ID over a trusted channel before sharing by QR or clipboard. In Add contact, scan or paste the code, check the sender's full ID and choose Save contact. The code has no network addresses or expiry. Every device restored to the recipient account can reuse it. The recipient can pass on your public card. This feature does not limit incoming messages.
- Native [Client API 1.24](docs/API.md#private-contact-exchange-since-1240) supports `lots:2:`. Use the [profile and test vectors](docs/INVITATIONS.md#private-invitation-v2) for independent implementations. Reject unsupported codes without falling back to `lots:1:`. Ordinary cards, the browser, LOT and replication keep their previous behavior.

## 0.79.0. Private invitations during partitions

- **Private invitation preview.** A code can be checked offline in Add contact. Copies work for the same account on either side of an outage. Sharing from My card does not publish an invitation to the replicated archive. A message still needs a working route to synchronize.
- The [Linux Docker checks](simulator/README.md) exercise copied private invitations during a partition. Two devices of the same account can open the same envelope. A third account cannot. Neither archive accepts the envelope as a message.

## 0.78.0. Recovery and existing invitation contacts

- **Private invitation preview.** In My card select Create invitation, enable Private invitation and verify the recipient's card before sharing. After restoring, open the same code in Add contact. A second acceptance keeps the original saved card and chat history. Always check the full sender ID. Older clients can still use ordinary invitations.
- [Recovery tests](docs/INVITATIONS.md#recovery-and-upgrades) reopen the archive, restore both participants into new journals and check old LOT bytes. Private acceptance keeps an existing verified card for that account.

## 0.77.0. Private invitation preview in Messenger

- **Private invitation preview.** In My card choose Create invitation, switch on Private invitation, paste the recipient's public card and check their full ID before sharing by QR or clipboard. In Add contact, scan or paste the code and compare the issuer ID before Save contact. No addresses are included. Public invitations remain available.
- Messenger uses only the native [Client API private invitation methods](docs/API.md#private-contact-exchange-since-1240). Its camera and paste flows share the same review. Unsupported clients must not fall back to public sharing. The PWA still supports ordinary cards only.

## 0.76.0. Private invitations in the native API

- **Private codes for native clients.** The new API can address an invitation to one account. Verify the intended person's full ID before sharing. All devices with that account's recovery keys can use the same code. Messenger support follows separately.
- [Client API 1.24](docs/API.md#private-contact-exchange-since-1240) adds native creation, read-only preview and explicit acceptance. v1 methods keep their behavior. The browser does not implement these operations.

## 0.75.0. Recipient-bound invitation profile

- **Invitation formats.** Messenger still shares ordinary public invitations. A separate private code format is available for interoperability testing. Never paste recovery words into any invitation field.
- Implement the [v2 contact profile](docs/INVITATIONS.md#private-invitation-v2) using the published examples. Rust and JavaScript exchange fresh invitations in both directions. The Messenger API and existing v1 clients are unchanged.

## 0.74.0. Invitation design decision

- **Invitation privacy.** Public invitations still work. The planned private option will require the recipient's verified card and will carry no network addresses. It will remain reusable by devices of that account.
- [ADR 0036](docs/adr/0036-invitations.md) selects account-bound encryption for private contact exchange. No global single-use promise, expiry, activity budget or change to replication is part of the decision.

## 0.73.0. Offline invitation behavior

- **Offline invitations.** Two devices restored from the same words can read the same ordinary invitation independently. Scanning on one device never consumes a code on another. Contact lists stay local.
- The [offline checks](docs/INVITATIONS.md#offline-checks) use independent processes and a clock model. No real clock is changed. Offline acceptance cannot prove that a copy has never been used elsewhere.

## 0.72.0. Comparing invitation limits

- **Sharing invitations.** A copied public code can be reused. Checking the clock or remembering a scan on one phone cannot prevent a second phone from opening the same code. Verify the account before saving it.
- The [comparison of invitation limits](docs/INVITATIONS.md#comparison) covers who can enforce each restriction, which data it exposes and the effect of replacing a device. Native invitation v1 remains unchanged.

## 0.71.0. Invitation risks and consent

- **Sharing invitations.** Anyone with an ordinary invitation can inspect and copy the card and addresses. Share only routes you intend to disclose. A preview neither adds a contact nor starts networking.
- Read the [invitation threat model](docs/INVITATIONS.md). Contact approval and archive replication are separate. No invitation change can enforce a global storage limit.

## 0.69.1. System verification after a focus change

- Wait for Flutter to regain focus if a successful system challenge completes while the window is inactive. Discard the result if the app hides, pauses, detaches or takes longer than three seconds to resume.
- Check **App lock** in Settings after upgrading. An earlier failed attempt may have left the switch off. No account, archive, API or protocol migration is needed.

## 0.69.0. Private network diagnostics

- **Export diagnostics.** In Network statistics select Export diagnostics. Review the frozen report before copying. It omits addresses, IDs, timestamps, keys and message text. Counts can still reveal activity patterns. The clipboard may be visible to other apps.
- The lotsofus-network-v1 JSON report uses only aggregate values from network.statistics and sync.status. Unsupported error categories and malformed counters become null. No telemetry service or upload is involved.

## 0.68.0. Optional system app lock

- **App lock.** In Settings enable App lock with your device PIN or biometrics where available. Lock now covers all routes. A cold start or return after hiding or pausing the app requires local verification. Optional background synchronization continues. Keep recovery words offline before enabling.
- The host uses local_auth on Android and Windows. This UI lock stores a nonsecret preference, adds no API password and does not change archive encryption, key storage or recovery. It cannot stop someone with access to app data or the same OS credentials. Browser sessions have no app lock.

## 0.67.0. Contact fingerprint comparison

- **Verify contact.** Tap the shield in a native direct chat to compare the entire account fingerprint. Scan the other person's invitation on Android or paste it on desktop. Use an independent trusted channel. A matching account cannot prove who controls the device.
- Display the existing 32-byte account ID as eight groups of eight hexadecimal digits. Compare the full authenticated contacts.previewInvitation result with the expected conversation ID. Ignore routes and avoid changing contact or network settings.

## 0.66.0. Independent chat and contact navigation

- **Switching between lists.** Chats and Contacts keep separate search text and scroll positions during navigation on phones and larger screens. Use Ctrl+1 for Chats, Ctrl+2 for Contacts and Ctrl+3 for Settings. Close search to clear the current query. Search text stays in memory.
- Messenger retains local tab state without reopening the archive or adding background queries. Contacts and Chats still use conversations.list through the public API.

## 0.65.0. Automatic history retrieval after recovery

- **Recover history when saved.** After a successful phrase restore, select Recover history when saved and enter a verified peer address. Review it before saving. The new journal starts retrieval on a healthy archive. The address applies to this session only. Leave it off to remain offline.
- Bind one-time recovery consent to both identifiers from account.restore. After device resume compare both IDs before archive.open and network.bootstrap. Do not copy the recovery source into saved peers or startup consent.

## 0.64.0. Persistent direct outbox

- **Outbox.** In a direct conversation open Outbox for retained sends without a matching acknowledgement. Check connection requests synchronization on an existing listener. The original signed messages survive restart until local history expires. An absent acknowledgement does not imply failed delivery.
- Rebuild each outbox page from messages.list and messages.receipts. network.refresh hints at an existing listener. Never repeat messages.send on a timeout. No duplicate queue file, background grant or disk index is needed.

## 0.63.0. Prefer synchronized routes

- **Reconnecting.** When several approved routes lead to the same identity, the next connection tries the last route that completed synchronization first. A timeout moves the next attempt to an alternative. No performance history is stored on disk.
- The transport uses the exact outbound connection that answered the sync request. A connection alone does not promote a route. Existing rotation and burst limits still apply. See [route selection](docs/adr/0031-routes.md).

## 0.62.0. Sharing available peer addresses

- **Sharing live addresses.** In an empty direct chat draft choose Share peer addresses to see your direct listeners and saved routes. Connected identities appear first among saved peers. A listed address can still be unreachable. Only selected addresses enter the draft.
- Use network.status and network.peers to annotate saved addresses before contacts.createInvitation. A connected transport identity does not prove a specific address works. No automatically learned endpoint leaves the device.

## 0.61.0. Resilient automatic connections

- **When a launch starts offline.** If the approved listener cannot start temporarily, Messenger retries after two seconds and again four seconds later. Open Peer network to take manual control. No listener starts by default.
- On a transient NETWORK_UNAVAILABLE during approved startup, recheck archive health, listener state and network.startupPeers before network.bootstrap. Rescan, manual network control, recovery and logout cancel pending attempts.

## 0.60.0. Public beta preparation

- **Testing the beta candidate.** Follow the [beta checklist](docs/BETA.md) with disposable accounts. Confirm the package hashes, test recovery into an empty archive and check which data stays local. Avoid sensitive conversations. Physical power consumption and public NAT reachability need separate evaluation.
- The release verifier now checks for unsafe archive paths, links, duplicate targets and common private files. A separate recovery test checks that signed confirmations and groups survive replication while drafts and saved routes stay local.

## 0.59.0. Lower idle polling and bounded cached pages

- **Android idle mode.** With background sync enabled, an unchanged archive can take up to a minute between notification checks. Activity and returning to the app restore five-second checks. At the newest position, pausing or memory pressure releases older chat pages. Load them again from local history. Drafts and retained LOT files stay intact.
- A simulated ten-minute idle test counts fourteen service checks and verifies catch-up. Memory-pressure tests exercise scrolling and reloading from the same cursor. These measurements do not establish physical battery consumption.

## 0.58.0. Explicit encrypted confirmations

- **Confirm receipt.** Tap an incoming direct message from a saved contact, choose Confirm receipt and approve the send. This creates a separate signed encrypted record with public metadata. The sender sees Recipient acknowledged only when a matching confirmation arrives. It proves an account action, without establishing who read the text. Opening a chat alone sends nothing.
- Native Client API 1.23 adds `messages.acknowledge` and `messages.receipts`. See [R1](docs/CLIENTS.md#receipt-text-profile-r1) for the encrypted control envelope. Older clients may show it as plain text. The browser has no receipt controls.

## 0.57.0. Live group activity and private drafts

- **Group activity.** An open group refreshes at the latest message. Older pages keep their reading position. Existing groups retain drafts on the same saved device and show unread counts. With Android background sync enabled, a generic alert can signal new group messages without showing the sender, group or text.
- Native Client API 1.22 exposes `groups.activity`. Use the returned local key with the draft calls and mark incoming pages by sender. The G1 format and the original group methods are unchanged.

## 0.56.0. Optional Kademlia discovery

- **Public peer discovery.** Enable all interfaces and Public peer discovery, enter approved public TCP startup peers and start the listener. This session may share your public addresses and transport ID, contact unknown peers and sync encrypted journals with them. Stop to discard learned routes. No public seed is bundled.
- Client API 1.21 adds `network.discover` for voluntary Kademlia routing. Native clients can start an isolated seed with an empty list. No accounts, nicknames, messages or private keys are stored in the DHT. See [directory scope](docs/P2P.md#optional-directory).

## 0.55.0. Approved relay failover

- **Relay failover.** With Check public reachability enabled, enter one to three approved TCP relays on separate lines. The app attempts one reservation at a time in order. Refresh the network screen to find and share the new circuit after a switch. Each listed relay may see your addresses.
- Client API 1.20 extends `network.traverse` to an ordered pool. Validate the entire list before startup. A failed reservation can rotate without reopening the archive or resetting its listener.

## 0.54.0. Opt-in public reachability probes

- **Public reachability.** To try direct connections with relay fallback, allow all interfaces, enter a trusted TCP relay and enable Check public reachability before starting. The relay can see local and public addresses and try a connection back. Turn this on only for a trusted operator. NAT and firewall rules can still block direct access.
- Native Client API 1.19 adds `network.traverse` for AutoNAT v1 with DCUtR and Circuit Relay v2. Legacy relay calls do not enable AutoNAT. The optional protocol leaves LOT and signed messages unchanged.

## 0.53.0. Android network handover

- **After a network change.** Android now reacts to changes on the same connection, including updated routes. A busy listener gets two delayed retries. Losing the link or closing the account cancels pending retries.
- The Android callback sends only availability flags. The client checks `network.status` before `network.refresh` and retries only `NETWORK_UNAVAILABLE` after two and four seconds. The existing transport retry schedule remains independent.

## 0.52.0. Reviewed QR connections

- **Connect from an invitation.** Choose listening address can include a live IPv4 address in a QR code. Check the account and address separately. Select Connect once and then Save and connect to make one request. This starts a loopback listener if needed. The contact stays saved if the request fails.
- The native invitation flow composes `network.status`, `network.start` and `network.dial` after card verification. No route is saved. The address list is outside the card signature.

## 0.51.0. Guided account setup

- **Setting up your account.** Check your public nickname on Review. Edit nickname returns to the original input without creating keys. Back up all 24 words privately. After confirmation, Ready offers device storage on supported platforms before the public identifiers.
- The three steps use the existing registration handle and explicit backup confirmation. Editing returns to the same nickname editor. No network or storage permission is implied by completing registration.

## 0.50.0. Public alpha test preparation

- **Testing the alpha.** Use disposable accounts only. Read the [alpha guide](docs/ALPHA.md) before installing or upgrading. It explains how to check the packages, test recovery and report failures without sharing private data.
- With Python 3.11 or later, run `python -B tools/verify_packages.py DOWNLOAD_DIRECTORY` on all four downloads. Integrity checks cover the release manifest and platform packages. Group screens have a 95% line coverage gate.

## 0.49.0. Targeted archive reads and quiet peer checks

- **Quiet connections.** Repeated checks of an unchanged small archive use fewer requests. If a live announcement is lost, the next check can take up to 20 seconds on a healthy idle connection. Direct chats skip unrelated records when loading history.
- The native archive uses the existing in-memory participant metadata to narrow direct reads before decryption. Retention and replication still apply to every journal. The [idle comparison test](node/src/network.rs) checks three probes in six quiet slots after warmup.

## 0.47.0. Encrypted group conversations

- **Encrypted groups on Android and Windows.** Open Groups from Chats, choose two to seven saved contacts and review every member ID. Confirm recipients before sending. Use Refresh for new messages. Each recipient gets a separate encrypted block. Recipients can see the roster. A name alone cannot identify a group.
- Client API 1.18 adds groups.list, groups.messages and groups.send. Older clients and the browser display ordinary text envelopes. See [G1](docs/CLIENTS.md#group-text-profile-g1) for the exact format. A partial write can leave some copies committed. Check history before retrying.

## 0.46.0. Replies and copying

- **Replying in a direct chat.** Tap or hold a message and choose Reply. Edit the quote above your draft and press Send. Copy text puts only the selected message on the system clipboard, where other apps may read it.
- A reply is editable UTF-8 text with a single-line excerpt of up to 160 graphemes. Existing draft and message operations preserve it without a wire change. A quote is not proof of authorship.

## 0.45.0. Material 3 chat filters

- **Finding chats.** Choose All, Unread or Unsaved above Chats. Search narrows the selected list. Switching to Contacts or Settings keeps the filter. Wide windows show navigation labels alongside icons.
- The Unread chip counts threads with a positive unread value. The list uses conversation metadata only. An unavailable read count does not classify a thread as unread.

## 0.44.0. Android message alerts

- **Android notifications.** With background sync enabled, an incoming message can trigger a single private alert even if you immediately send a reply. Returning to the app clears the alert and keeps the service indicator.
- Background sync uses local unread counts when available. It requests a single row only for threads without counts. An unchanged archive size can still hide activity.

## 0.43.0. Faster selection of approved alternate routes

- **Automatic route search.** Approve multiple routes for the same peer. When the last connection closes or a different identity answers, the node tries another approved route promptly. If all paths fail, periodic retries continue until you stop the listener.
- The [route policy](docs/adr/0031-routes.md) limits immediate retries to one for two routes and two for larger groups per ten seconds. Discovery and one-shot connections do not expand the approved set.

## 0.42.0. Peer address exchange in encrypted conversations

- **Share peer addresses.** In a native chat, start with an empty draft. Choose up to three saved addresses and tap Insert invitation. Check the draft before sending. The recipient can select Review addresses and save verified suggestions while offline. Saving resets automatic startup. An address can reveal a private network location.
- Use `contacts.createInvitation` with selected pins and `messages.send` for [in-chat exchange](docs/CLIENTS.md). Compare `contacts.previewInvitation` with the authenticated sender before offering `network.setSavedPeers`. No network or format change is required.

## 0.41.0. Optional connection on launch

- **Connect on launch.** In Peer network, stop the listener, save verified addresses and select Connect on launch. Review the list and choose Allow. Peers can observe subsequent launches. Stop ends the current session. Choose Disable automatic startup while stopped to revoke permission. Saving a new list also disables it.
- Native clients can use `network.startupPeers` and `network.setStartupPeers` to manage [launch consent](docs/API.md#launch-consent) independently from storage and manual startup.

## 0.40.0. Reliable reconnects and staggered Android exchange

- **Reconnecting after an outage.** Keep Messenger open while an approved route comes back. An archive can reject a second connection while an earlier one is closing. This release fixes a case where that rejection blocked synchronization. There is no need to send the same message again.
- The native node checks connection limits before registering synchronization handlers. The [two-emulator test](docs/ANDROID-JOURNEY.md) measures offline catch-up and checks the independent archive after reopening it. Client API 1.16.0 and the wire formats are unchanged.

## 0.39.0. Encrypted drafts and local message search

- **Drafts and search.** Native Messenger saves drafts of up to 1,024 UTF-8 bytes separately for each contact. Reopen the same saved device and archive to continue. Drafts never travel with messages. Use **Search messages** inside a conversation to find older retained messages. Restoring from the phrase starts without drafts.
- `drafts.get` and `drafts.set` manage local text. `messages.search` reads retained messages on demand with the same ordering and cursor as `messages.list`. No search index or database is created.

## 0.38.0. Device-local unread counts

- **Unread conversations.** A badge counts incoming messages you have not opened. Opening a page in the foreground marks its incoming messages as read, including items outside the viewport on that page. Other pages stay unread. Reopening the same saved device keeps your progress. Phrase recovery starts fresh. No read receipts are sent.
- `conversations.list` adds an optional unread count. Submit incoming cursors to `messages.markRead` only for pages the user opened. [Device-local progress](docs/adr/0032-local-state.md) is encrypted separately and never appears in LOT or network traffic.

## 0.37.0. Offline message and synchronization status

- **Message status.** Native chats label each outgoing message **Saved locally**. The thread header distinguishes offline, waiting for peers, a history check and a connected listener. Delivery is unconfirmed in every state. You can keep writing offline.
- Use the return from `messages.send` for local persistence. Use `network.statistics` and `sync.status` for listener activity. None of these methods reports recipient delivery or a read receipt.

## 0.36.0. Approved fallback routes and active transports

- **Alternative routes.** On a running network select **Reconnect until stopped** and enter up to three addresses for the same peer, one per line. Put the preferred route first. A circuit works only through the relay you selected at startup. Open **Network statistics** to see TCP, QUIC or Relay for each connection.
- Use `network.connectRoutes` to replace one retry group during a session. `network.peers` reports active transports, including overlapping paths during a direct upgrade. The wire format stays unchanged.

## 0.35.0. Retry on network changes

- **Changing networks on Android.** When a default network becomes available or Messenger returns to the foreground, an active listener checks its existing routes again. Keep typing or reading while offline. A stopped listener stays stopped. Reconnection depends on a reachable peer with the same transport identity.
- Native clients can send `network.refresh` with `{}` after a connectivity change. The worker coalesces hints, keeps active pulls and leaves the ten-second retry timer in place.

## 0.34.0. Reviewed startup peers

- **Reconnect to saved peers.** Choose Review saved peers in Peer network. Deselect any addresses you want to skip, then choose Start selected. The saved list stays intact. Stop network ends retries. Reopening the app leaves networking off.
- The reviewed startup action reads `network.savedPeers` and passes a snapshot of the selection to `network.bootstrap` with discovery disabled and a loopback listener. Draft endpoints and relay settings are excluded.

## 0.33.0. Nearby discovery over Wi-Fi

- **Nearby Wi-Fi.** On each device choose Peer network, Use nearby Wi-Fi and Start discovery. This announces your presence and listens on all IPv4 interfaces. Use a trusted network. No Internet connection or saved peer is required. If the access point isolates clients, try a verified address on a reachable network. Stop network ends discovery.
- The nearby action calls `network.bootstrap` with discovery enabled and an empty peer list. Android requests multicast reception only for the active discovery session. Manual addressing stays available.

## 0.32.0. QR invitations

- **Share by QR.** On Android or Windows, open My card, Create invitation and Show QR code. On Android choose Add contact and Scan QR code. If the camera is unavailable, choose Paste instead. Always compare the account ID before saving.
- QR codes carry the original Invitation v1 text. Native Android scans locally with a bundled model. Windows supports display and paste. The temporary web client still uses bare cards.

## 0.31.0. Offline contact invitations

- **Native invitations.** Open My card and choose Create invitation. Share a public card alone or include up to three network addresses. In Add contact, paste the invitation, verify the account ID and save the card. Check addresses separately before copying them into Startup peers.
- Native clients can create and preview [Invitation v1](docs/CLIENTS.md#invitation-v1) through [two API methods](docs/API.md#native-invitations). Saving a card leaves the trusted peer list unchanged.

## 0.30.0. Integrated load tests

- Run two concurrent writers through an independent archive on loopback. Compare exact signed records, read both pages after reopening and check that the third account sees no plaintext.
- Add a dedicated Linux Docker load matrix with two isolation controls, nine recovery trials and three deterministic replays. CI checks the report reader with synthetic text only. A separate Linux job exercises 256 messages through the optimized API before packaging.
- Record the [Linux Docker recovery results](simulator/README.md#reference-results-for-0300) and [three Windows release runs](QUALITY.md#integrated-load-tests).
- Keep Client API 1.11.0, P2P v1, LOT v1 and existing device data unchanged.

## 0.29.0. Alternate pinned routes

- Supply multiple distinct direct addresses for one peer. Group by verified identity and rotate which address is tried first after a disconnection.
- Native Client API 1.11.0 permits alternate addresses for one identity in saved lists and startup. Earlier releases require one saved address per identity. P2P, LOT and account formats remain compatible.

## 0.28.0. Reduce idle Android polling

- Cancel conversation, recovery and statistics timers while the app is not resumed.
- Space Android background notification checks up to 30 seconds apart during idle periods. Resume five-second checks on activity or foreground return. Core sync and archive formats are unchanged.

## 0.27.0. Bound repeated inventory traffic

- Continue probing the newest page every ten seconds. Defer at most five unchanged tails before a full comparison.
- A changed page, a missing recent record, a new connection after disconnection or a history window change triggers normal comparison. No migration or wire change.

## 0.26.0. Local trusted peer lists

- Save up to 32 direct endpoints per account and archive after confirmation. Loading the list fills the startup form without starting the listener.
- Add native Client API 1.10.0 methods for reading and replacing the list. No migration or wire changes.

## 0.25.0. Listener statistics and sync progress

- Inspect active comparisons, disconnected targets, retries, payload counters and the latest failure in Messenger.
- Add network.statistics, network.peers and sync.status to the native Client API. Older methods and P2P v1 remain compatible. No file migration is required.

## 0.24.0. Recover stalled history transfers

- Close the affected connection when a current synchronization request to an explicit retry target times out. Retry on the existing maintenance cycle using the same peer identity.
- Request a fresh outgoing port for managed dials. Ignore stale failures and keep one-shot dialing available.
- Test startup with the only peer unavailable, a silent interruption during the first inventory page, offline writing and two-way catch-up with no duplicate records.
- No migration is needed. Client API 1.8.0, P2P v1, LOT v1 and block 0.2 are unchanged.

## 0.23.0. Lower memory use when opening archives

- Stream LOT files during native startup and retention checks. Reuse a single payload buffer per file and compute writable part digests incrementally.
- Sort compact dates and numeric part numbers. Share repeated participant IDs within a journal while preserving exact filtering.
- Fail a scan if a file changes length during verification. Continue to preserve incomplete tails already present on open.
- No migration is required. Client API 1.8.0, block 0.2, LOT v1 and P2P v1 remain compatible.

## 0.22.0. Safer native archive writes

- Stage, sync and verify a complete LOT revision before publishing it. A failed preparation keeps the previous segment intact. Reopen after an uncertain write before resuming replication or changing retention.
- Detect same-size edits to the active segment and changed headers on indexed reads. Preserve damaged and conflicting segments and start a fresh part for later imports.
- Limit newly written parts to 128 KiB to bound temporary space. Existing LOT v1 files up to 8 MiB remain readable. Client API 1.8.0 and wire formats are unchanged.
- Test partial writes, interrupted processes, concurrent changes and restart with disposable archives.

## 0.21.0. Flutter Web and verified downloads

- Added an installable [Flutter PWA](https://gagarinbefree.github.io/LotsOfUs/) with offline startup, disposable accounts and manual encrypted LOT exchange. Browser sessions do not persist keys, synchronize automatically or connect to peers.
- Added Client API 1.8.0 with a portable Rust session and WebAssembly bindings. The wire and storage formats are unchanged.
- Publish signed Android APKs, Windows and Linux packages and SHA-256 checksums from tested main revisions.

- Cancel superseded GitHub Actions runs on main and isolate checks for each pull request.
- Organized GitHub Actions into project checks, independent test and build jobs for each platform and a summary with coverage and seven-day workflow downloads for Android, Windows and Linux.

## 0.20.0. Messenger destinations and local search

- Saved devices open Chats. Use Contacts to manage verified public cards and Settings to control recovery, local history and networking. A side rail replaces bottom navigation on wide displays.
- Added local search by public nickname or account ID, including unsaved threads. The account and archive remain attached across destinations. Client API 1.7.0 and all stored formats are unchanged.

## 0.19.0. Blocked paths and partitions

- Added a three-process regression with an unavailable direct TCP path, two independent writers and a third archive. Check both recovery cycles and ensure the archive cannot read the conversation.
- Added a fixed Docker resilience run with permanent separation, total loss and three recovery sizes. No format, migration or API changes.

## 0.18.0. Recover available history from peers

- Added a guided history download after offline account restoration. Choose a retention window and a pinned peer. The screen reports verified blocks and readable conversations separately.
- Added clean-device tests with a new journal, the original session closed and both directions of a conversation surviving on a peer. Client API 1.7.0 and storage formats are unchanged.

## 0.17.0. Android background sync

- Added an opt-in Android foreground service for a running peer session. Message activity notifications contain no sender, endpoint or message data. The service ends with the task and does not auto-start.
- Added Android permission, lifecycle, timeout and incoming activity checks. Client API 1.7.0 and all stored formats are unchanged.

## 0.16.0. Circuit relay and direct upgrades

- Added a dedicated optional Circuit Relay v2 process and Client API 1.7.0. Messenger can reserve a circuit through a chosen TCP endpoint, exchange encrypted records and attempt direct connection upgrades.
- Relay mode discloses network addresses. Existing listeners stay direct. No change to keys, LOT v1, P2P synchronization v1 or signed records. This is a prototype with no guarantee of traversing a particular NAT.

## 0.15.0. Opt-in LAN discovery and startup peers

- Added Client API 1.6.0 with `network.bootstrap`. Validate the complete list before creating a listener. No public directories or default seeds.
- Messenger accepts startup addresses and separately asks for LAN announcement consent. Existing one-shot connections, profiles and wire formats remain compatible.

## 0.14.0. Standalone archive node

- Added optional profile v1, a persistent transport key, pinned startup peers and periodic public counters. Default sessions remain ephemeral. No changes to LOT, block, P2P or Client API formats.
- Added a non-root [Docker image and restart test](node/README.md). Use a dedicated private directory. Configured retention applies on every launch.

## 0.13.0. Reconnect, live conversations and local history

- Added optional pinned retries for the lifetime of the listener. Repeated requests share a pending connection to the same peer. One-shot dials keep their previous behavior.
- Visible conversation views check for changes every two seconds. Drafts stay in place and updates wait while the reader is above the newest message.
- Added [Client API 1.5.0](docs/API.md#history-settings) and Messenger settings for all history or a positive number of UTC days. A finite preference applies to every journal and can remove verified local files. Back up important records before using a previously limited archive in Messenger.
- Preserved signing continuity after a trusted tip expires. Missing recent checkpoints still block writing. No migration of keys, LOT v1, P2P v1 or block 0.2 is required.

## 0.12.0. Direct peer exchange

- Added [Client API 1.4.0](docs/API.md#peer-network) with explicit start, status, dial and stop operations for Rust, Flutter and private JSON-RPC clients.
- Messenger can connect by IPv4 peer address, announce committed messages, catch up after reconnect and refresh conversations. Incoming connections default to loopback. Wider listening requires consent.
- Shared the headless libp2p adapter between the CLI and client sessions. Tested TCP, QUIC, independent processes, connection shutdown and recovery of offline messages.
- Kept saved devices, contact cards, protocol 0.2, LOT v1 and P2P v1 compatible. No migration. Automatic peer discovery in Messenger, unattended redial and delivery receipts remain out of scope.

## 0.11.0. Local text conversations

- Added six [Client API 1.3.0 methods](docs/API.md#local-messaging) for signed public cards, local writes, participant reads, earlier pages and conversations. Verified bidirectional compatibility with the independent JavaScript codec.
- Messenger can add a public card after verification, open local conversations, save encrypted text and reload history on Windows and Android. Peer delivery is pending.
- Added a protected pending record for interrupted writes and a local public address book. Existing LOT files need no conversion. Finish pending writes before changing builds. Preserve your 24 words.
- Block 0.2, LOT v1 and P2P v1 remain unchanged.

## 0.10.0. Local archive sessions

- Added [Client API 1.2.0](docs/API.md#local-archives) for opening, inspecting and closing an archive, importing a signed block and reading it by journal and number. Added an independent Node.js exchange test and a Python example.
- Saved devices in Messenger show local archive counts, continuity warnings and a rescan action. No automatic download, chat view or message creation yet.
- Core verifies the journal against its last trusted position. Version 0.9.0 credentials remain readable. Once a checkpoint has been saved, older clients cannot reopen that credential. Keep the 24 words.
- No changes to block 0.2, LOT v1 or P2P v1. Existing archives and retention settings need no migration.

## 0.9.0. Protected devices

- Added optional **Remember this device** and confirmed **Forget this device** on Windows and Android. Reopening retains both IDs. Recovery from the 24 words still starts a fresh journal.
- Added [Client API 1.1.0](docs/API.md) with `account.rememberDevice`, `account.resumeDevice`, `account.forgetDevice` and a platform capability flag. Logout preserves saved credentials.
- Added Windows Credential Manager and an Android Keystore-backed store. Refuse unconfirmed devices, damaged records and conflicting journals. Offer temporary access if the store fails. Never persist the recovery words.
- Added isolated credential tests, cross-process checks and separate coverage thresholds. Android device runtime validation is pending.
- No migration for LOT, blocks or P2P. Version 0.8.0 sessions were temporary. Restore with the phrase once to opt in.

## 0.8.0. Public Client API

- Added [Client API 1.0.0](docs/API.md) for nickname previews, registration, backup confirmation, recovery, public identifiers and signed record inspection. Build the Rust library independently of Flutter.
- Routed Messenger through the public API in the same repository. Added a CI dependency check and separate coverage thresholds for the library and optional local process.
- Added a private JSON-RPC process, a [Python example](examples/python/check_client.py) and [Node.js contract tests](interop/client-api.test.mjs). Documented all ten methods in the [README](README.md).
- Converted project documentation, contribution instructions and architecture decisions to English. Preserved multilingual fixtures.
- Sessions remain in memory. Messenger has no network or archive access yet. No changes to block 0.2, LOT v1, P2P v1 or account recovery. No archive migration required.

## 0.7.2. Account recovery in Messenger

- Enter 24 English words from the initial screen without a nickname, password or old device. Rust validates offline without creating an account on failure.
- Display both public identifiers after registration and recovery. Recovery preserves the account and renews the device journal.
- Obscure input, count words and clear on app switch or submission. Keep sessions in memory.
- Synchronization, nickname lookup and history were still pending. Protocols, LOT and independent client compatibility stayed unchanged.

## 0.7.1. In-app registration

- Added offline test account creation after preview. The shared engine handles the nickname and device on a background worker.
- Warn before registration about phrase access and session limits. Show 24 numbered words separately and hide them on blur.
- Confirmation releases the original phrase in Rust and shows the public ID. No persistent device or recovery form in this release.
- Tested identity recovery in the engine, failures, duplicate taps and session disposal. File and protocol formats stayed unchanged.

## 0.7.0. Flutter and Rust bridge

- Added Windows and Android nickname preview through flutter_rust_bridge 2.13.0. In-app registration and messaging were pending.
- Switched the UI and all READMEs to English. Preserved multilingual nicknames and the 255-byte UTF-8 limit after trimming.
- Tested native loading, binary verification streams, corrupt input, cancellation and APK contents. Documented handwritten parameters and results.
- Adopted direct publication to main for the sole owner after checks and pull requests for external contributors.
- Preserved formats, network and recovery rules without archive migration.

## 0.6.0. Synchronization simulator

- Added a [partition and recovery scenario](simulator/README.md) for 10, 100 and 1000 nodes. Compare hash sets per retention window before and after reunion.
- Added controlled time, a random seed and a delivery trace. Use permanent isolation and total packet loss as negative controls.
- Build and run in Docker on Linux, locally or through PowerShell over SSH. Keep host settings and keys private.
- Preserved block, file, request and recovery formats without migration.

## 0.5.0. History retention

- Added `--history N` and `--history all` to the node. Inspect with `history` or change live with `history N` and `history all`.
- Count UTC calendar days including today. Shortening removes verified older segments locally. Expanding requests missing records from peers. See [policy and crash recovery](docs/adr/0007-history.md).
- Tested 90 days in two journals, phrase recovery, midnight, delayed replies, archive preservation and JavaScript compatibility.
- Retained full history by default. No block, LOT or P2P migration. Flutter settings were pending.

## 0.4.0. libp2p replication

- Added `--serve` with TCP, Noise, Yamux, QUIC v1, explicit connections and opt-in mDNS. Default to loopback.
- [Synchronization v1](docs/P2P.md) fetches newest first, repairs gaps and publishes through GossipSub. Initially unlimited history. No block or LOT migration.
- Added recovery through a third process, independent vectors and live Rust and JavaScript TCP exchange. See [ADR 0006](docs/adr/0006-p2p.md).
- Console networking only. Flutter integration, NAT traversal, public discovery and filtering resilience remained untested.

## 0.3.0. Local LOT archive

- Stored unchanged signed 0.2 records in [LOT v1](docs/LOT.md). Rebuild offsets in memory at each open without SQLite or a disk index.
- Added `--import-block DIR FILE` and `--archive-check DIR` for imports, duplicates and torn writes. Preserve damaged tails.
- Added `lotSegmentHex`, independent JavaScript segment handling, two-way Rust checks and public Rust and Dart documentation checks.
- No migration from 0.2.0. No networking, retention preference or Flutter bridge in this release.

## 0.2.0. Accounts and offline messages

- Added nickname registration, 24-word BIP39 generation and identity recovery in Rust. Each installation generates a separate signing key.
- Added signed contact cards, binary blocks and `--recovery-check`. Both parties can open an isolated record.
- Included the [profile](docs/CLIENTS.md), [vectors](interop/vectors.json), offline JavaScript example, two-way CI checks and README structure checks.
- Revised the contribution process and pull request template.
- UI limited to local preview. Flutter integration, networking, disk segments and independent audit were pending.

## 0.1.0. Foundations

- Created the Cargo workspace, in-memory store and LotsOfUs Node console check.
- Added a Flutter nickname preview with Material 3, two languages and system theme.
- Added strict Dart and Rust checks, tests, LCOV reports and GitHub Actions for Windows and Android.
- Agreed on [protocol 0.2](PROTOCOL.md), [architecture](ARCHITECTURE.md), [stack](TECH_STACK.md) and [recovery](docs/adr/0002-recovery.md).
