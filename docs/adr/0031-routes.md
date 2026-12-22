# ADR 0031. Explicit alternate routes

Accepted for LotsOfUs 0.29.0 and native Client API 1.11. Extends [local preferences](0028-trusted-peers.md) and [stalled connection handling](0026-stalled-peers.md).

Group startup addresses by their final pinned transport identity. Deduplicate identical routes within each group. Preserve caller order for the initial attempt and ask libp2p to try one route at a time. Rotate the first candidate after a dial is scheduled. A wrong identity can terminate the attempt, in which case a subsequent maintenance tick can use another candidate.

Keep one peer status per identity. A successful connection suppresses competing retry attempts. Manual persistent connection requests replace the group and clear its rotation state. Discovery, one-shot dials and relay consent remain separate. The session keeps no rotation state after stop.

This supports explicit alternate paths during outages. It cannot provide anonymity or overcome the loss of all reachable routes. No discovery service, background startup or hidden fallback address is introduced. Test with separate processes and loopback endpoints before device trials.
