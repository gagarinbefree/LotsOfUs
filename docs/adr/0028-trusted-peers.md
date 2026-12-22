# ADR 0028. Local peer preferences

Accepted for LotsOfUs 0.26.0. Keep startup consent from [ADR 0019](0019-discovery.md). Store an explicitly verified list of direct transport addresses per account in the locked archive directory. A transport pin cannot authenticate a contact card.

Use a separate local `trusted-ACCOUNT.peers` file with up to 32 canonical endpoints, each at most 256 bytes plus a line feed. Reject duplicate identities and invalid entries. Read with a fixed limit. Validate the entire list before syncing a temporary file and atomically replacing the prior revision. The empty list has zero bytes. Keep addresses out of LOT, device credentials and logs.

Treat this local file as sensitive plaintext. File access can disclose or change a user's intended peers. Load only on request, show the list before use and require separate startup. Clearing the preference cannot erase copies in backups. Forgetting credentials leaves local archive data intact.
