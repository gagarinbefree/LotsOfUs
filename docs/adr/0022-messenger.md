# ADR 0022. Share a saved archive across Messenger destinations

Accepted for LotsOfUs 0.20.0.

## Context

The saved device has one native handle, an exclusive archive lock and optional network activity. Reopening the archive for each destination could interrupt replication. A recovered thread may have no public card. A saved card may have no messages.

## Decision

Keep the archive owner above [MessengerHome](../../client/lib/messenger.dart). Show the device and retry controls when the archive cannot open. On successful attachment, open Chats. Use a navigation rail when both width and height permit it, with bottom navigation on smaller screens. Switching destinations preserves the account, archive and optional background service. Return to Settings to refresh the counters.

Use [conversations.list](../API.md#local-messaging) via the typed session for both lists. A timestamp qualifies a row for Chats. A saved card qualifies it for Contacts. Include a row in both when both conditions hold. The recovery route can display the combined list. Restrict local searches to the public nickname and account ID. Discard the query on closing search or switching destinations. Never change stored Unicode names for display or lookup.

## Consequences

The application can navigate while offline and open an unsaved conversation without registering a contact. Sending still requires a verified public card. No new RPC method, database or on-disk index is required. Search scans the current summaries in memory. Long-list performance on physical phones remains to be measured.

The [navigation tests](../../client/test/messenger_test.dart) cover failed attachment, a single open across destinations, active and inactive contacts, Unicode search and both layouts. The [packaged client test](../../client/integration_test/bridge_test.dart) exercises public card verification, messaging, a restart and recovery into a clean archive.
