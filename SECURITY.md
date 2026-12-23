# Security and recovery

## Privacy limits

Level 1 privacy means end-to-end encryption of message contents. Replicas see the sender's nickname, device key, recipient identifier, timestamp and size. Observers may correlate these with network activity. Resilience to blocking, confidentiality and anonymity have different criteria. Explain these limits at registration. Never promise anonymity or guaranteed delivery.

Use only synthetic data. Keep real keys, phrases and messages out of logs, fixtures, CI screenshots and bug reports. Validate sizes before allocation. Verify signatures and chain continuity. Nicknames do not prove identity. Persistent implementations must use platform protection for private keys and encrypt personal indexes.

## Recovery requirements

With the secret phrase and surviving network data, a user must be able to recover the account and recent incoming and outgoing messages without the old device. Fetch newest first within the chosen period. Always create a new device signing key and journal so recovery cannot fork the old journal.

Test device loss, phrase disclosure, revocation, stale state, recovery data availability under short retention and the inability of an archive node to read third-party plaintext. Losing the final copy of a block is irreversible.

The [single-phrase design](docs/adr/0002-recovery.md) requires a warning before the user confirms the backup.

> Keep your 24 words in a safe place. Anyone who obtains them can access your account and read surviving messages. A PIN or biometrics can protect only this device. If you lose the phrase and access to every device, support cannot recover your account.

