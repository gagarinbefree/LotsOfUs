# ADR 0034. Fixed-roster encrypted group conversations

Accepted for native clients in 0.47.0.

Keep the existing single-recipient block, verification path and phrase recovery. A group is an exact name and a complete list of account IDs. Each local send uses one independent encrypted record for every other account. There is no shared key, administrator, invitation acceptance protocol or separately stored group directory. A changed roster or name creates another conversation. Removing someone from a new roster cannot revoke old records.

Use the [G1 text profile](../CLIENTS.md#group-text-profile-g1) for interoperability. Derive groups only from messages this account can read. Keep native group threads separate from direct conversations and the direct unread counter. Existing web and older clients display readable envelopes as ordinary text. No automatic reply, card import or new connection follows an incoming copy.

An authenticated author asserts a roster. This does not prove that the others consented or received identical content. Compare all IDs independently. A public observer may correlate recipients by journal, timing and size. Every replica pays the storage and traffic cost of two to seven records. Each copy commits separately. An interrupted write may leave a partial conversation and requires manual review.
