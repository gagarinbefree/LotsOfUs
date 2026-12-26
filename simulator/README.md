# LotsOfUs replication simulator

The simulator checks whether peers can recover their expected messages after two communities reconnect. Each virtual node runs the [Rust replication engine](../core/src/sync.rs) against its own temporary LOT archive. Signed test records come from a fixed public corpus. No user account or private keys are required.

Before restoring the bridge, the simulation copies a private invitation out of band to two disposable readers from the same account on opposite sides. An unrelated reader must fail. Both archive inventories must remain unchanged after rejecting the envelope as a LOT block. Look for `invitation=checked copies=2 unrelated=refused inventory=unchanged`. The usual recovery and permanent isolation checks still apply.

## Run on your own Linux host

From the repository root, use Bash, awk and Docker Engine with Buildx and the local `default` Docker context. No host Rust, Node.js or Flutter installation is required.

```bash
docker --context default version
docker --context default buildx version
bash simulator/run.sh --nodes 10 --seed 42 --loss 20 --trace > trace.txt
bash simulator/run.sh --suite
```

The initial build downloads the official Rust 1.99.0 and Ubuntu 26.04 images, compiler components and locked dependencies. The builder checks formatting, Clippy, executable tests and LLVM coverage. Docker can reuse checked layers for unchanged inputs. Only the simulator executable is copied into the Ubuntu runtime image.

Each scenario runs as UID 65532 with a read-only root, no external network, no published ports and no host directories attached. The container has a 1 GiB memory limit and a 256 MiB temporary filesystem for the archives. It is removed on exit. Docker keeps the image.

## Launch from Windows over SSH

Use PowerShell 7, Git, OpenSSH and tar. Set up key-based SSH login to your own Linux host with Docker and a home directory of the form `/home/LOGIN`. Verify its host key before the first run. Replace HOST and LOGIN with your own values.

```powershell
git config --local lotsofus.simulatorHost HOST
./tools/simulator.ps1 -Login LOGIN -Nodes 10 -Seed 42 -Loss 20 -Trace
./tools/simulator.ps1 -Login LOGIN -Suite -Rounds 48
```

Use `-IdentityFile PATH` for a specific private key. The key stays on your machine. Check SSH connectivity with `ssh LOGIN@HOST` if setup fails. The script requires a known host key and noninteractive authentication.

The launcher sends an allowlist of Rust sources, manifests, Cargo.lock, fixtures and build scripts from the working tree, including uncommitted changes. Each snapshot uses a private directory under `~/LotsOfUs/build.XXXXXXXX` on your host and remains available for diagnosis. To repeat a snapshot run `bash simulator/run.sh --suite` from its root.

## Parameters

| Linux | PowerShell | Meaning |
|---|---|---|
| `--nodes N` | `-Nodes N` | 10 through 1000, default 10 |
| `--suite` | `-Suite` | Run 10, 100 and 1000 in order. Pass first in Bash and omit the single size |
| `--seed N` | `-Seed N` | Unsigned 64-bit delivery seed, default 42 |
| `--loss N` | `-Loss N` | Per-packet loss probability as a percentage from 0 to 100, default 20 |
| `--rounds N` | `-Rounds N` | Recovery attempts from 1 to 64, default 48 |
| `--trace` | `-Trace` | Print virtual deadlines, delivery decisions and node IDs |
| `--keep-partition` | `-KeepPartition` | Restore local connectivity but leave the bridge disconnected |

## Repeat the isolation checks

Run `bash simulator/run.sh --resilience` or `./tools/simulator.ps1 -Login LOGIN -Resilience` without other scenario options. The command builds once and starts a fresh container per trial. Permanent separation at zero loss and total packet loss must each exit with 1, report divergence and show a nonempty gap without leaks. Docker or argument errors fail the check. The next three trials restore the bridge and allow recovery. A successful run ends with `resilience=passed`.

## Load matrix

Run `bash simulator/run.sh --load` on Linux or `./tools/simulator.ps1 -Login LOGIN -Load` from PowerShell over SSH. The matrix requires Bash 4.3 or later and accepts no additional scenario flags. Use one image and a fresh container per trial.

