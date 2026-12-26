# ADR 0036. Recipient-bound invitations

Accepted for the limited invitation cycle in 0.74.0. See the [threat model, alternatives and offline checks](../INVITATIONS.md).

## Decision

Limit who can read a copied invitation. The issuer must already have a verified public contact card for the intended recipient. A private invitation contains the issuer's authenticated card, signed for that recipient and encrypted to the account's existing recovery-compatible key. Use separate protocol labels and the existing library interfaces for HPKE and Ed25519. This decision does not constitute a security audit.

The intended account can read the same code on several devices, including a restored device with a new journal. An unrelated account must fail without seeing the card. Do not promise anonymity, revocation, expiry, unique use or protection after disclosure of the recovery phrase. A recipient can share the decrypted public card. The invitation has no addresses and carries no budget or authorization to contact, dial, post or replicate.

## Failure and consent

Preview offline without modifying local data. Treat an invalid envelope, wrong account or unsupported private profile as a failed check. Never expose a partial card, probe the network or fall back to v1. Require an explicit save after the user compares the full sender ID. Verify the invitation again at acceptance and bind the action to the reviewed account. Preserve local names on repeated acceptance.

## Compatibility and rollout

Keep ordinary cards and public v1 invitations unchanged. Use a separate version prefix and capability so old readers reject private codes safely. Third-party clients need the same language-neutral specification, synthetic vectors in both directions and API access before Messenger exposes the feature. Start with a preview option in Messenger until the release checks pass. Browser sessions without these methods remain unchanged.

Neither contact acceptance nor rejection affects journal tips, retention, recovery, transport trust or network settings. Keep all invitation data out of logs. No new shared state or central service is required. The scope is copied code disclosure. Unsolicited traffic and archive flooding remain separate work.
