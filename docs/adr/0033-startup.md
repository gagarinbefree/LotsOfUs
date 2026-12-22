# ADR 0033. Opt-in startup on a saved device

A saved peer book is plaintext and can change. Saving an address alone cannot establish consent for future sessions. Keep a second authenticated, encrypted snapshot per local journal using the existing local preference store. A new device, including phrase recovery, starts without this grant. Validate the complete current list and compare the ordered strings on each launch. Invalidate the grant before replacing the book. File rollback by a local attacker is outside the prototype's protection.

Only the reference client starts the listener, once after fresh attachment with an empty or verified chain. Use loopback, no discovery and only the previously approved peers. Stop cancels this session's retries. A separate control revokes the grant. Background service, relay, LAN announcements and history retrieval require separate decisions. The process API never starts a listener on archive open.
