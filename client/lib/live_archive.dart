import 'package:flutter/widgets.dart';

import 'client_api.dart';
import 'foreground_timer.dart';

/// Release optional decrypted pages on memory pressure or when the app is paused.
final class _PageObserver with WidgetsBindingObserver {
  /// Use [release] only for local UI state. Never remove archive records.
  _PageObserver(this.release);
  final VoidCallback release;

  /// Ask the owning view to drop reloadable rows under memory pressure.
  @override
  void didHaveMemoryPressure() => release();

  /// Reduce cached rows only when [state] reaches a full pause.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused) release();
  }
}

/// Observe archive counters only on the visible route while the app is in use.
mixin LiveArchive<T extends StatefulWidget> on State<T> {
  _PageObserver? _pages;

  /// Observe [rows] at [scroll] and retain the newest twenty if [busy] is false.
  /// Call [more] after trimming to restore the older-page affordance and clear stale metadata.
  void releasePages(
    List<ChatMessage> rows,
    ScrollController scroll,
    bool Function() busy,
    VoidCallback more,
  ) {
    final observer = _PageObserver(() {
      if (!mounted ||
          busy() ||
          rows.length <= 20 ||
          !scroll.hasClients ||
          scroll.offset > 0) {
        return;
      }
      setState(() {
        rows.removeRange(20, rows.length);
        more();
      });
    });
    _pages = observer;
    WidgetsBinding.instance.addObserver(observer);
  }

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
    if (_pages case final observer?) {
      WidgetsBinding.instance.removeObserver(observer);
    }
    _timer?.cancel();
    super.dispose();
  }
}
