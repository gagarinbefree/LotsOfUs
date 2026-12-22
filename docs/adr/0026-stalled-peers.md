# ADR 0026. Recover a stalled pinned connection

Implemented in LotsOfUs 0.24.0. Extends [foreground retries](0017-foreground-sync.md) and [startup peers](0019-discovery.md).

## Context

A TCP path can stop carrying replies while the transport still reports a connected peer. Dropping the pull cursor alone leaves the next dial blocked by the existing connection. An active close can also leave the old local and remote port combination temporarily unavailable.

## Decision

Use the existing libp2p request timeout. Discard a failed pull only if both its peer and request ID match the active request. On timeout, check the current explicit retry list from the embedded session or console. Close only the connection identified by the failure. A different connection to that peer may still work. Leave one-shot dials and discovery-only peers outside this close policy.

Retain the ten-second maintenance timer. Request a fresh outbound port for managed dials where supported and keep the original destination and peer ID. A successful connection restarts normal newest-first inventory. Verified local descriptors suppress repeat downloads. Never sign a replacement message during recovery. Stop releases the listener and its in-memory retry list.

## Consequences

Timeouts can also occur on slow healthy links. Reconnection costs another handshake and a new inventory scan. Repeated outages can delay older pages indefinitely. There is no deadline for delivery. A changed remote identity needs a new trusted address. The API, wire protocol, credentials and files stay compatible.

The [loopback test](../../interop/client-api.test.mjs) refuses initial connections, allows local writing, drops replies mid-transfer and leaves the original socket open. Two separate clients must converge through a fresh connection and preserve verified records on reopen. This test does not measure phone sleep, carrier filtering or real interface changes.
