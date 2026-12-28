# LotsOfUs 0.82.0

[![Test and build LotsOfUs](https://github.com/gagarinbefree/LotsOfUs/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/gagarinbefree/LotsOfUs/actions/workflows/ci.yml)

## Users

LotsOfUs is a prototype messenger for communities that want to keep a shared encrypted history available through outages. Each participating device can retain all journals for a chosen period or keep a complete archive. No mining or transaction fees are involved.

**[Open the Flutter web app](https://gagarinbefree.github.io/LotsOfUs/)** | **[Download Android, Windows or Linux](https://github.com/gagarinbefree/LotsOfUs/releases/latest)**

### Browser preview

Use a disposable test account. Open the link online, wait for the first download and choose Install app or Add to Home Screen in your browser. The app can reopen offline after the cache is ready. Register a nickname and back up the 24 words or restore a test account.

1. In Contacts, share **My card**. Compare account IDs over a trusted channel before saving a card.
2. Write a message. Choose **Download .lot file** on that message and transfer the file to the other person. Text is encrypted. The recipient ID, nickname, signing key, time and size are public.
3. In Chats, use **Import .lot file** to read a complete LOT segment up to 8 MiB. Duplicate records are ignored.

**Closing or reloading the tab clears the account, messages and contacts.** Keep the words and encrypted files separately. Restore the account, check the ID in Settings and reimport the files. A new journal is created on each restore. The browser has no direct P2P connections, automatic synchronization or saved devices. Never enter a real recovery phrase into this preview.

### Native Messenger

Messenger 0.82.0 opens saved accounts in **Chats**. Use **Contacts** for public cards and **Settings** for network and archive controls. **Launch is offline by default. History recovery requires a trusted source and consent.** You can read and write while offline. Use disposable accounts and synthetic messages for testing.

**Network statistics.** Open Peer network after starting a listener, or use the recovery screen. Choose Network statistics to inspect waiting peers, retries, traffic and the last completed comparison. Counters reset on stop. One successful comparison cannot establish global completeness or delivery.

**Trusted peers.** With the network stopped, enter one verified address per line under Startup peers. Choose Save startup list and confirm. Load saved peers replaces the draft. Review it before starting the network. Save an empty list to clear it. Addresses are stored locally in plain text and may reveal your connections. The list is separate from contacts and cannot be restored from recovery words.

**Repeated synchronization.** When both archives are quiet, clients check recent records before requesting older pages. A late older message can take up to six comparison cycles to appear on a stable connection. Keep the network running.

**Battery use.** Screen refresh timers stop while the app is minimized. With Android background sync enabled, notification checks become less frequent when the archive stays quiet. New activity can take longer to trigger a notification.

**Alternate routes.** In Startup peers, enter several addresses for the same verified peer ID on separate lines. If a route fails, the app can try another authorized address. Verify every address first. Each endpoint can observe your connection attempt. If you plan to use an older version, save only one address per peer before downgrading.

**Catching up after an outage.** Two people can keep writing while disconnected. After reconnecting, leave the network running while older messages arrive. A third archive can help forward encrypted records even if neither person was online at the same time. It can still see public metadata.

**Message requests.** In native Chats, open Requests to review unfamiliar senders by their full account ID. Requests do not trigger Android alerts. Verify a contact card separately to move the sender into Chats. The browser keeps its existing list.

**Private invitations.** Ask the recipient for their public contact card. In My card, choose Create invitation, turn on Private invitation and paste their card. Compare the full account ID over a trusted channel before sharing by QR or clipboard. In Add contact, scan or paste the code, check the sender's full ID and choose Save contact. The code has no network addresses or expiry. Every device restored to the recipient account can reuse it. The recipient can pass on your public card. This feature does not limit incoming messages.

**Native invitations.** Open My card and choose Create invitation. Share a public card alone or include up to three network addresses. In Add contact, paste the invitation, verify the account ID and save the card. Check addresses separately before copying them into Startup peers.

**Share by QR.** On Android or Windows, open My card, Create invitation and Show QR code. On Android choose Add contact and Scan QR code. If the camera is unavailable, choose Paste instead. Always compare the account ID before saving.

**Nearby Wi-Fi.** On each device choose Peer network, Use nearby Wi-Fi and Start discovery. This announces your presence and listens on all IPv4 interfaces. Use a trusted network. No Internet connection or saved peer is required. If the access point isolates clients, try a verified address on a reachable network. Stop network ends discovery.

**Reconnect to saved peers.** Choose Review saved peers in Peer network. Deselect any addresses you want to skip, then choose Start selected. The saved list stays intact. Stop network ends retries. Reopening the app leaves networking off.

**Changing networks on Android.** When a default network becomes available or Messenger returns to the foreground, an active listener checks its existing routes again. Keep typing or reading while offline. A stopped listener stays stopped. Reconnection depends on a reachable peer with the same transport identity.

**Alternative routes.** On a running network select **Reconnect until stopped** and enter up to three addresses for the same peer, one per line. Put the preferred route first. A circuit works only through a relay you approved at startup. Open **Network statistics** to see TCP, QUIC or Relay for each connection.

**Message status.** Native chats label each outgoing message **Saved locally**. The thread header distinguishes offline, waiting for peers, a history check and a connected listener. Connectivity alone cannot confirm delivery. You can keep writing offline.

**Unread conversations.** A badge counts incoming messages you have not opened. Opening a page in the foreground marks its incoming messages as read, including items outside the viewport on that page. Other pages stay unread. Reopening the same saved device keeps your progress. Phrase recovery starts fresh. Marking a page as read sends nothing.

**Drafts and search.** Native Messenger saves drafts of up to 1,024 UTF-8 bytes separately for each contact and established group. Reopen the same saved device and archive to continue. Drafts never travel with messages. Use **Search messages** inside a conversation to find older retained messages. Restoring from the phrase starts without drafts.

**Reconnecting after an outage.** Keep Messenger open while an approved route comes back. An archive can reject a second connection while an earlier one is closing. This release fixes a case where that rejection blocked synchronization. There is no need to send the same message again.

**Connect on launch.** In Peer network, stop the listener, save verified addresses and select Connect on launch. Review the list and choose Allow. Peers can observe subsequent launches. Stop ends the current session. Choose Disable automatic startup while stopped to revoke permission. Saving a new list also disables it.

**Share peer addresses.** In a native chat, start with an empty draft. Choose up to three saved addresses and tap Insert invitation. Check the draft before sending. The recipient can select Review addresses and save verified suggestions while offline. Saving resets automatic startup. An address can reveal a private network location.

**Automatic route search.** Approve multiple routes for the same peer. When the last connection closes or a different identity answers, the node tries another approved route promptly. If all paths fail, periodic retries continue until you stop the listener.

**Android notifications.** With background sync enabled, an incoming message can trigger a single private alert even if you immediately send a reply. Returning to the app clears the alert and keeps the service indicator.

**Finding chats.** Choose All, Unread or Unsaved above Chats. Search narrows the selected list. Switching to Contacts or Settings keeps the filter. Wide windows show navigation labels alongside icons.

**Replying in a direct chat.** Tap or hold a message and choose Reply. Edit the quote above your draft and press Send. Copy text puts only the selected message on the system clipboard, where other apps may read it.

**Encrypted groups on Android and Windows.** Open Groups from Chats, choose two to seven saved contacts and review every member ID. Confirm recipients before sending. Use Refresh to return to the newest messages. Each recipient gets a separate encrypted block. Recipients can see the roster. A name alone cannot identify a group.

**Quiet connections.** Repeated checks of an unchanged small archive use fewer requests. If a live announcement is lost, the next check can take up to 20 seconds on a healthy idle connection. Direct chats skip unrelated records when loading history.

**Upgrading for testing.** Keep recovery words offline, finish pending writes and compare the Android certificate with a trusted build. Follow the [installation precautions](docs/ALPHA.md#before-testing).

**Setting up your account.** Check your public nickname on Review. Edit nickname returns to the original input without creating keys. Back up all 24 words privately. After confirmation, Ready offers device storage on supported platforms before the public identifiers.

**Connect from an invitation.** Choose listening address can include a live IPv4 address in a QR code. Check the account and address separately. Select Connect once and then Save and connect to make one request. This starts a loopback listener if needed. The contact stays saved if the request fails.

**After a network change.** Android now reacts to changes on the same connection, including updated routes. A busy listener gets two delayed retries. Losing the link or closing the account cancels pending retries.

**Public reachability.** To try direct connections with relay fallback, allow all interfaces, enter a trusted TCP relay and enable Check public reachability before starting. The relay can see local and public addresses and try a connection back. Turn this on only for a trusted operator. NAT and firewall rules can still block direct access.

**Relay failover.** With Check public reachability enabled, enter one to three approved TCP relays on separate lines. The app attempts one reservation at a time in order. Refresh the network screen to find and share the new circuit after a switch. Each listed relay may see your addresses.

**Public peer discovery.** Enable all interfaces and Public peer discovery, enter approved public TCP startup peers and start the listener. This session may share your public addresses and transport ID, contact unknown peers and sync encrypted journals with them. Stop to discard learned routes. No public seed is bundled.

**Group activity.** An open group refreshes at the latest message. Older pages keep their reading position. Existing groups retain drafts on the same saved device and show unread counts. With Android background sync enabled, a generic alert can signal new group messages without showing the sender, group or text.

**Confirm receipt.** Tap an incoming direct message from a saved contact, choose Confirm receipt and approve the send. This creates a separate signed encrypted record with public metadata. The sender sees Recipient acknowledged only when a matching confirmation arrives. It proves an account action, without establishing who read the text. Opening a chat alone sends nothing.

**Android idle mode.** With background sync enabled, an unchanged archive can take up to a minute between notification checks. Activity and returning to the app restore five-second checks. At the newest position, pausing or memory pressure releases older chat pages. Load them again from local history. Drafts and retained LOT files stay intact.

**Testing the beta candidate.** Follow the [beta checklist](docs/BETA.md) with disposable accounts. Confirm the package hashes, test recovery into an empty archive and check which data stays local. Avoid sensitive conversations. Physical power consumption and public NAT reachability need separate evaluation.

**When a launch starts offline.** If the approved listener cannot start temporarily, Messenger retries after two seconds and again four seconds later. Open Peer network to take manual control. No listener starts by default.

**Sharing live addresses.** In an empty direct chat draft choose Share peer addresses to see your direct listeners and saved routes. Connected identities appear first among saved peers. A listed address can still be unreachable. Only selected addresses enter the draft.

**Reconnecting.** When several approved routes lead to the same identity, the next connection tries the last route that completed synchronization first. A timeout moves the next attempt to an alternative. No performance history is stored on disk.

**Outbox.** In a direct conversation open Outbox for retained sends without a matching acknowledgement. Check connection requests synchronization on an existing listener. The original signed messages survive restart until local history expires. An absent acknowledgement does not imply failed delivery.

**Recover history when saved.** After a successful phrase restore, select Recover history when saved and enter a verified peer address. Review it before saving. The new journal starts retrieval on a healthy archive. The address applies to this session only. Leave it off to remain offline.

**Switching between lists.** Chats and Contacts keep separate search text and scroll positions during navigation on phones and larger screens. Use Ctrl+1 for Chats, Ctrl+2 for Contacts and Ctrl+3 for Settings. Close search to clear the current query. Search text stays in memory.

**Verify contact.** Tap the shield in a native direct chat to compare the entire account fingerprint. Scan the other person's invitation on Android or paste it on desktop. Use an independent trusted channel. A matching account cannot prove who controls the device.

**App lock.** In Settings enable App lock with your device PIN or biometrics where available. Wait for the prompt to close and check that **Lock now** appears. If you enabled this option in an earlier version, check the switch again after upgrading. A failed attempt leaves the previous setting unchanged. Lock now covers all routes. A cold start or return after hiding or pausing the app requires local verification. Optional background synchronization continues. Keep recovery words offline before enabling.

**Export diagnostics.** In Network statistics select Export diagnostics. Review the frozen report before copying. It omits addresses, IDs, timestamps, keys and message text. Counts can still reveal activity patterns. The clipboard may be visible to other apps.

**Large archives.** On Android and Windows, opening a local archive checks one record at a time. This reduces temporary memory use, especially with large files from older versions. The first scan still verifies every signature. Larger histories take more time and memory to index. Your history setting stays the same.

**Upgrading.** You can reopen saved devices from 0.9.0 through 0.81.0 and keep your LOT files, contacts and history settings. No conversion is needed. A previously saved finite history setting takes effect when Messenger attaches the archive. Back up any files you need before upgrading. Finish pending writes before changing builds. Builds before 0.11.0 cannot resume unfinished sends. Devices from 0.8.0 require the 24 words.

### When a connection stalls

In **Peer network**, use **Startup peers** or select **Reconnect until stopped** before connecting. You can start with every listed peer offline. Keep writing locally. When a history request times out even though the connection still looks open, Messenger can reconnect to the same peer and check for missing records, newest first. Messages already saved stay in the archive. Sending the same text again creates another message.

Leave the network running while you wait. If the other device restarted with a new peer ID, obtain its new address through a trusted channel. **Stop network** cancels the retry list. A one-time connection needs another manual attempt after it drops.

### Find nearby nodes

Open **Peer network**. For known nodes, paste up to 32 complete addresses into **Startup peers**, one per line. Start the network to retry them for this session. Nothing is selected by default.

On a trusted LAN you can also turn on **Allow connections on all interfaces** and **Discover nearby peers** on both devices before starting. This advertises your presence through mDNS and automatically connects to nearby nodes. They can request encrypted history. A discovered node is not a verified contact. Use **Stop network** to disconnect. Multicast may be filtered, especially on mobile Wi-Fi. You can always exchange addresses directly.

### Connect through a relay

If a direct connection fails, both clients can use the same trusted [relay](node/README.md#circuit-relay). A relay forwards traffic. It observes network addresses, identifiers, times and traffic volume. Direct connection attempts can reveal addresses to the other peer.

1. Stop the network on both devices. Leave discovery off and the startup list empty. Enter the full TCP relay address including its peer ID in **Relay address**.
2. Start the network and choose **Refresh** until an address containing `/p2p-circuit/` appears. The local listener alone does not confirm a reservation.
3. Copy that entire circuit address to the other participant. Enter it as the peer address and select **Connect**. Stop the network to cancel. A direct upgrade is attempted automatically. Some firewalls or NATs prevent upgrades and the circuit has time and traffic limits.

### Keep syncing on Android

Start **Peer network** and turn on **Background sync** while the app is visible. Allow notifications when prompted. A persistent notification indicates an active service. While minimized, the app checks every five seconds after activity and gradually extends the interval to 60 seconds when idle. The generic alert contains no name or text. Open the app to read messages. Android can delay or stop work. A recent incoming message may be historical, and multiple arrivals can produce one alert.

Turn off the switch to end the service, or use **Stop network** to close connections too. Closing the task or restarting the device ends the service. It never starts at boot. Keep the app open on Windows.

### Recover messages on a replacement device

1. Choose **Restore account** and enter the 24 words privately. Check the original account ID, then choose **Remember this device**. The new journal ID will differ.
2. Open **Settings**, then **Recover history**. Set **History settings** before connecting if you only want recent days. The default keeps everything available.
3. Enter a peer's full reachable address, including its peer ID. Choose **Start recovery**. This starts a loopback listener if necessary and requests a connection without enabling discovery.
4. Open **Conversations** as messages arrive. The block count covers all journals. The conversation count covers readable threads with messages. Neither count proves that the history is complete. Try another archive peer if records are missing. Obtain a public contact card again to reply.

Closing the page leaves synchronization running. Choose **Stop network** to disconnect. The phrase stays local. A peer can only provide records it still holds.

### When a connection fails

You can keep writing while disconnected. A local send confirms storage only. If a direct address is unreachable, use **Peer network** to connect both devices to a reachable archive node. Its operator can see public metadata. The archive can exchange encrypted records without being a participant. If no path is available, the copies stay separate. Check a conversation again when connectivity returns.

### Find your way around Messenger

After you save a device, the navigation bar appears at the bottom of the phone screen or on the left of a wide window.

- **Chats** shows recent conversations, including messages from people whose cards you have not saved. Choose **New chat** to pick a contact.
- **Contacts** shows saved cards, including people you have never messaged. Use **My card** to share your public card and **Add contact** to verify someone else's.
- **Settings** shows account and journal IDs, network controls, history limits, recovery and the option to forget this device. If the archive cannot open, the device page shows a retry action first.

In either list, select **Search** and type part of a public nickname or account ID. Search stays on this device. Closing search or switching lists clears the query.

### Create a test account

Use a disposable LotsOfUs account. You can create one offline and restore it from 24 words on Windows or Android. **Saving keys is optional.** Keep a written backup before closing the app. Never enter a wallet seed or a phrase from another service.

Get the signed APK, Windows x64 ZIP or Linux x64 tools from [Releases](https://github.com/gagarinbefree/LotsOfUs/releases). Verify downloads against `SHA256SUMS.txt`. Windows binaries are unsigned. The Android release certificate differs from previous debug builds. Back up your recovery phrase and encrypted history before switching installations. Uninstalling the old app can erase its local data.

On Windows, keep the full application directory together and open `lotsofus.exe`. The app needs its matching `lotsofus_bridge.dll`. On Android, install the signed APK on a test device. See the [client instructions](client/README.md) to build either version.

1. Enter a nickname in any writing system and select **Preview**. Rust trims surrounding whitespace and accepts up to 255 UTF-8 bytes. Names can repeat. The interface stays in English.
2. Review the public metadata and the recovery warning. Go back to edit the name or choose **Create account**. Preview alone creates no keys.
3. In a private place, choose **Show words**. Write down all 24 words in numbered order and keep the paper safe. Avoid photos and shared notes. The words are hidden when the app loses focus. Showing them again requires another tap.
4. Check **I saved all 24 words in order** and choose **Finish setup**. Note the public account ID and the device journal ID. You cannot display the words again after confirmation.
5. Choose **Remember this device** on a trusted device, or **End session** and **Leave** to discard the temporary session.

Anyone with those words can use your account and read surviving messages. A PIN or biometrics protect only the local device. If you lose the words and every device, support cannot restore access.

### Restore a test account

1. On the first screen choose **Restore account**. Leave the nickname blank. You need only your 24 English LotsOfUs words, in order.
2. Enter the words with spaces between them. The field masks them by default. Switching away from the app clears the field. Check the word counter and select **Restore**.
3. Compare the **Public account ID** with the one from registration. It should match. The **Device journal ID** should be different. Each restoration creates an independent signing key and starts a fresh journal.

A rejected phrase leaves you on the form with an empty field. A different valid phrase opens a different account. The app cannot determine which account you intended. Restoring the identity works offline. Choose an optional trusted source when saving or retrieve history later in Settings. The phrase restores access to available records but cannot recreate missing data. To retrieve surviving history, save the new device and connect to a peer holding those records.

### Remember or forget a device

After confirming your backup or checking a recovered account ID, choose **Remember this device**. Wait for **Chats**. Choose **Settings** to check the saved device. Close and reopen Messenger to see the same account and journal IDs without entering words. Saving never stores the 24 words. Keep your written copy.

Windows uses Credential Manager for the signed-in user. Android uses encrypted app storage backed by Android Keystore. App lock is optional and disabled by default. Anyone with access to an unlocked session can use the account. Use only a disposable account on a trusted test device.

Choose **Forget this device** and confirm **Forget** to remove the local credential and end the session. Other devices and message archives stay intact. The next recovery from words will create a fresh journal.

If the saved keys cannot be opened, choose **Try again** or **Continue without saving**. The app cannot silently replace a saved journal. See [storage limitations](SECURITY.md#saved-devices).

### Check the local archive

Open **Settings** and find **Local archive** under **Saved device**. Messenger uses its own application data directory. A temporary session leaves it closed.

- **Verified blocks across all journals** counts unique signed records, including other people's encrypted messages. A new device can have zero blocks of its own even in a large archive.
- **Last trusted block on this device** is the last position Core could confirm in this device's chain. A gap, conflict, damaged file or older copy leaves that position unchanged.
- Stop the network and choose **Rescan** to check the files again. If another process has the directory open, close it and choose **Try again**. Keep the original files if the warning persists. Rescanning does not fetch missing blocks or delete damaged data.

### After a crash or a full disk

Messenger 0.82.0 prepares each native archive update in a temporary file before replacing the active part. A failure during preparation leaves the previous part available. A successful write means the message was saved locally. Delivery still requires a network path.

1. Free space outside the archive. Keep the saved device, encrypted files and recovery backup. Avoid reinstalling or choosing **Forget this device** while a send is pending.
2. Restart Messenger or reopen the archive. A saved device can replay the exact encrypted message it reserved before the interruption. Check the conversation before sending again.
3. If damage is reported, stop the network and preserve a copy of the archive. Intact records can still be read. Use **Rescan** after restoring a known good copy. A rescan alone cannot repair missing bytes.

### Write and reopen a conversation

1. Choose **Remember this device** on a trusted test installation. Open **Contacts**.
2. Select the badge icon **My card** and **Copy card** to share your public contact details. The clipboard contains your public card. Never paste recovery words into a contact field.
3. Choose **Add contact**, paste a public card and select **Verify**. Compare the full account ID with the intended person through a trusted channel before choosing **Save contact**. To try the flow on one device, use your own card.
4. Open the contact. Enter up to 1024 UTF-8 bytes and press **Send**. A recovered account may ask for a new public nickname on the first send. A successful send confirms local storage only.
5. Reopen Messenger and select the thread in **Chats**. The newest page appears first, with recent text at the bottom. Scroll up and choose **Load older** to read earlier pages. Incoming and outgoing messages from the same account share one thread across devices.

If a write is uncertain, reopen the archive and check history before trying again. A repeated send creates a new message. Keep the original data when continuity warnings appear. **Forget this device** removes the credential, including any unfinished write. It leaves local public contact cards and LOT files in place.

### Connect two devices

1. Save a test device on each installation and exchange public contact cards as described above. A contact card identifies an account. A peer address tells the app where to connect.
2. On the first device open **Peer network** under **Local archive**. For two clients on the same computer, keep the default. For another device on a trusted network, enable **Allow connections on all interfaces**. This can expose the listener on public interfaces too. Choose **Start network**.
3. Select and copy the full reachable address, including the final `/p2p/` and peer ID. A `127.0.0.1` address only works on the same device. Share the address privately. It changes on restart.
4. On the other device choose **Peer network** and **Start network**. Paste the complete address. Select **Reconnect until stopped** for retries after a break or leave it unchecked for one attempt. Choose **Connect**. Use **Refresh** to check the peer count.
5. Return to **Chats** or select a contact in **Contacts** and send a test message. The active conversation list and open thread check for updates every two seconds. New activity waits while you read above the latest message. Return to the bottom or choose **Refresh**. Your unsent draft stays in place. Peers exchange available signed records from **every journal** within the chosen period.
6. To cancel all retries and disconnect, open **Network active** and choose **Stop network**. While enabled, retries run about every ten seconds for the same peer ID. If the other listener restarts, ask for a new address. Stopping clears session routes. Explicitly saved peer addresses remain on the device.

There is no default discovery service. Optional directory searches require approved seeds. A peer transfer does not confirm delivery. The recipient can acknowledge a direct message explicitly. A firewall or a network that isolates devices may prevent a connection. A reachable peer may have only part of the history.

### Control local history

1. Open **History settings** under **Local archive**. The default **Keep all history** helps other people recover records.
2. To limit local storage, turn the switch off and enter the number of UTC calendar days to keep, including today. For example, 30 includes today and the previous 29 dates.
3. Check the device clock and back up any history you need. **Apply** opens a warning for a finite window. **Cancel** leaves the old preference unchanged. **Confirm** saves the choice and removes older verified local files. Damaged segments stay available for diagnosis.
4. Messenger checks the saved preference on attachment and while running. Other devices keep their own copies. To request earlier records again, increase the period or choose **Keep all history**, apply it and connect to a peer that has those records.

### Run an archive node

You can support the network without an account. Start with a new private directory and the [example profile](node/example.conf).

```sh
lotsofus-node --serve my-archive --config node/example.conf
```

This example listens on loopback TCP port 4100. To join a trusted peer add a line beginning with `peer=` followed by its full address including the peer ID. The node retries on startup and every ten seconds. Type `stats` to see the peer count, indexed records and retention. Use `quit` to exit. Restart with the same directory and profile to keep the same ID. Protect `transport.key` from copying. The stable ID makes sessions linkable. See the [operator guide](node/README.md) for permissions, Docker and migration.

### Control a separate console archive

Start the compiled node with `lotsofus-node --serve DIRECTORY` in a new directory. It listens on this computer by default. Enter the following commands in its console.

| Command | Effect |
|---|---|
| `history` | Show the saved policy for this directory |
| `history 7` | Keep today and the previous six calendar days in UTC |
| `history 30` | Keep the last 30 UTC days across all journals |
| `history all` | Keep all available history and request missing records |
| `status` | Show how many blocks are available |
| `quit` | Stop the node |

The default is unlimited history. A positive 32-bit day count uses the signed sending date. Check the device clock first. **Shortening the window removes old verified files from this local archive.** Other devices keep their copies. Extending the window can recover only records a reachable peer still has. Keep a separate archive with `history all` if you want to support others.

Existing retention settings still apply. The block, LOT file and P2P formats are unchanged.

### Privacy and limits

- An archive node shares all retained signed blocks with connected peers. Message text is encrypted for the participants. Nicknames, device keys, recipient identifiers, sending times and sizes remain visible.
- Anyone with the 24 recovery words can access surviving incoming and outgoing messages. The phrase cannot reconstruct a lost block.
- An external listening address exposes the node on that interface. Enable `--mdns` only if you intend to announce your presence on the local network.
- The prototype has no independent security audit. It cannot guarantee delivery, anonymity or resistance to any particular network filter. Read the [security notes](SECURITY.md), [change history](CHANGELOG.md) and [roadmap](ROADMAP.md).

## Developers

Build the standalone node with `cargo build -p lotsofus-node --locked` or `docker build -f node/Dockerfile -t lotsofus-node .`. Test with `bash node/smoke.sh` on Linux. See [ADR 0018](docs/adr/0018-node.md).

For Android service testing see the [emulator instructions](client/README.md#background-service-test) and [lifecycle decision](docs/adr/0021-android-sync.md). The same public network and message operations are available on every client.

Clone the project and run commands from its root unless a section says otherwise. The reference toolchain uses Rust 1.99.0, Node.js 24, Flutter 3.50.1 with Dart 3.14 and JDK 17 for Android.

```sh
git clone https://github.com/gagarinbefree/LotsOfUs.git
cd LotsOfUs
```

### Client API 1.25.0

Native Messenger now uses the [inbox snapshot](docs/API.md#native-inbox) for Chats, Contacts and background checks. Unknown senders stay out of ordinary chat counters. An inbox read error never enables an unfiltered fallback.

Native [Client API 1.24](docs/API.md#private-contact-exchange-since-1240) supports `lots:2:`. Use the [profile and test vectors](docs/INVITATIONS.md#private-invitation-v2) for independent implementations. Reject unsupported codes without falling back to `lots:1:`. Ordinary cards, the browser, LOT and replication keep their previous behavior.

The lotsofus-network-v1 JSON report uses only aggregate values from network.statistics and sync.status. Unsupported error categories and malformed counters become null. No telemetry service or upload is involved.

The host uses local_auth on Android and Windows. This UI lock stores a nonsecret preference, adds no API password and does not change archive encryption, key storage or recovery. It cannot stop someone with access to app data or the same OS credentials. Browser sessions have no app lock.

Display the existing 32-byte account ID as eight groups of eight hexadecimal digits. Compare the full authenticated contacts.previewInvitation result with the expected conversation ID. Ignore routes and avoid changing contact or network settings.

Messenger retains local tab state without reopening the archive or adding background queries. Native Contacts and Chats use the same classified inbox through the public API.

Bind one-time recovery consent to both identifiers from account.restore. After device resume compare both IDs before archive.open and network.bootstrap. Do not copy the recovery source into saved peers or startup consent.

Rebuild each outbox page from messages.list and messages.receipts. network.refresh hints at an existing listener. Never repeat messages.send on a timeout. No duplicate queue file, background grant or disk index is needed.

The transport uses the exact outbound connection that answered the sync request. A connection alone does not promote a route. Existing rotation and burst limits still apply. See [route selection](docs/adr/0031-routes.md).

Use network.status and network.peers to annotate saved addresses before contacts.createInvitation. A connected transport identity does not prove a specific address works. No automatically learned endpoint leaves the device.

On a transient NETWORK_UNAVAILABLE during approved startup, recheck archive health, listener state and network.startupPeers before network.bootstrap. Rescan, manual network control, recovery and logout cancel pending attempts.

The release verifier now checks for unsafe archive paths, links, duplicate targets and common private files. A separate recovery test checks that signed confirmations and groups survive replication while drafts and saved routes stay local.

A simulated ten-minute idle test counts fourteen service checks and verifies catch-up. Memory-pressure tests exercise scrolling and reloading from the same cursor. These measurements do not establish physical battery consumption.

Native Client API 1.23 adds `messages.acknowledge` and `messages.receipts`. See [R1](docs/CLIENTS.md#receipt-text-profile-r1) for the encrypted control envelope. Older clients may show it as plain text. The browser has no receipt controls.

Native Client API 1.22 exposes `groups.activity`. Use the returned local key with the draft calls and mark incoming pages by sender. The G1 format and the original group methods are unchanged.

Client API 1.21 adds `network.discover` for voluntary Kademlia routing. Native clients can start an isolated seed with an empty list. No accounts, nicknames, messages or private keys are stored in the DHT. See [directory scope](docs/P2P.md#optional-directory).

Client API 1.20 extends `network.traverse` to an ordered pool. Validate the entire list before startup. A failed reservation can rotate without reopening the archive or resetting its listener.

Native Client API 1.19 adds `network.traverse` for AutoNAT v1 with DCUtR and Circuit Relay v2. Legacy relay calls do not enable AutoNAT. The optional protocol leaves LOT and signed messages unchanged.

The Android callback sends only availability flags. The client checks `network.status` before `network.refresh` and retries only `NETWORK_UNAVAILABLE` after two and four seconds. The existing transport retry schedule remains independent.

The native invitation flow composes `network.status`, `network.start` and `network.dial` after card verification. No route is saved. The address list is outside the card signature.

The three steps use the existing registration handle and explicit backup confirmation. Editing returns to the same nickname editor. No network or storage permission is implied by completing registration.

With Python 3.11 or later, run `python -B tools/verify_packages.py DOWNLOAD_DIRECTORY` on all four downloads. Integrity checks cover the release manifest and platform packages. Group screens have a 95% line coverage gate.

The native archive uses the existing in-memory participant metadata to narrow direct reads before decryption. Retention and replication still apply to every journal. The [idle comparison test](node/src/network.rs) checks three probes in six quiet slots after warmup.

Client API 1.18 adds groups.list, groups.messages and groups.send. Older clients and the browser display ordinary text envelopes. See [G1](docs/CLIENTS.md#group-text-profile-g1) for the exact format. A partial write can leave some copies committed. Check history before retrying.

A reply is editable UTF-8 text with a single-line excerpt of up to 160 graphemes. Existing draft and message operations preserve it without a wire change. A quote is not proof of authorship.

The Unread chip counts threads with a positive unread value. The list uses conversation metadata only. An unavailable read count does not classify a thread as unread.

Background sync uses local unread counts when available. It requests a single row only for threads without counts. An unchanged archive size can still hide activity.

The [route policy](docs/adr/0031-routes.md) limits immediate retries to one for two routes and two for larger groups per ten seconds. Discovery and one-shot connections do not expand the approved set.

Use `contacts.createInvitation` with selected pins and `messages.send` for [in-chat exchange](docs/CLIENTS.md). Compare `contacts.previewInvitation` with the authenticated sender before offering `network.setSavedPeers`. No network or format change is required.

Native clients can use `network.startupPeers` and `network.setStartupPeers` to manage [launch consent](docs/API.md#launch-consent) independently from storage and manual startup.

The native node checks connection limits before registering synchronization handlers. The [two-emulator test](docs/ANDROID-JOURNEY.md) measures offline catch-up and checks the independent archive after reopening it. The wire formats are unchanged.

`drafts.get` and `drafts.set` manage local text. `messages.search` reads retained messages on demand with the same ordering and cursor as `messages.list`. No search index or database is created.

`conversations.list` adds an optional unread count. Submit incoming cursors to `messages.markRead` only for pages the user opened. [Device-local progress](docs/adr/0032-local-state.md) is encrypted separately and never appears in LOT or network traffic.

Use the return from `messages.send` for local persistence. Use `network.statistics` and `sync.status` for listener activity. None of these methods reports recipient delivery or a read receipt.

Use `network.connectRoutes` to replace one retry group during a session. `network.peers` reports active transports, including overlapping paths during a direct upgrade. The wire format stays unchanged.

Native clients can send `network.refresh` with `{}` after a connectivity change. The worker coalesces hints, keeps active pulls and leaves the ten-second retry timer in place.

The reviewed startup action reads `network.savedPeers` and passes a snapshot of the selection to `network.bootstrap` with discovery disabled and a loopback listener. Draft endpoints and relay settings are excluded.

The nearby action calls `network.bootstrap` with discovery enabled and an empty peer list. Android requests multicast reception only for the active discovery session. Manual addressing stays available.

QR codes carry the original Invitation v1 text. Native Android scans locally with a bundled model. Windows supports display and paste. The temporary web client still uses bare cards.

Native clients can create and preview [Invitation v1](docs/CLIENTS.md#invitation-v1) through [two API methods](docs/API.md#native-invitations). Saving a card leaves the trusted peer list unchanged.

The [three-process load check](QUALITY.md#integrated-load-tests) uses only public API calls. It exercises two-way history, an archive with no participant keys and a second offline interval. Core tests use 64 messages. The Linux packaging job checks 256 against the release executable. Both run independently of the Docker simulator.

With [Client API 1.11](docs/API.md#alternate-routes), pass multiple addresses ending in the same peer ID to `network.bootstrap`. The console accepts repeated `--peer` options. Check the version before saving these lists.

[Polling tests](client/test/background_test.dart) advance the Flutter clock without sleeping. The service remains opt-in. The network worker and history retention timers are independent. See [the scheduling decision](docs/adr/0030-polling.md).

See [the idle comparison policy](docs/adr/0029-inventory.md). A short probe leaves the last completed comparison time unchanged. The P2P v1 request format and Client API are compatible with previous clients.

Client API 1.10 adds [trusted peer preferences](docs/API.md#trusted-peer-preferences). Use `network.savedPeers` and `network.setSavedPeers` only with an attached native archive. Review the result with your user before calling `network.bootstrap`.

Use [listener statistics](docs/API.md#listener-statistics) for network diagnostics. Check capabilities before calling `network.statistics`, `network.peers` or `sync.status`. Native clients can also use one typed `network_activity` sample. The browser remains offline-only for peer exchange.

The optional [browser adapter](docs/API.md#browser-sessions) exposes temporary accounts, text, contacts and LOT exchange through WebAssembly. Flutter uses one entry point for all platforms. See the [web build instructions](client/README.md#flutter-web) and [independent browser exchange test](interop/browser.mjs).

LotsOfUs Core and LotsOfUs Messenger live in **one repository**. Use [the public API](docs/API.md) to build your own client without implementing the protocol. The Flutter app in [client/](client/README.md) uses this same API through a typed native adapter. Its screens never access engine keys, archives or generated bindings directly.

- **Rust**. Depend on `lotsofus-api` in [api/](api/Cargo.toml) and import `lotsofus_api::v1`. Build it without Flutter using `cargo build --locked -p lotsofus-api`. Run `cargo doc --locked --no-deps -p lotsofus-api` for method documentation.
- **Dart**. Use [ClientApi](client/lib/client_api.dart) from [openNativeCore](client/lib/native_core.dart). The Windows and Android builds link the API in process. No additional service runs on the device.
- **Other languages**. Launch the optional local process with private stdin and stdout pipes. The following example uses Python 3.10+ and its standard library. See also the [Node.js contract tests](interop/client-api.test.mjs).

```sh
cargo build --locked -p lotsofus-api --features stdio
python examples/python/check_client.py target/debug/lotsofus-api
```

On Windows use `python examples/python/check_client.py target/debug/lotsofus-api.exe`. The [example](examples/python/check_client.py) registers a disposable account, confirms its backup and restores it in a second process. It verifies both identifiers without printing the phrase. Expected output is `Account restored with a fresh journal`.

#### Method reference

Each process owns at most one live session. Calls use a request-only JSON-RPC 2.0 profile. Write one UTF-8 object per line, end it with LF, then read one line. Use a unique nonnegative integer ID and named parameters. Omit `params` for no arguments. Do not send secrets as command-line arguments or log either pipe.

| Method | Named parameters | Result |
|---|---|---|
| `core.getVersion` | None | `apiVersion` as a semantic version |
| `core.getCapabilities` | None | `methods` array and `deviceStorage` platform flag |
| `account.previewNickname` | `nickname` | Trimmed `name` or empty string and `tooLong` flag |
| `account.register` | `nickname` | Fresh `accountId` and `journalId`, backup pending |
| `account.getRecoveryPhrase` | None | `words` as a private string until confirmation |
| `account.confirmRecoveryPhrase` | None | `accountId`, permanently closes backup access for this session |
| `account.restore` | `words` | Recovered `accountId`, fresh `journalId`, no pending backup |
| `account.getProfile` | None | Current public `accountId` and `journalId` |
| `account.rememberDevice` | `slot` | `true` after saving a confirmed or restored device |
| `account.resumeDevice` | `slot` | Saved profile with both original IDs, or `null` when empty |
| `account.forgetDevice` | `slot` | `true` after clearing the matching saved device, session stays live |
| `account.logout` | None | `true`, releases the live session and preserves any saved device |
| `messages.verifiedNickname` | `block` as hex | Authenticated public `nickname` of one signed record |
| `archive.open` | `root` | Lock the absolute directory, scan LOT files and return a status snapshot |
| `archive.status` | None | Current snapshot including successful imports |
| `archive.importBlock` | `block` | Verify a signed block and return `"stored"` or `"duplicate"` |
| `archive.readBlock` | `journalId`, `number` | Object with `block` in hex or `null` if missing or expired |
| `archive.close` | None | Release the directory lock and return `true` |
| `account.getContactCard` | None | Object with public `card` as 322 hex characters |
| `contacts.verifyCard` | `card`, optional `save` | Object with verified `accountId`. Only `"true"` stores the card locally |
| `messages.send` | `card`, `text`, optional `nickname` | Committed local message. No delivery receipt |
| `messages.read` | `journalId`, `number` | Participant message or `null` |
| `messages.list` | `accountId`, optional `before` and `limit` | Array of messages, newest first |
| `groups.activity` | None | Native rosters with local draft keys and optional unread counts |
| `messages.acknowledge` | Incoming `cursor`, optional `nickname` | Save an explicit confirmation once while retained |
| `messages.receipts` | `accountId`, 1 to 50 direct `cursors` | Matching acknowledged cursors |
| `groups.list` | None | Native group names and complete rosters, newest first |
| `groups.messages` | `name`, `members`, optional `before` and `limit` | Group messages with the envelope removed |
| `groups.send` | `name`, `members`, `text`, optional `nickname` | Number of locally committed recipient copies |
| `inbox.read` | None | Native chats, requests, rules and supported actions |
| `conversations.list` | None | Local contacts and readable threads in activity order |
| `contacts.createPrivateInvitation` | `card` | Private code and verified recipient ID |
| `contacts.previewPrivateInvitation` | `text` | Verified issuer ID only |
| `contacts.acceptPrivateInvitation` | `text`, `expectedId` | Local save after review |
| `contacts.createInvitation` | `peers` | Native invitation text |
| `contacts.previewInvitation` | `text` | Verified card and untrusted routes |
| `network.start` | Optional `listen` | Listener snapshot after binding |
| `network.discover` | Array of approved TCP `peers`, optional `listen` | Start scoped Kademlia discovery until stop |
| `network.traverse` | One to three pinned TCP relays in `peers`, optional `listen` | Start a listener with AutoNAT and relay fallback |
| `network.relay` | Pinned TCP relay `address`, optional `listen` | Start locally and request a circuit reservation |
| `network.bootstrap` | `discover` boolean, `peers` array and optional `listen` | Listener snapshot after validation and startup |
| `network.status` | None | `running`, `addresses` and `peers` |
| `network.dial` | `address` with peer ID | `true` when scheduled |
| `network.stop` | None | `true` after shutdown. Archive remains open |
| `network.connect` | `address` with peer ID | `true` when scheduled with retry until stop |
| `history.get` | None | Local `days` as a string |
| `history.set` | `days` as a string | Saved `days`, files `removed` and `preserved` |
| `history.maintain` | None | Cleanup counts for the saved window and `days` |

For example, write this line to the child process.

```json
{"jsonrpc":"2.0","id":1,"method":"account.previewNickname","params":{"nickname":"  Robin  "}}
```

The child replies with the same ID.

```json
{"jsonrpc":"2.0","id":1,"result":{"name":"Robin","tooLong":false}}
```

Failures return `error.code` and `error.message`. Invalid input uses `INVALID_PARAMS` (-32602), `INVALID_NICKNAME` (-32003), `INVALID_RECOVERY_PHRASE` (-32004) or `INVALID_BLOCK` (-32006). Session errors are `NO_SESSION` (-32001), `SESSION_ACTIVE` (-32002) and `BACKUP_UNAVAILABLE` (-32005). See [framing, errors and lifecycle](docs/API.md) for all codes and limits.

For persistence, use a unique application slot of 1 to 48 lowercase ASCII letters, digits or hyphens. Check `deviceStorage` first. The desktop process supports saving on Windows. Flutter on Android uses the in-process API with a platform context. Unsupported hosts return `STORAGE_UNAVAILABLE`. Storage failures also include `INVALID_SLOT`, `BACKUP_PENDING` and `DEVICE_CONFLICT`. See the [complete lifecycle and errors](docs/API.md#protected-device-storage).

#### Work with an archive

Confirm the backup, restore an account or resume a device. Call `archive.open` with an absolute, private directory. Import one signed format 0.2 block as hex. Read it with the 64-character hexadecimal journal ID and one-based decimal sequence string such as `"1"`. Use `archive.close` before switching directories. Logout releases the lock too.

The [archive contract and runnable Python example](docs/API.md#local-archives) explain the counters, `chain` status, trusted `tip` and errors. Use the [local messaging contract](docs/API.md#local-messaging) to verify cards, write a message, read participant text and continue a page with the last `cursor`. A saved contact is a local public card. Use the [network contract and Python example](docs/API.md#peer-network) to attach a listener to the same locked archive. Discover supported methods with `core.getCapabilities`. Start with `network.start` and empty parameters for loopback. Call `network.dial` with a complete address from another process. Use `network.connect` with explicit retry consent. Poll `network.status` and reload `conversations.list` or `messages.list`. Stop with `network.stop`. API 1.3 and earlier clients may continue working offline. To implement the wire protocol independently, follow [the client profile](docs/CLIENTS.md).

The [stall recovery test](interop/client-api.test.mjs) starts two API processes on loopback, refuses the first dial and interrupts a multi-page transfer without closing the socket. Run `node --test --test-name-pattern "silent stall" interop/client-api.test.mjs` after building the stdio API. [ADR 0026](docs/adr/0026-stalled-peers.md) describes the retry policy and its limits.

Client API 1.7.0 adds [circuit reservations](docs/API.md#peer-network). To try a local relay, run `lotsofus-node --relay my-relay --listen /ip4/127.0.0.1/tcp/4101` in a separate process. The [process test](interop/client-api.test.mjs) verifies continued exchange after relay shutdown.

Client API 1.6.0 adds [opt-in startup](docs/API.md#peer-network). Check capabilities before using it. Version 1.5.0 adds `network.connect` and [local retention controls](docs/API.md#history-settings). Read `history.get` first. After confirmation call `history.set` with `{"days":"30"}` or `{"days":"all"}`. Call `history.maintain` to enforce an existing preference. The [Android to host test](client/README.md#android-to-host-round-trip) shows how a Python client exchanges private messages with Messenger.

### Run a simulation on your own Linux machine

Use Bash and Docker Engine with Buildx. You do not need access to the project owner's server, a LotsOfUs account or a host installation of Rust. The first run downloads build dependencies. The scenario itself runs in a container with networking disabled.

```bash
bash simulator/run.sh --resilience
bash simulator/run.sh --load
bash simulator/run.sh --nodes 10 --seed 42 --loss 20
bash simulator/run.sh --suite --seed 42 --loss 20 --rounds 48
```

The fixed `--resilience` run checks permanent isolation and total loss before running the standard suite. Expect two deliberate divergences, three convergences and `resilience=passed`. Separately, after building the stdio API, run `node --test --test-name-pattern="Blocked direct path" interop/client-api.test.mjs` to test a refused TCP connection and two reunions across real processes on loopback. Neither test represents a particular ISP or filtering system.

The [load matrix](simulator/README.md#load-matrix) adds 0%, 20% and 35% loss trials at each size and repeats each 20% trial. Require `load=passed` before reporting success. The [0.30.0 run](simulator/README.md#reference-results-for-0300) recovered all 6250 expected copies at 1000 virtual nodes under each tested loss setting.

The suite runs 10, 100 and 1000 virtual nodes. The [0.19.0 reference run](simulator/README.md#reference-results-for-0190) converged in 20, 21 and 25 rounds respectively. Look for `missing=0 unexpected=0` and `result=converged` for each size. Add `--trace` to replay packet decisions. For a negative control, run `bash simulator/run.sh --keep-partition --loss 0 --rounds 2`. Expect `result=diverged` and exit code 1.

On Windows, use PowerShell 7, Git, OpenSSH and tar to run the same suite over SSH. Configure key-based login to your own Docker host and verify its SSH host key first. Replace HOST and LOGIN with your own values.

```powershell
git config --local lotsofus.simulatorHost HOST
./tools/simulator.ps1 -Login LOGIN -Nodes 10 -Seed 42 -Loss 20
./tools/simulator.ps1 -Login LOGIN -Suite
./tools/simulator.ps1 -Login LOGIN -Resilience
./tools/simulator.ps1 -Login LOGIN -Load
```

Use `-IdentityFile PATH` for a specific key. The server address stays in local Git configuration. The launcher sends an allowlist of build inputs from the working tree. See the [simulator guide](simulator/README.md) for all parameters, isolation, exit codes and trace verification. These tests run real archive and sync code over a virtual transport in one process. Real libp2p tests are separate.

### Build Flutter with Rust

The [native adapter](client/rust/src/api.rs) uses flutter_rust_bridge 2.13.0. Generated bindings are checked in. The [Dart interface](client/lib/client_api.dart) validates names and requests registration or recovery on a Rust worker. An opaque handle keeps the device in Rust. Flutter requests a temporary display copy of the words, then receives the public account ID on confirmation. The [navigation shell](client/lib/messenger.dart) shares one attached `ArchiveSession` across its three destinations. Filter `conversations.list` by non-null `timestamp` for chats or non-null `card` for contacts. These lists can overlap. [MessagingSession](client/lib/client_api.dart) provides the six local communication operations. The bridge can also verify signed binary records and stream public names in tests. See [session lifetime](docs/adr/0010-registration.md) and [offline recovery](docs/adr/0011-recovery-ui.md).

```sh
cd client
cargo test --manifest-path rust/Cargo.toml --locked
cargo build --manifest-path rust/Cargo.toml --locked
flutter pub get --enforce-lockfile
flutter gen-l10n
flutter analyze --no-pub --fatal-infos --fatal-warnings
flutter test --no-pub --coverage
cd ..
```

For Windows, use Visual Studio 2022 with MSVC, CMake and the Windows SDK, then run `./tools/build-windows.ps1`. For Android, install the Rust targets and cargo-ndk listed in the [client guide](client/README.md) before running `flutter build apk --debug` in `client`. CMake and Gradle compile the matching native libraries during packaging. The guide covers device tests, binding regeneration and troubleshooting.

### Try a local archive

The Rust workspace defaults to the core, API library and node. Build and test them independently of Flutter. Keep simulator builds inside Docker on Linux.

```sh
cargo build --locked
cargo run --locked -p lotsofus-node -- --version
cargo run --locked -p lotsofus-node -- --self-test
cargo run --locked -p lotsofus-node -- --recovery-check
npm --prefix interop ci --ignore-scripts
node -e "const v=require('./interop/vectors.json'); require('node:fs').writeFileSync('interop/sample.bin',Buffer.from(v.bobToAliceHex,'hex'))"
node interop/check-block.mjs interop/sample.bin
cargo run --locked -p lotsofus-node -- --import-block target/example-archive interop/sample.bin
cargo run --locked -p lotsofus-node -- --archive-check target/example-archive
```

The recovery check opens both directions of a synthetic conversation. For the import, use a fresh directory with unlimited history because the public sample is dated November 14, 2023. Expect `stored` on first import and `duplicate` on repeat. The resulting `history/2023-11-14.0001.lot` is 524 bytes. The scan should report

```text
indexed=1 duplicates=0 conflicts=0 rejected=0 incomplete=0
```

The diagnostic scan reads files without applying retention. It creates a missing directory. Conflicts, rejected blocks or incomplete tails return a failure status. Only one process can hold the archive lock. Stop the node before copying its history.

### Connect two nodes

In terminal A run

```sh
cargo run --locked -p lotsofus-node -- --serve target/peer-a
```

Copy the complete address after `listening`, including the PeerId. In terminal B replace ADDRESS with that value.

```sh
cargo run --locked -p lotsofus-node -- --serve target/peer-b --peer ADDRESS
```

After `connected` and `subscribed`, enter `import interop/sample.bin` in A. With empty archives and unlimited history both should reach `indexed=1`. Use `status` to check. Use `dial ADDRESS` to connect another peer. PeerId changes after restart unless the node uses a configuration file.

For QUIC use `--listen /ip4/127.0.0.1/udp/0/quic-v1`. To try retention use a separate directory and `--history 7`, then restart without that flag. Test shortening only on disposable archives. These tests cover offline senders, live QUIC, restart and history changes.

```sh
cargo test --locked -p lotsofus-node --test network
cargo test --locked -p lotsofus-core --test history
```

### Storage and network design

Each device maintains its own signed journal. A block holds one message. Native writers start a new daily part before an update would exceed 128 KiB. Readers still accept [LOT v1](docs/LOT.md) parts up to 8 MiB. The [commit procedure](docs/adr/0024-archive-writes.md) verifies the previous part and the staged copy. It requires space for both during a write. At startup and before expiry, the [reader](core/src/storage/segment.rs) reuses one payload buffer of at most 65,966 bytes per part. This limit excludes I/O buffers, authentication work and the in-memory index. Offsets and full record digests are rebuilt at startup without SQLite or a disk index. [Archive memory checks](QUALITY.md#archive-memory-checks) describe the test cases. A broken final frame leaves earlier complete records readable. The root contains the archive lock and optional `history-days` setting.

GossipSub carries new records. On connection and then every ten to twenty seconds the node compares inventory pages across journals from newest to oldest, fetching one missing block per request. Large archives increase startup costs and inventory traffic. See the [architecture](ARCHITECTURE.md), [storage decision](docs/adr/0005-archive.md), [retention rules](docs/adr/0007-history.md) and [bridge decision](docs/adr/0009-bridge.md).

### Write an independent client

Use any language and stack. The Flutter bridge is private to the reference app. The interoperability contract is the [client profile](docs/CLIENTS.md), [block specification](PROTOCOL.md), [LOT framing](docs/LOT.md), [P2P profile](docs/P2P.md) and [published vectors](interop/vectors.json).

1. Derive Alice's account ID from the published BIP39 entropy. Verify Bob's contact card and account ID.
2. Verify and open `bobToAliceHex` as each participant. Match the published plaintext bytes. Sign your own test packet and check it with `node interop/check-block.mjs my-block.bin`.
3. Extract the block from `lotSegmentHex`, encode the segment again and compare every byte. Reject invalid lengths, truncated data, unknown versions and incorrect signatures.
4. Implement `/lotsofus/sync/1.0.0` using the [sync vectors](interop/sync.test.mjs). Exchange new records over `/lotsofus/blocks/1.0.0` using the [network example](interop/network.test.mjs).
5. Confirm that limited peers stop at their local cutoff. Increase the window and recover available older records. Test bidirectional exchange with an independent implementation.

The [JavaScript reference](interop/reference.mjs) uses public synthetic identities. After installing dependencies run `npm --prefix interop run test:js` for standalone checks or `npm --prefix interop test` for all ten tests including Rust interoperability.

### Quality checks

Run `cargo test --locked -p lotsofus-core --lib storage::` for scanner and index checks. Run `cargo test --locked -p lotsofus-core --test resilience` and `cargo test --locked -p lotsofus-core --lib storage::disk::commit::tests` for file changes, simulated storage exhaustion and interrupted processes. The tests use disposable directories.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --exclude lotsofus-simulator --features lotsofus-api/stdio,lotsofus-api/browser --all-targets --locked -- -D warnings
cargo test --workspace --exclude lotsofus-simulator --features lotsofus-api/stdio,lotsofus-api/browser --locked
cargo llvm-cov --workspace --exclude lotsofus-simulator --features lotsofus-api/stdio,lotsofus-api/browser --locked --lcov --output-path target/rust.lcov
```

Use cargo-llvm-cov 0.9.4 and matching LLVM tools. Run `./tools/check-release.ps1` and `./tools/check-client-api.ps1` with PowerShell 7. The [CI workflow](.github/workflows/ci.yml) checks release metadata and the client API boundary before starting four independent test jobs. Web tests unlock the Flutter PWA. Core tests unlock Linux tools, Android tests unlock the APK and Windows tests unlock the desktop app. Open **Checks and downloads** in the run summary to see the results, component coverage and LCOV reports. See [CI checks](QUALITY.md#github-actions) to reproduce them.

## Contributors

External contributors should fork the repository, create a focused branch and open a Pull Request against `main`. While the owner is the only contributor, the owner publishes directly to `main` after checks. Once another contributor joins, use the shared branch and review workflow.

Start with a failing test. Use disposable directories and unique credential slots for archive and messaging tests. Exercise interrupted writes, stale sessions and reading both directions after recovery. For onboarding changes, exercise focus loss, disposal and recovery from a fresh session. Verify both public identifiers without logging the phrase. Use synthetic placeholders in screenshots and never capture the recovery screen. Document every handwritten function in English, including each parameter, the result, failure conditions and important side effects. Write all project documentation, comments and UI text in English. Extend the public API before introducing any new engine operation in Messenger. Nicknames must retain their original Unicode spelling.

Include specifications, vectors and bidirectional tests for protocol changes. For replication changes, attach the simulator version, parameters and results for all three network sizes. Use synthetic data only. Keep keys, phrases, private hosts and local settings out of commits. Follow the [contribution guide](CONTRIBUTING.md) and [Pull Request template](.github/pull_request_template.md).
