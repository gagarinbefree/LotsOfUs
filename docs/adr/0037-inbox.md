# ADR 0037. Local recipient controls

## Decision

Keep a separate native inbox over verified direct conversations. Identify an author by the authenticated account ID across journals. A saved card or explicit acceptance admits a conversation. An unsaved conversation with an incoming message starts in Requests. Outgoing-only history remains visible. Restoring both directions can reveal incoming history before any card is saved.

Reading a request summary must not mark it read, send a receipt, save a card or start networking. Show the full ID before a decision. A reply still needs a verified card. Decline suppresses further requests from that account until reviewed. A block overrides saved contacts and acceptance. Separate mute choices suppress generic alerts without changing unread progress. Keep group keys separate from account keys.

Store choices in the existing authenticated device-local storage under the archive lock. Missing settings use defaults. An invalid existing file must not silently enable notifications or reset choices. A recovered account uses a new journal and starts with defaults. Never put decisions in replicated blocks, logs or diagnostic exports.

## Scope

These are recipient preferences. They do not reject valid records, change retention, reduce network traffic or grant the sender any right to communicate. Low-level archive access remains available. Legacy clients and browser sessions may show unfiltered history. No activity budget, fees or central service. See the [API](../API.md#native-inbox) and [implementation stages](../../ROADMAP.md#recipient-controls).
