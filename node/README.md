# LotsOfUs archive node

## Users

The node stores verified encrypted messages without a Messenger account. Anyone connected can retrieve retained blocks and inspect public metadata. There is no spam filter or disk quota. Monitor free space. Use test data and a dedicated private directory protected by your account's access controls. Never put it in a shared or synchronized folder.

For a peer configured with `--peer` or `peer=ADDRESS`, a timed-out inventory or block request can close the affected connection. The next maintenance cycle retries disconnected peers. Verified records remain on disk. A console `dial` alone never adds a retry target. See [stalled peers](../docs/adr/0026-stalled-peers.md).

Repeat `--peer` or `peer=ADDRESS` with different routes ending in the same transport ID to enable [fallback](../docs/adr/0031-routes.md). No public address directory is consulted.

The 0.47.0 node streams LOT frames when rebuilding its index and checking old parts before removal. Run `lotsofus-node --archive-check DIR` with the node stopped to verify a local archive. Peak memory depends on record count, journal count and the active workload. See [memory checks](../QUALITY.md#archive-memory-checks).

After a storage failure, stop the node, free space outside the archive and restart it. Inventory requests fail while a write is uncertain. Keep suspect files for diagnosis. See [LOT recovery](../docs/LOT.md#verification-and-recovery).

Run `lotsofus-node --serve my-archive --config node/example.conf` from the checkout. Windows users can run `target\debug\lotsofus-node.exe` after building. Copy the example to a private `node.conf` before editing. The example uses loopback. Replace the IP with an interface you intend to expose to share records with other machines. Share the printed address privately. Keep the port and IP fixed for reconnects.

Profile v1 is a UTF-8 file up to 65536 bytes. Write one setting per line without spaces around the equals sign. Blank lines and lines beginning with # are ignored. Unknown names, duplicate singletons and invalid values stop startup.

| Setting | Meaning |
|---|---|
| `listen=/ip4/127.0.0.1/tcp/4100` | Optional [P2P address](../docs/P2P.md) without a peer ID. Default is loopback with an assigned port. |
| `history=all` | Optional override on each start. A positive UTC day count removes verified older local files. When omitted the saved preference applies, initially all. |
| `peer=ADDRESS` | Up to 32 bootstrap lines with complete addresses ending in /p2p/PeerId. Obtain these from trusted operators. |

A configured launch creates a separate unencrypted libp2p key in `my-archive/transport.key` under the archive lock. Unix creation mode is 0600. On Windows restrict the parent directory ACL before first use. Protect the file like a credential. Whoever copies it can impersonate this endpoint. It cannot decrypt messages. Restarting keeps the ID. Losing the file creates a different ID on the next launch. A corrupt file stops startup. A standalone node is linkable across sessions.

Type `stats` to see connected peers, indexed records and history. Configured nodes also emit these counters every ten seconds. These counts cannot prove completeness. Use `quit` or Ctrl+C to stop. Without `--config` the old ephemeral behavior remains available. No archive migration is needed. Stop any previous writer before reusing a directory.

### Circuit relay

Use a separate private directory and run `lotsofus-node --relay relay-state --listen /ip4/127.0.0.1/tcp/4101`. Copy the printed address to each client. Loopback works only on the same host. For other machines choose a specific reachable interface and a fixed port. Prefer a private network. Keep the key and port for restarts. On Docker use the same image and a separate volume, overriding the command with `--relay /archive --listen /ip4/127.0.0.1/tcp/4101`.

This mode runs a transport service without archive replication or Messenger credentials. Anyone with access can request service. Reservations and concurrent circuits are each limited to 32. The library imposes additional quotas. No operator authentication or billing is included. Restrict network exposure. Use Ctrl+C or `quit` to stop.

## Developers

Build from the repository root with `cargo build -p lotsofus-node --locked`. Test with `cargo test -p lotsofus-node --locked`. Docker on Linux can use the host network for a loopback-only listener.

```sh
docker build -f node/Dockerfile -t lotsofus-node .
docker run --rm -it --network host -v lots-history:/archive \
  -v "$PWD/node/example.conf:/node.conf:ro" lotsofus-node \
  --serve /archive --config /node.conf
bash node/smoke.sh
```

The example profile must be readable by UID 65532. A new named volume inherits the image directory ownership. Preserve the volume between launches. After building, the smoke check verifies the ID across two container starts on a disposable volume. It then tests mDNS and two-way synchronization between two containers on an isolated Docker network. For the remote launcher use `tools/simulator.ps1 -Login USER -CheckNode` with optional `-DockerContext NAME`. Use the same private host configuration as the [simulation guide](../simulator/README.md).

## Contributors

See [CONTRIBUTING.md](../CONTRIBUTING.md). Use disposable profiles and volumes. Do not publish private endpoints, keys or archives.
