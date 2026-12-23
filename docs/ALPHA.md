# Public alpha test guide

Use disposable credentials and synthetic text. This build has no independent security audit. It does not guarantee delivery, anonymity, service availability or protection from traffic analysis. Never use it for sensitive communication.

## Before testing

1. Download the three binary packages and SHA256SUMS.txt from the same GitHub release. Compare the release tag with the source commit. With Python 3.11 or later run `python -B tools/verify_packages.py DOWNLOAD_DIRECTORY` from the checked-out source. The tool checks the original filenames, manifest, archive integrity and required files without running the binaries. Matching hashes detect corruption but cannot authenticate a compromised download source.
2. On Android check the APK with the SDK's `apksigner verify --print-certs`. Compare the signing certificate with a trusted previous build before replacing it. Keep any existing installation outside the experiment. Windows and Linux packages require a trusted download source.
3. Use a separate profile and empty archive for each installation. Keep your 24 words offline. Never include a phrase, account ID, private archive, peer address or message in a report.

## Acceptance checks

| Scenario | Expected observation |
|---|---|
| Offline start and restart | Device and journal IDs survive explicit storage. Starting a network requires consent. |
| Independent restoration | The same 24 words restore the account with another journal. Both message directions reappear after importing the original records. |
| Outage and reconnect | An offline write survives restart. A separate archive stores ciphertext and can supply the message while the sender is offline. |
| Retention | A limited window affects local visibility. Restoring a longer window cannot recreate missing blocks without another copy. |
| Route exchange | Inspect suggested addresses and choose individual pins. Changing saved routes revokes startup approval. |
| Android activity | A user-started service shows a generic alert without message contents. Returning clears the alert. Android may stop the service. |
| Direct chat | An editable quote survives reopening on saved devices. Copy requires an explicit action. |
| Small groups | Check all member IDs before sending. Each other account receives its own record. A nonparticipant can store the blocks without reading the group. |
| Interrupted write | Stop on a warning, preserve the archive and inspect the last trusted position. Never repeat an uncertain group send automatically. |
| Browser | Use manual LOT import and export. Reloading clears the temporary account. There is no live network or native group view. |

Follow [quality checks](../QUALITY.md), the [two-emulator procedure](ANDROID-JOURNEY.md) and the [Linux Docker simulator guide](../simulator/README.md). Run recovery and retry checks against disposable archives only. Load, partition and emulator results cannot establish physical battery consumption or carrier reachability.

## Limits and reporting

The signed timestamp, nickname, device public key, recipient account and message size are visible. A leaked phrase exposes available history. Group recipients see all member IDs and a sender can claim a roster without proof of acceptance. Peers can correlate independent copies. Established groups support local drafts and automatic foreground refresh. A draft for an unsent new group is temporary. File transfer and spam prevention are deferred.

For a reproducible failure include the version, platform, steps with synthetic input, expected behavior, observed behavior and whether an emulator or physical device was used. Follow [security reporting](../SECURITY.md) for private disclosures.
