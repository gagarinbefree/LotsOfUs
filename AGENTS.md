# LotsOfUs project rules

These decisions apply to the entire project and future sessions. Use them in planning, implementation and review. Record new explicit decisions in the relevant documentation. Do not ask for approval again for decisions the owner has already made.

## Before editing

- Build and run all network simulators exclusively in Docker on Linux. On the owner's workstation use the host from `git config --local --get lotsofus.simulatorHost` through `tools/simulator.ps1` over SSH. Never publish or change the value without instructions. Other developers use Docker on their own Linux machine as described in the [simulator guide](simulator/README.md). Edit local sources in this checkout. Send only the allowlisted inputs. Never transfer keys, real archives or user settings. Exclude `lotsofus-simulator` from Rust builds, tests, Clippy and coverage everywhere else, including public CI. Test the native bridge separately in `client/rust`.
- Use the installed local Android Emulator for [Messenger runtime checks](client/README.md#device-smoke-test). Run with disposable credentials and archives. Keep the emulator profile unchanged and report physical-device checks separately. The Linux Docker rule still applies to network simulations.
- On the owner's Windows machine install tools directly under the directory from `git config --local --get lotsofus.windowsTools`, without adding a LotsOfUs subdirectory. Keep sources and build outputs in the project workspace.
- Read [PROTOCOL.md](PROTOCOL.md) and [QUALITY.md](QUALITY.md). Consult the [architecture](ARCHITECTURE.md), [stack](TECH_STACK.md), [security requirements](SECURITY.md) and [contribution process](CONTRIBUTING.md) for the task.
- Follow the [roadmap](ROADMAP.md) and [decisions](docs/adr/0001-foundations.md). Distinguish accepted requirements from implemented features.
- Use English for project files, documentation, examples, comments, UI and diagnostics. Preserve multilingual user input and interoperability fixtures. Use UTF-8. Avoid U+2014, U+00AB and U+00BB in text, responses and progress updates. Use straight double quotes.

## Repository and API

- Keep Core and Messenger in the single [LotsOfUs repository](https://github.com/gagarinbefree/LotsOfUs). Flutter stays in `client/`. Do not split Git history or introduce another remote.
- The [public client API](docs/API.md) is the exclusive route from Messenger to Core. Expose a use case through `api/` before using it in a client. Keep Flutter and its generator out of the public Rust library. The bridge adapts transport types only. Do not depend directly on engine types, private files or cryptographic libraries from the client. Check the boundary with `tools/check-client-api.ps1`.
- Keep all official client operations available to third-party clients. Document public methods, inputs, outputs, errors, lifecycle and compatibility. Test contracts and an independent caller. Version the API independently from the application and wire formats.
- Developers must also be able to implement a compatible client in any language without Flutter, Rust, FFI or reading reference sources. Follow [ADR 0003](docs/adr/0003-independent-clients.md). When an external contract changes, update the language-neutral specification, version, compatibility rules, reference vectors and bidirectional tests in a second language. Cover identity, encryption, blocks, LOT files, sync and P2P. Check interoperability in CI. Claim only verified levels of support.
- Follow [ADR 0014](docs/adr/0014-archive-session.md) for archive access. Keep the directory lock in the API session, verify continuity before updating a device checkpoint and preserve the last trusted position on warnings. Use isolated temporary archives and disposable credential slots for tests.
- Keep [standalone identity](docs/adr/0018-node.md) optional and separate from message keys. Follow [ADR 0019](docs/adr/0019-discovery.md) for startup peers and explicit LAN consent. Test mDNS on isolated bridges.
- Follow [ADR 0017](docs/adr/0017-foreground-sync.md) for opt-in retries, foreground updates and local history controls. Keep one-shot dialing available. Preserve drafts and reading position. Confirm finite history changes, test only with disposable archives and preserve the trusted tip when older segments expire.
- Follow [ADR 0016](docs/adr/0016-session-network.md) for client networking. Use the same locked replica and P2P profile as the headless transport. Follow [ADR 0033](docs/adr/0033-startup.md) for explicit device-local launch consent. Keep startup opt-in, default to loopback, require pinned remote addresses and stop with the archive. Test real sockets through separate API processes.
- Follow [ADR 0015](docs/adr/0015-local-messaging.md) for sends. Verify the journal, reserve the exact encrypted record for a saved device, sync LOT and advance the checkpoint. Never retry by silently signing another message. Keep contacts local and distinguish local persistence from delivery.

## Product invariants

- Keep communication usable through blocking, outages and partitions. Work locally without a mandatory central server. Do not promise anonymity or guaranteed delivery.
- Each device has a separate chain. One signed block holds one message. Preserve format 0.2, the `.lot` extension, full keys and signatures, mandatory nickname in each block and public UTC timestamp. Level-one privacy encrypts message contents for the participants.
- Use [LOT v1](docs/LOT.md) segments. Do not introduce SQLite, another database or a disk index. Build offsets in memory at archive open. See [ADR 0005](docs/adr/0005-archive.md) for a possible future change.
- Replicate every journal for the chosen number of days or all available history. Fetch newest first. Local expiry cannot retract other copies. No mining, fees or message deletion. Follow the [limited invitation plan](ROADMAP.md#limited-invitations-0710-to-0800) for 0.71.0 to 0.80.0. Keep activity budgets and their transfer deferred. Treat the other spam protection ideas as future work.
- Apply [retention](docs/adr/0007-history.md) locally across all journals. Default to unlimited. N UTC calendar days include today. Verify old segments before pruning. Keep damaged parts for diagnosis and never delete peer data. Test changes only on disposable archives.
- Follow [P2P v1](docs/P2P.md) and [ADR 0006](docs/adr/0006-p2p.md). Verify incoming blocks before storing or forwarding. Default to loopback. Public discovery and mDNS require explicit user choice. Test compatibility and reconnection across separate processes.
- Use [24-word BIP39 recovery](docs/adr/0002-recovery.md). The phrase and available network data must restore the account and both directions of history. Require neither a second password nor the original device. Warn about phrase theft. Use the [test profile](docs/CLIENTS.md). Interoperability does not constitute a security audit.

- Follow [ADR 0013](docs/adr/0013-device-storage.md) for saved devices. Require explicit opt-in after backup confirmation or recovery. Never persist recovery words or silently replace a credential. Reopening preserves both IDs. Recovery creates a fresh journal. Test only with disposable slots. Keep private bytes inside the engine and platform store. Use no plaintext fallback.

## Workflow

- While the owner works alone, push the owner's changes directly to main after checks without a separate branch or Pull Request. External contributors submit Pull Requests. Once the first external contributor joins, use shared branches and review for the owner too. Never rewrite shared history.
- Keep workflow concurrency scoped to the Git ref. Every new push to main must cancel obsolete runs on main. Keep each pull request independent.
- Use TDD for behavior changes. Write and run the test first, confirm why it fails, implement the smallest passing change, then refactor and rerun. Start bug fixes with a reproduction.
- Apply SOLID, DRY, KISS, YAGNI, Clean Architecture, ports and adapters, dependency injection, offline-first design, security by design and defensive programming.
- Implement protocol and storage rules once in Rust. Flutter uses Material 3, Riverpod and a typed bridge. The app, CLI and simulator share the engine.
- Between stages run the applicable tests, static checks and builds in [QUALITY.md](QUALITY.md). Do not weaken analyzers, tests or vectors to pass. Keep secrets and correspondence out of logs, fixtures and reports.
- Update specifications and check compatibility for protocol changes. Record significant architecture decisions in ADRs and notable changes in CHANGELOG.md.
- Verify results before finishing. Report checks, failures, unavailable tests and remaining limitations.

## Versions and README order

- Rewrite the root README for actual capabilities with every release. Review all commands, examples, links, restrictions and migration notes. A version bump alone is insufficient. Include the update in the same commit or Pull Request.
- All README files and UI text must be in English. Device locale must not switch the interface language. Allow nicknames in every writing system. Preserve spelling, case and Unicode composition. Limit names to 255 UTF-8 bytes after trimming surrounding whitespace.
- Start the root README with "Users" covering features, startup, privacy and limitations. Follow with "Developers" covering builds, tests, architecture and independent clients. Finish with "Contributors" and a link to [CONTRIBUTING.md](CONTRIBUTING.md).
- Synchronize application versions in Cargo.toml, Cargo.lock, client/rust/Cargo.toml, client/rust/Cargo.lock, client/pubspec.yaml, interop/package.json, interop/package-lock.json, README.md and CHANGELOG.md. Keep the API version consistent in its manifest and both lockfiles. Version the protocol separately. Review component READMEs and run `tools/check-release.ps1`.

## Documentation in code

- Write meaningful English comments for every handwritten function, method, constructor, class, interface, trait, struct, enum, type and module, including private declarations, utilities and tests. Explain every parameter by name, the return value or asynchronous completion, important errors and side effects. For a function without parameters or a return value, describe its action. Do not simply repeat a signature. Use language-native documentation for public APIs. Check compliance in review.
- Never hand-edit generated files or dependency sources.
