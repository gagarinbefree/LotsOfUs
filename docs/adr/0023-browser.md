# ADR 0023. Temporary Flutter Web sessions

Accepted for LotsOfUs 0.21.0 and Client API 1.8.0.

## Context

The public site must open as an installable Flutter app. A browser cannot load the native bridge or attach the desktop credential store and TCP listener.

## Decision

Use the same Flutter entry point and Material screens. Select the [web adapter](../../client/lib/web_core.dart) by conditional import. It talks to the public [WebAssembly binding](../../api/src/browser.rs). Rust owns keys, signature checks, text encryption, contacts, message ordering and LOT framing. A fresh journal lives in one tab. A file import must succeed as a unit. One export contains exactly one readable message.

Use HTTPS on the project subpath. Only static application resources belong in the scoped worker cache. Hash every resource before activating a complete revision. A waiting worker leaves an open account alone until its tabs close.

## Consequences

The browser supports no automatic replication, durable credentials, background sync or direct P2P. The native clients remain the network participants. Recovery requires the words and surviving files. A compromised origin can read input. Use disposable accounts only. No wire format changes are needed. Check both directions against the [JavaScript codec](../../interop/browser.mjs) and test the [native archive exchange](../../api/tests/portable.rs).
