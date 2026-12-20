# ADR 0019. Opt-in peer discovery

Accepted in 0.15.0. [Client API 1.6](../API.md#peer-network) adds one startup operation. A session validates at most 32 supplied addresses before binding. Pinned targets expire on stop. There is no built-in bootstrap service. A configured standalone node can supply a stable entry point. Calling the old start method never enables discovery.

Local mDNS is a separate choice. Messenger requires consent to bind all IPv4 interfaces and announce presence. Network isolation, firewalls and mobile multicast restrictions can prevent discovery. Addresses and transport IDs are public to listeners and do not authenticate an account.

Concurrent TCP dials may prevent a pair from connecting under the one-connection limit. The participant with the smaller libp2p PeerId initiates discovery dials. Each process retains at most 32 discovered endpoints until their announcements expire, independently of explicit retry targets. An asymmetric multicast path may require an explicit dial. Never treat a discovered endpoint as a verified contact.

Verify with the isolated Docker bridge in [node/smoke.sh](../../node/smoke.sh). The check requires a completed inventory comparison on each side. The same transport serves the console and embedded listener. Two real phones have not been tested.
