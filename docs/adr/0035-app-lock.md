# 0035. Optional local authentication in Messenger

Accepted for Messenger 0.68.0.

## Decision

Let the user of a saved device enable or disable App lock with a fresh system challenge. Android and Windows choose the available credential or biometric method. Messenger receives a result and stores one local preference. The default is off. Browser sessions have no saved device or local prompt.

Check the preference before mounting the navigator. A read error leaves the cover in place with a retry action. While enabled, require explicit unlock on cold start, after hiding or pausing the app and after Lock now. Reject cancelled or unavailable prompts. Keep a running navigator mounted offstage with focus disabled to preserve drafts and optional synchronization.

A native prompt can report success before Flutter regains focus. From 0.69.1, a successful result received while inactive waits up to three seconds for the foreground. Require a fresh challenge if the app hides, pauses or detaches during that wait. Keep the current setting and the locked screen unchanged while waiting.

## Scope

This is protection against casual access to the UI on a shared screen. It does not encrypt the archive, authenticate API callers, hide system notifications or prevent access by software running as the same user. The preference can be changed outside the app by someone with access to local application data. The operating system controls authentication and may offer a fallback method. No new password, PIN, recovery secret or biometric data enters Core.

Keep the recovery phrase offline. If local authentication becomes unavailable, restore with the phrase on a trusted device. The new device has a fresh journal and can recover only available history.
