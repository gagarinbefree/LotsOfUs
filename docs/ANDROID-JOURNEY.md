# Android exchange through a separate archive

## Scope

Run the signed native Messenger on two disposable Android emulators. A separate local Core process holds a temporary archive. The apps never need to be online at the same time. This exercises the installed UI and the public process API. It does not measure carrier connectivity, multicast, camera scanning, push delivery or physical battery drain.

## Reproduce

1. Build the host process from the repository root with `cargo build --locked -p lotsofus-api --features stdio`. Use Python 3 and the Android SDK platform tools.
2. Create two fresh, unlocked Android 15 emulators with English input, Wi-Fi and mobile data controls enabled. Use a phone image with a telephony service. Install the same signed release APK on both. Leave each at first launch. Do not reuse a personal profile. Disable screen capture and input logging. The public recovery fixtures are unsuitable for real accounts.
3. Run the following from the repository root. Replace the example paths and serials. On Windows include the executable extensions.

```sh
python3 -B examples/python/test_android_journey.py
python3 -B examples/python/android_journey.py --api target/debug/lotsofus-api --adb /path/to/adb --version 0.73.0 --disposable emulator-5554 emulator-5556
```

With limited memory add `--staggered` and start with only the first emulator running. At each prompt stop the previous emulator, boot the requested one with its original data and serial, unlock it and press Enter. Keep the host process open. The sequence is first, second, first.

Allow several minutes for UI automation. If the keyboard loses input, the script can repeat fixture entry once before saving a device. A failure exits without a success report. The host drops the temporary archive on normal exit. The app data persists on both emulators. Dispose of both test profiles after the run. Start over with fresh profiles after any interruption.

## What counts as success

- Restore two public fixture identities on separate devices. Save the verified contact cards locally. Use only a pinned endpoint on the emulator's host alias. The archive listens on loopback.
- Save the first message offline. Start the network and wait for one verified record on the host.
- Disable both radios. Save another message. Confirm that the archive still has just one record. Try mobile data and fall back to Wi-Fi when Android reports no cellular route. Wait for the second record without another send.
- Stop the first app and wait for zero archive connections. Open the second app, read both messages, send a reply and take the second app offline.
- Reopen the first saved device, approve startup again and read the reply. Verify the archive has no readable conversations. Close and rescan its LOT files. Require three unique records and zero duplicate, rejected, conflicting or incomplete records.

## Reading the report

All times are wall-clock intervals from a monotonic host clock. Upload starts before tapping Start network. Catch-up starts before the command to enable the successful transport. It includes Android scheduling and archive polling. The `peerDropped` flag records whether the host reported zero peers at the offline checkpoint. A false value does not imply that replication was working. A peer count can remain stale during an outage. Display times include UI navigation and accessibility polling. These are single-run observations.

The host reports submitted and received application payload bytes from `network.statistics`. These include inventory and incoming duplicates and exclude transport overhead. The duplicate count comes from rescanning the archive. It cannot measure repeated packets. Battery readings are Android's virtual charge levels.

## Regression run on 2026-12-22

Two Android 15 emulators ran the signed 0.38.0 client one at a time against the host process built with the 0.40.0 connection handling fix before the version bump. This run isolates the archive change while keeping the clients on an earlier release.

| Observation | Result |
|---|---:|
| Initial upload | 1,335 ms |
| Offline record reached the archive after Wi-Fi was enabled | 16,557 ms |
| Both records visible on the second emulator | 18,897 ms |
| Reply visible after restarting the first emulator and consenting to network startup | 15,599 ms |
| Archive application payload received / sent | 3,365 / 3,216 bytes |
| Unique records after reopening | 3 |
| Duplicate, rejected, conflicting or incomplete records | 0 |
| Readable archive conversations | 0 |
| Virtual charge on each emulator | 100% before and after |

Android reported no default network during the outage. The host still reported a connected peer at the offline checkpoint. Only the original record was present at that point. The next record arrived on Wi-Fi. Cellular service was unavailable. The virtual gauge cannot establish energy consumption. Physical phone tests are pending.

Before the fix, the debug host could stop its networking worker after rejecting a redundant path. The synchronization handler had registered that connection before the limit check. A regression test now verifies that rejecting a connection leaves no handler for the rejected peer.
