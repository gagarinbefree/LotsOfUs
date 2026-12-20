# ADR 0017. Session retries, visible conversations and local retention

Accepted for 0.13.0. Extends [the session listener](0016-session-network.md) and [the local archive](0014-archive-session.md) using [Client API 1.5](../API.md).

## Connection lifetime

Keep one-shot dialing compatible. Explicit retry consent applies to one pinned IPv4 endpoint. Keep at most 32 entries in memory, replacing the address for an existing peer ID. Reuse the transport's ten-second maintenance timer. Disconnecting a stream leaves the intended peer in the list. Stopping the listener clears the list. No persisted bootstrap list, mDNS or identity substitution is implied. A restart of the remote listener needs a new trusted address.

## Conversation views

Only poll while the route is visible and the app is resumed. Check the indexed count and UTC date every two seconds. Read the newest participant page after a change. Defer thread replacement while the user is reading earlier records or sending. A failed poll retains the last readable view. Retry on the next tick. Manual refresh remains available. This is a foreground display mechanism. No push notification or delivery confirmation is generated.

## History lifetime

Use the existing [UTC window and verification rules](0007-history.md). Opening a bare API archive still performs no cleanup. Messenger requests maintenance on attachment and once per minute while running. The engine applies the stored preference once per cutoff. A confirmed change invokes the same verified cleanup as the CLI under the shared lock. After the cutoff changes the worker discards old comparison cursors before processing new replies. All journals share the local choice. No policy is propagated.

If an inactive device's entire journal has expired, a trusted checkpoint older than the cutoff can anchor the next send when there is no pending write. Preserve the sequence and predecessor digest. A missing recent checkpoint remains a rollback warning. Full retention requires the complete chain, so extending the window may temporarily block sending until missing predecessors are fetched. Never reset a journal to resolve that warning.

Storage failures during a change can leave a newly saved setting with incomplete cleanup. Detach and release the network worker after dropping the replica lock. Reopen after addressing the cause. Never silently retry a send.
