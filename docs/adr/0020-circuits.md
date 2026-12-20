# ADR 0020. User-selected circuit transport

Accepted in 0.16.0. Use a separate libp2p Circuit Relay v2 process on a reachable TCP address. It holds a stable transport credential in a private directory. It does not open a message archive, hold account keys or expose a remote control channel. The service uses the library's duration, byte and rate limits plus local caps of 32 reservations and 32 circuits.

Messenger opts into a single relay per listener through [Client API 1.7](../API.md#peer-network). Restrict circuit dialing to the selected relay and verify the far peer ID separately. Enable Identify and DCUtR only for this startup mode. Avoid advertising every local address in Identify. A peer can still observe addresses during contact and upgrade. No hidden relay selection or public bootstrap is required.

Keep the local listener when a reservation expires. Try a new reservation on a maintenance tick. A new endpoint or peer ID needs explicit consent. Two connections per peer are allowed during upgrade. A direct connection can survive relay loss. UDP filtering, restrictive NAT mappings, port reuse and unavailable external interfaces can prevent upgrades.

The [three-process test](../../interop/client-api.test.mjs) requires an accepted circuit, two-way replication and a new record after terminating the relay. The [native tests](../../node/tests/network.rs) also exercise reservation loss and restoration with the same key. These tests run over local sockets. They do not establish success across all real-world NAT types.
