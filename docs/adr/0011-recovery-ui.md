# ADR 0011. Account recovery in Messenger

Accepted for 0.7.2.

## Context and decision

Closing the [registration session](0010-registration.md) leaves no saved keys. The [single-phrase policy](0002-recovery.md) requires only 24 words. Nicknames can repeat and appear in sent blocks.

Offer recovery from the initial screen without a nickname. Flutter counts words for guidance. Rust validates the input. Limit each request to 1024 UTF-8 bytes before trimming and collapsing whitespace. This client limit now lives in [API v1](../API.md). Preserve spelling and case.

`Device::recover` checks the 24 English words and BIP39 checksum. Invalid input creates no account. Success returns an opaque device with the same account ID and a fresh journal signing key. Never enable phrase reveal for this session. Registration and recovery screens display both public IDs for comparison.

Recovery is offline. Another valid phrase opens another account. Without a known public ID the app cannot determine whether the user meant that account.

## Data lifetime

Obscure text by default. Request that Flutter disable autocorrect, suggestions and keyboard personalization. Clear input and recreate the editor on app switch and submission. Keep words out of Riverpod and logs. Handwritten Rust wraps original and normalized strings in `Zeroizing`. Flutter, generated bindings, the keyboard and OS may retain copies.

Dispose of handles on exit and late completion. Persistent storage, nickname lookup and history download remain pending. Only use disposable LotsOfUs test phrases.

## Verification

The [bridge test](../../client/rust/tests/recovery.rs) compares public keys from two recoveries. The [application test](../../client/integration_test/bridge_test.dart) closes the original session, rejects an invalid checksum and restores the account with a new journal. Exclude words from reports, screen recordings and widget dumps. No protocol or file format changes.
