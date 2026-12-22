# ADR 0030. Foreground timers and idle Android checks

Accepted in 0.28.0. Updates the five-second polling rule in [ADR 0021](0021-android-sync.md).

Suspend screen refresh timers for chats, history recovery and diagnostics whenever the app leaves the resumed state. Recreate one timer on resume, retaining the existing visible route checks. Keep archive cleanup, sync comparisons and dial consent unchanged.

For the optional Android service, use one timer after each completed check. While paused, two quiet five-second checks lead to intervals of 10, 20 and then 30 seconds. A changed archive count or a return to the foreground resets the interval. Use the existing epoch to prevent a delayed completion from rearming a stopped scheduler.

A controlled 120-second idle test observes six service checks instead of 24. This measures callback frequency only. Notifications and detection of a stopped service can be delayed. OS scheduling can add further delay. Physical-device battery measurements remain outstanding.
