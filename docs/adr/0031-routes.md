# ADR 0031. Explicit alternate routes

Accepted for LotsOfUs 0.29.0 and native Client API 1.11. Extends [local preferences](0028-trusted-peers.md) and [stalled connection handling](0026-stalled-peers.md).

Group startup addresses by their final pinned transport identity. Deduplicate identical routes within each group. Preserve caller order for the initial attempt and ask libp2p to try one route at a time. Rotate the first candidate after a dial is scheduled. A wrong identity can terminate the attempt, in which case a subsequent maintenance tick can use another candidate.

Keep one peer status per identity. A successful connection suppresses competing retry attempts. Manual persistent connection requests replace the group and clear its rotation state. Discovery, one-shot dials and relay consent remain separate. The session keeps no rotation state after stop.

## Bounded search from 0.43.0

After losing the last connection to a configured identity or rejecting an unexpected transport identity, rotate through the current approved alternatives without waiting for periodic maintenance. Keep the disconnected and idle condition. For one configured group, allow at most one extra scheduled search for two addresses or two for larger groups in a ten-second window. Single addresses, unapproved suggestions and discovery-only identities receive no extra attempts. The normal timer remains responsible for recovery when all candidates are down. Replacing the group discards its search state.

## Reusing a synchronized route from 0.63.0

Remember the index and connection ID of an outbound route only on an exact match within its approved group. Promote that index after a completed comparison on that connection. A timeout advances past it. On a scheduled dial normal rotation resumes, so a failed path cannot starve the alternatives. No address learned through discovery is added. Replacing the list or stopping the listener discards the preference. This policy estimates availability without active bandwidth or latency probes.

This supports explicit alternate paths during outages. It cannot provide anonymity or overcome the loss of all reachable routes. No discovery service, background startup or hidden fallback address is introduced. Test with separate processes and loopback endpoints before device trials.
