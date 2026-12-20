# ADR 0002. Single-phrase recovery

Accepted for the first version. Extends [ADR 0001](0001-foundations.md).

## Goal

After losing every device, recover the account and surviving incoming and outgoing messages using only a secret phrase. Open the latest message without loading the start of the conversation.

## Decision and alternatives

Generate 24 [BIP39](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki) words with an empty BIP39 passphrase. The same secret must reproduce identity and access to history. The owner safeguards it. No previous phone, archive password or central service is required. Unlock codes and biometrics are local only.

Recovery creates a new signing key and journal for the existing account. Blocks and public key information must supply everything else needed for reading. The phrase contains no messages.

An archive password adds a second secret. Identity-only recovery loses access to past messages. The chosen design grants full access through the phrase. The envelope in field M and device key management require separate verification.

## Consequences

Anyone holding the words can impersonate the owner and read available history. Local cleanup and PIN changes cannot revoke that access. Warn users at registration. See the [acceptance plan](../../ROADMAP.md).
