# ADR 0010. Local registration and session lifetime

Accepted for 0.7.1.

## Context and decision

The [engine](../../core/src/identity.rs) already creates a device and supports [one-phrase recovery](0002-recovery.md). Show the initial backup during registration. Protected persistent storage is pending.

Preview the nickname without creating keys. Explain phrase theft, visible metadata and session lifetime. On explicit action run registration on a Rust worker. Ignore repeated taps until completion. Reusing a name creates another account.

The [bridge](0009-bridge.md) exposes an opaque enrollment handle. Rust owns the device and pending phrase. Request a display copy only on explicit action on the active screen. On blur, manual hiding or exit remove the words and reset confirmation. Repeated reveals before confirmation show the same words.

Confirmation records intent without testing a written copy. Rust releases the original phrase and returns the public ID. Further reveal and confirm calls fail. Dispose of the handle on exit, including results arriving after closure.

## Limitations

Riverpod retains the public nickname. Flutter and bridge copies may linger. Screenshots, recordings, memory dumps and widget diagnostics can disclose words. Android requests [FLAG_SECURE](https://developer.android.com/security/fraud-prevention/activities) with no universal guarantee. Windows capture remains possible.

The app does not persist keys. Recovery after exit requires the phrase. Use only disposable test accounts. Network, block, contact and file formats remain unchanged.
