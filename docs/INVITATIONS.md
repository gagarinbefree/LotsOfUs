# Limited invitations

## Threat model

The current public invitation is a contact card with optional route suggestions. Its holder can copy it without the sender's involvement. A valid signature authenticates a device binding. It cannot verify the human who handed over a screenshot.

| Situation | Desired behavior | Limit of protection |
|---|---|---|
| An unsolicited code arrives | Preview locally, inspect the account and decline without saving or dialing. | This does not stop someone from sending codes or messages. |
| A code is copied before use | Explore an invitation readable only with the intended account's credentials. | An authorized reader can still redistribute the contact card. |
| Someone substitutes an identity | Display the verified sender ID for comparison over a trusted channel. | An attacker can create a genuine invitation from a different account. |
| An author floods an archive | Keep verification, replication and retention independent of contact choices. | A valid signed record needs no invitation. Limiting code use cannot cap traffic or storage. |

Registration, recovery and reading replicated history require no invitation. No activity budget is allocated, tracked or transferred. Contact acceptance must not grant permission to send, expose local route settings or mark a message delivered. No invitation data belongs in diagnostics.

The [roadmap](../ROADMAP.md) tracks the alternatives and decision. The [existing invitation format](CLIENTS.md) remains available.
