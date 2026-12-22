# ADR 0027. Observe synchronization without recording traffic

Accepted for LotsOfUs 0.25.0 and native Client API 1.9.

The listener owns a set of aggregate counters and a timestamp for the latest completed comparison. Read the current peer set, pins and pull cursors in the same worker turn. Never persist the sample or copy socket addresses and message bodies into diagnostics. The transport identity is public but linkable. Avoid exporting it to telemetry.

The [API](../API.md#listener-statistics) counts application payloads once per submission. A gossip publication may reach many peers or none. A new received block must have passed validation and increased the local index. Retry counts include only newly scheduled maintenance dials for explicit pins. Failure categories are fixed. A retained category describes an earlier error even after recovery.

The UI samples while visible. Use the latest successful comparison with one peer and active request count as observations. The network has no authoritative total, delivery receipt or global percentage. Stopping a listener resets its sample. Browser sessions have no peer transport.
