import 'package:flutter/widgets.dart';

import 'client_api.dart';
import 'foreground_timer.dart';

/// Observe archive counters only on the visible route while the app is in use.
mixin LiveArchive<T extends StatefulWidget> on State<T> {
  /// Cadence for lightweight snapshot reads. No plaintext is cached here.
  ForegroundTimer? _timer;

  /// Return whether the route can still consume an asynchronous response.
  bool get archiveVisible =>
      mounted &&
      WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed &&
      ModalRoute.of(context)?.isCurrent == true;

  /// Watch [session] if it exposes archive counters. Call [refresh] after activity
  /// and acknowledge changes only when the current view accepted the new page.
  void watchArchive(MessagingSession session, Future<bool> Function() refresh) {
    if (session is! ArchiveSession) return;
    final archive = session as ArchiveSession;
    String? seen;
    var reading = false;
    _timer = ForegroundTimer(const Duration(seconds: 2), (_) async {
      if (reading || !archiveVisible) return;
      reading = true;
      try {
        final status = await archive.archiveStatus();
        final revision =
            '${status.indexed}/${DateTime.now().millisecondsSinceEpoch ~/ Duration.millisecondsPerDay}';
        if (archiveVisible && revision != seen && await refresh()) {
          seen = revision;
        }
      } on Exception {
        // Keep the last good view and retry transient failures on the next tick.
        seen = null;
      } finally {
        reading = false;
      }
    });
  }

  /// Stop polling before releasing this route and its session references.
  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }
}