1. Require both isolation controls to diverge without leaks.
2. Run each size with seed 7 at 0% loss, seed 42 at 20% loss and seed 2026 at 35% loss. Allow up to 64 recovery rounds.
3. For each size repeat the 20% run in another container and compare the complete standard output after trimming trailing newlines.

| Virtual nodes | Expected final copies across all journals |
|---:|---:|
| 10 | 66 |
| 100 | 627 |
| 1000 | 6250 |

The numbers follow from the eight fixture records and each node's retention window. Each recovery run must report an isolated initial gap, zero final missing and unexpected records, the expected copy count and a positive byte count. Save the commit, parameters, round counts and `virtual_ms` lines. Expect three `replay=matched` lines and a final `load=passed`. Failed isolation, invalid output, a replay mismatch or any unexpected container failure stops the run.

Use `bash tools/ci/test-load.sh` to test the report reader with synthetic text. This command never starts a simulator.

## Reference results for 0.30.0

The Linux Docker run of `bash simulator/run.sh --load` passed both isolation controls and all nine recovery cases. All three repeated reports matched. The following rows show the highest loss setting at each size and the full set of loss settings at 1000 nodes.

| Nodes | Seed | Loss | Missing at partition | Recovery rounds | Final copies | Virtual ms | Delivered bytes |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 10 | 2026 | 35% | 42 | 62 | 66 | 620120 | 246889 |
| 100 | 2026 | 35% | 490 | 32 | 627 | 320319 | 1566466 |
| 1000 | 7 | 0% | 3915 | 2 | 6250 | 20515 | 6404061 |
| 1000 | 42 | 20% | 4364 | 25 | 6250 | 250157 | 18590380 |
| 1000 | 2026 | 35% | 4784 | 53 | 6250 | 530156 | 23687460 |

No trial leaked a record during isolation. Every recovery finished with zero missing and unexpected records. Under 35% loss, the 10-node trial took 62 of 64 rounds. The sequence of losses depends on the seed and topology. These observations cannot establish a guaranteed recovery time.

## Reference results for 0.19.0

On Linux x86-64, `bash simulator/run.sh --suite --seed 42 --loss 20 --rounds 48` produced these results. No block crossed the bridge during isolation and every node matched its own expected set after recovery.

| Nodes | Missing copies during partition | Recovery rounds | Final copies | Lost packets |
|---:|---:|---:|---:|---:|
| 10 | 45 | 20 | 66 | 124 |
| 100 | 439 | 21 | 627 | 1214 |
| 1000 | 4364 | 25 | 6250 | 13319 |

Compare the first example with `sha256sum trace.txt`. Scenario 1 with the supplied records and seed 42 produces `5c87058d823f96b58dc8c664eab9ce3d33ac31c64a490e20db911a055b6c71f4`. Docker build messages go to stderr. Keep the commit, scenario version and full command for reproducibility. The seed affects simulated delivery only.

## Read the report

- During `phase=partition`, expect some missing records and `leaks=0`.
- Each `round` reports summed copies, missing copies and unexpected copies. The simulator compares actual digests with the expected set for each retention policy.
- `virtual_ms` is elapsed scenario time. `bytes` counts delivered application payloads including duplicates. Neither measures real network speed.
- `result=converged` returns 0. Divergence returns 1, invalid arguments return 2 and internal failures return 3. SSH and Docker may return their own errors.

Both negative controls below should report `result=diverged` and exit with code 1. Run each separately.

```bash
bash simulator/run.sh --keep-partition --loss 0 --rounds 2
bash simulator/run.sh --loss 100 --rounds 2
```

Two archive hubs publish eight blocks across two journals. Some peers disconnect before UTC midnight. Retention ranges from one day to full history. Delays, duplicates, loss and reordering affect live records, queries and responses. After reconnection, peers request missing blocks every ten virtual seconds.

This is a deterministic one-process model. Use the [separate network tests](../README.md) for TCP, QUIC and GossipSub. Simulation results cannot predict throughput, resource use across 1000 physical devices or resistance to a specific filter. See [ADR 0008](../docs/adr/0008-simulator.md).
