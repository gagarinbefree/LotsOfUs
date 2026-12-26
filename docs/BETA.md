# Public beta readiness

Use disposable accounts and synthetic messages only. This candidate has no independent security audit. Direct delivery, anonymity and availability through any specific network restriction are unproven.

## Before installing

Follow the [installation and upgrade checklist](ALPHA.md#before-testing). Check the tag and commit, published SHA-256 values, APK signing certificate and expected files. Use the same signed APK on two disposable Android profiles. Keep a separate archive for each installation. Use a fresh browser profile for the PWA. Never include a recovery phrase, real message, address, account identifier or private archive in a report.

## Rehearsal

| Check | Expected observation |
|---|---|
| Registration | Review and correct a multilingual nickname before creating keys. Confirm the backup and device storage separately. |
| Invitations | Cancel a QR scan, review a valid contact, then test one explicit connection. A failed request retains the contact without persisting the route. |
| Handover | Start a listener and change networks while composing. Confirm catch-up, stop and repeat the change. The listener stays off. |
| Reachability | Review the public listener and approved relays. Interrupt the first relay, verify a circuit at a second endpoint and exchange messages after a direct upgrade. Record public NAT results separately. |
| Directory | Start three disposable API sessions with a shared approved seed. After a direct connection forms, stop the seed and verify continued transfer. Confirm stop discards learned addresses. |
| Groups | Check the complete roster. Open a received page, edit and restore its draft and check that alerts carry no group, sender or message text. |
| Private invitations | Use the [review checklist](INVITATIONS.md#release-review). Check the issuer and recipient IDs in full. Reject a copied code on an unrelated account. Verify cancellation before copy or save. |
| Receipts | Cancel first. Confirm explicitly, verify the authenticated response and repeat. Another sender or an unrelated digest must not change the original status. |
| Recovery | Close the original account and restore into a fresh archive. Replicated messages, confirmations and groups can return. Device-only drafts, saved addresses and read state must stay local. |
| Idle use | Record service checks with the virtual clock. Exercise memory pressure while reading older pages and again after returning to the newest. Record power measurements separately on real phones. |
| Startup and routes | Interrupt startup with approved peers. Stop during retry, then reopen. Check route suggestions before sharing. After synchronization interrupt the preferred path and check failover to an approved alternative. |
| Outbox | Send offline. Reopen, reconnect and check that the same signed record survives until an authenticated acknowledgement. |
| Recovery connection | Restore a disposable account with and without a separate approved address. Check that the address is absent from saved and startup peers. |
| Navigation | Search separately in chats and contacts. Switch tabs and check both queries and scroll positions. |
| Contact verification | Try a matching QR, an unrelated QR and a cancelled scan. Compare the full account fingerprint separately. |
| App lock | Enable system verification, cancel a challenge and test resume and cold start. Confirm that settings cannot be disabled without verification. Record the OS and authentication method separately. |
| Diagnostics | Review, cancel, then copy. Compare with the preview. Check that the report excludes user input, raw errors, addresses and IDs. |
| Browser | Verify the deployed version, offline reload and manual LOT exchange. Browser sessions are temporary. Native discovery, groups, notifications and receipts are unavailable. |

## Reproduce and record

Run the [quality gates](../QUALITY.md), including the independent process suite with the beta recovery scenario. Run `python -B tools/test_verify_packages.py` and `python -B tools/verify_packages.py DOWNLOAD_DIRECTORY`. Follow the [Android procedure](ANDROID-JOURNEY.md) and [Docker suite](../simulator/README.md) with the documented partition, resilience and load cases. Simulators must run in Docker on Linux.

Record the revision, operating systems, tool versions, test results and outstanding checks. Distinguish disposable emulator and loopback observations from physical device, public NAT, cellular and battery measurements. An unavailable check remains pending. Treat lost or duplicated records, a broken upgrade, automatic consent, exposed secrets or an unexpected package as release blockers. For uncertain writes preserve the archive and check history before retrying. Follow [security reporting](../SECURITY.md) for private disclosures.
