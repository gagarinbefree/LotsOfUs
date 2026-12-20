# ADR 0013. Optional protected device continuity

Accepted for 0.9.0. Extends [the client boundary](0012-client-api.md) and [account recovery](0011-recovery-ui.md).

[ADR 0014](0014-archive-session.md) supersedes the restriction on storing verified journal checkpoints in 0.10.0. The limitations below describe 0.9.0.

## Context

People want to return after closing Messenger without typing the phrase or creating another journal. A disposable session must remain possible. Recovery on a different installation must still work with the 24 words alone and start an independent journal.

## Decision

Add three operations to [Client API 1.1](../API.md#protected-device-storage). Only a confirmed registration or a recovered device can be saved. Require a deliberate choice on the account screen. Messenger uses one slot named `messenger`. The next launch tries that slot before onboarding. Treat absent, present and inaccessible separately. Offer retry and temporary access on failure. Confirm local removal and close the live handle only after successful removal.

The engine stores a single private record behind the native credential adapter. The local schema uses a version marker, the device signing secret, the archive decryption secret, the signed public binding, an optional registered nickname and a corruption checksum. No mnemonic, BIP39 seed, account root signing key, message, archive pointer or disk index is stored. The record never crosses the public API. The checksum detects damage. Confidentiality depends on the platform. On read validate length and version, checksum, signing key against the signed binding, archive public key and nickname. Reject corrupted or conflicting data without repair.

- Windows uses [Credential Manager](https://learn.microsoft.com/en-us/windows/win32/api/wincred/ns-wincred-credentialw) with local-machine persistence for the current Windows user. A data-free file in the user's local app data directory serializes cooperating processes. The credential is separate from the lock file and the LOT archive.
- Android uses the [native credential adapter](https://docs.rs/android-native-keyring-store/2.0.0/android_native_keyring_store/) with a dedicated encrypted preferences store backed by [Android Keystore](https://developer.android.com/privacy-and-security/keystore). The application initializes the native context before Flutter starts. Access is serialized in the single application process. The manifest disables automatic backup. Assume no biometric challenge or guaranteed hardware isolation.
- Unsupported hosts return a storage error. Never persist unprotected secrets as a fallback. Keep tests isolated with temporary slot names and synthetic data.

Saving an identical device and forgetting an absent credential are idempotent. Verify storage after writes and removals. A different signing journal conflicts, even for the same account. Do not retry an uncertain write by generating another device. Reopen the slot first.

## Alternatives and consequences

Saving the words would expose account recovery material and re-deriving a device would change the journal. A plaintext file or user preference would give any reader direct access to private keys. Requiring a separate password would change the recovery model.

Automatic access trusts the unlocked OS session. Local removal cannot revoke other processes, other devices, old snapshots or knowledge of the phrase. The current record is for a journal before its first message. Reject a save with an existing tip. Before enabling sending through the client API, reconcile the verified archive tip, enforce a single writer and handle rollback and interrupted commits. Do not use this credential as a chain checkpoint. No changes to LOT, signed blocks or network profiles.
