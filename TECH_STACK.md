# LotsOfUs technology stack

| Area | Choice |
|---|---|
| Messenger | Flutter, Dart, Material 3, Riverpod, path_provider for the app directory and English ARB resources. Routing with go_router is planned. |
| [Client API](docs/API.md) | Rust library v1 with [archive sessions](docs/adr/0014-archive-session.md), optional JSON-RPC process with private pipes, Python and Node.js consumers |
| Native adapter | flutter_rust_bridge 2.13.0, CMake on Windows and cargo-ndk 4.1.2 on Android |
| Engine and console node | Rust, Cargo workspace, Tokio, tracing |
| [Device credentials](docs/adr/0013-device-storage.md) | keyring-core, windows-native-keyring-store with local persistence and android-native-keyring-store with Android Keystore |
| Local data | [LOT segments](docs/LOT.md), [in-memory offset table](docs/adr/0005-archive.md) and [local history policy](docs/adr/0007-history.md) |
| Network | rust-libp2p, QUIC v1 and TCP with Noise and Yamux, selected by address |
| Discovery and connectivity | Explicit addresses and opt-in mDNS. Kademlia DHT, Identify, Ping, AutoNAT, Circuit Relay and DCUtR are planned. |
| Delivery and synchronization | GossipSub for new blocks, Request/Response for gaps and history |
| [Simulator](simulator/README.md) | Linux, Docker Engine with Buildx, Rust 1.99.0 builder, Ubuntu 26.04 runtime, controlled Tokio clock and event queue |
| Builds and checks | GitHub Actions and [quality tools](QUALITY.md) |

The console and [Client API network worker](docs/adr/0016-session-network.md) share a Rust transport library implementing `/lotsofus/sync/1.0.0` and GossipSub topic `/lotsofus/blocks/1.0.0`. The [network profile](docs/P2P.md) versions both independently of blocks. Contact exchange through `/lotsofus/identity/1.0.0` and automatic transport selection are pending.

## Keys and signatures

Use ed25519-dalek for Ed25519 signatures, BLAKE3 for hashes, BIP39 for recovery words, HKDF for derivation, getrandom for randomness and zeroize for secret cleanup. The prototype uses hpke, chacha20poly1305 and [24-word recovery](docs/adr/0002-recovery.md). The [language-independent profile](docs/CLIENTS.md) has Rust and JavaScript tests using Node.js 24. Parameters and key separation need independent review before real use. There has been no independent audit.

## Platforms

Target Windows and Android first, then Linux and iOS, then macOS. The archive node must operate without Flutter and support Docker deployment. No central registration, paid services or cloud storage are required. Pin SDKs and dependencies in project configuration and verify tools in each build environment.

## Flutter Web

Compile the shared Flutter application for the web and the public Rust API for wasm32-unknown-unknown. Use wasm-bindgen 0.2.130, a scoped service worker and Playwright with installed Chrome. See the [build steps](client/README.md#flutter-web).
