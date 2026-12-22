# ADR 0029. Bound repeated inventory traffic

Accepted for LotsOfUs 0.27.0. Preserve the [v1 protocol](../P2P.md) and the ten-second comparison timer.

Remember one BLAKE3 digest of the first validated inventory page and a skip count per connected peer. Let the usual parser validate each response and decide what to request. If the next operation is a cursor after the same first page, defer that tail up to five consecutive times. A block request always proceeds. Only a complete comparison advances the success time.

Reset after a missing response, error, disconnect or history window change. Discard the state on shutdown. A changed head or the sixth repeat starts normal pagination. A shorter first page already ends the comparison. A delayed older record can take up to six comparisons to reach an idle receiver. Outages and slow scans can delay progress further.

In one Windows loopback check, two API sessions shared 33 synthetic records. Over 60 idle seconds the sum of incoming and outgoing application payloads at one endpoint was 31,992 bytes in 0.26.0 and 17,512 in 0.27.0. This observation excludes transport overhead. It is not a forecast of carrier traffic.