Require neither the old device nor a separate password. Protect local secrets and never send the phrase to peers. Two clients have opened [prototype records](docs/adr/0004-offline-envelope.md). Review the [HPKE limitations](https://www.rfc-editor.org/rfc/rfc9180.html#section-9.7.4). Device revocation and rollback protection are pending. The prototype has had no independent security audit.

## Messenger and the local API

[Registration](docs/adr/0010-registration.md) creates an in-memory device. Users confirm backup manually. Losing focus hides the words and resets the confirmation. The app does not copy them to a clipboard, log or file. Avoid recording the screen or dumping widget trees while words are visible. Dart memory cleanup timing is uncertain.

[Recovery](docs/adr/0011-recovery-ui.md) runs locally. Only enter disposable LotsOfUs test words. Never use a wallet or other application's phrase. Compare the public account ID because another valid phrase opens another account. The app clears input on submission and when switching apps. Third-party keyboard behavior and immediate buffer erasure cannot be guaranteed.

The optional [Client API process](docs/API.md) trusts its parent. Use private pipes and prohibit request logging, shell arguments containing secrets, shared output files and network forwarding. Anyone with access to the pending backup can recover the account. Confirmation closes access in that session. It cannot revoke copies already made.

## Saved devices

Only select **Remember this device** on a trusted device. The [protected credential](docs/adr/0013-device-storage.md) grants access to the device signing key and history decryption key. It contains no recovery words or root signing key. Keep your separate written backup. Saving cannot replace it.

Automatic reopening has no prompt by default. On Android and Windows you can [require local authentication](docs/adr/0035-app-lock.md) when reopening Messenger. The lock only covers the user interface. Anyone with your OS credentials or access to app data may bypass it. Windows credentials are scoped to the local user and computer. Other software running as that user may access them. Android uses encrypted app preferences backed by Android Keystore. Neither adapter protects an already compromised application process. Plaintext key material exists transiently in native memory.

Choose **Forget this device** before giving up access to the computer or phone. Confirm removal and verify the onboarding screen. Do not rely on uninstalling the app, deleting the LOT archive or removing a shortcut to clear a credential. Removal cannot revoke other copies or guarantee physical erasure. If opening fails, retry or continue temporarily with your backup. Never discard an unreadable credential automatically.

## Local archive trust

Use an application-owned directory with restricted local access. Never let a peer choose the archive path. A lock coordinates cooperating local clients. It cannot stop another program from replacing files. The archive exposes public metadata even after a credential is forgotten. Keep test archives separate from personal files.

A [saved checkpoint](docs/adr/0014-archive-session.md) can reveal a rollback relative to that credential. It cannot detect replacement of both local copies, identify unknown newer blocks or recover a missing record. Treat warnings as unresolved. Keep the last trusted state and preserve the original archive. After a checkpoint is stored, 0.9.0 cannot read the updated credential. Keep the recovery words before upgrading.

## Contact cards and local text

A valid card proves a signed device binding. Compare the full account ID with the intended person over a trusted channel. Nicknames are public and can be duplicated. Copying a public card exposes it to the system clipboard. Only add contacts on a trusted device. The local address book exposes public account associations to anyone who can read that directory. Forgetting a device leaves the public address book and LOT files intact.

The [send reservation](docs/adr/0015-local-messaging.md) contains one encrypted signed record in the protected credential until the checkpoint is committed. Never forget a device or downgrade during a failed write without checking history. An older client may reject a pending credential. Temporary sessions have no durable reservation. Text appears in application memory and private API replies. Disable request logging, screen recording and clipboard helpers for private data. A successful send confirms local storage only.

## Prototype network mode

[Peer network](docs/API.md#peer-network) starts only on request or with [prior device consent](docs/adr/0033-startup.md) for the exact saved endpoints. Anyone able to reach the listener may request signed history within the serving window. Exposing every interface can include public, VPN and Wi-Fi adapters. Share a suitable address privately and stop the listener after testing. A pinned peer ID authenticates a transport endpoint for that run. Verify the account separately. Metadata, availability and disk consumption remain risks. The API stays on local pipes or in process.

`--serve` makes available signed records within the selected period, including public metadata, accessible to connected peers. Use a separate test directory. The default listener binds to 127.0.0.1. An external `--listen` address exposes the service on that interface. Enable `--mdns` only when local announcements are acceptable. Consider who can access your data when choosing peers and addresses.

With a [configured node](node/README.md) the unencrypted transport key requires a private operating system directory. Its identity persists across restarts and can be correlated. Otherwise PeerId lasts until process restart and identifies a connection peer. Verify account keys separately. [Network profile v1](docs/P2P.md) limits packet sizes. Spam, disk exhaustion and complete isolation from honest peers remain possible.

Enabling mDNS advertises presence and can connect unknown devices on the local network. It can expose all retained public metadata. Never use discovery as proof of contact identity. Stopping the listener ends advertisements.

When opting into retries, the same endpoint can observe periodic connection attempts while unreachable. Stop the listener to cancel every target. An address or peer ID change requires fresh consent.

## Optional relay mode

The configured relay and the destination learn transport metadata. Identify and direct upgrades can expose IP addresses even if the upgrade fails. A relay ID authenticates the endpoint, not a contact. Public relays can be abused or exhaust bandwidth. Use a private test network. Do not rely on relay mode for anonymity or availability.

## Background notifications

An enabled Android foreground service can reveal app use and activity timing. A generic message notification never includes sender, nickname, address or message content. Notification access, battery management and OS scheduling affect whether activity appears. Only a visible, already running session can request service. Turning off background sync alone does not disconnect peers.

## Local pruning

Messenger enforces a saved finite window when attaching an archive, including a preference written by the console. Inspect backups before upgrading. A trusted expired tip can anchor the next send when no local records survive. Expanding the window may require fetching earlier records before the next write. See [ADR 0017](docs/adr/0017-foreground-sync.md).

Choosing a shorter period deletes older verified files locally, including from existing archives. Check the system clock first and keep a separate complete copy of important data. [Local pruning](docs/adr/0007-history.md) cannot revoke remote copies or guarantee secure erasure.

## Browser preview and distribution

Only use disposable test identities on the [web app](docs/adr/0023-browser.md). Scripts served by the site and extensions with page access can read input. The worker stores public static files only. Browser memory cannot guarantee immediate erasure. Downloaded LOT files expose signed metadata. Protect them separately.

The official Android certificate SHA-256 is `a7030391844c25f421bc005bfb6cdaee456645186f206d571d61f06334622b79`. Check with `apksigner verify --print-certs LotsOfUs-Android.apk`. Keep the signing identity separate from all messaging credentials. The signing environment must allow only main. Never commit signing material or expose it to build scripts.
