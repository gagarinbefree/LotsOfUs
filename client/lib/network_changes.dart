import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'client_api.dart';

/// Notify an attached session of default network changes without exposing addresses.
final class NetworkChanges {
  /// Observe [events] and app resumes for [session] until this watcher is disposed.
  NetworkChanges(this.session, Stream<Object?> events) {
    _lifecycle = AppLifecycleListener(onResume: _schedule);
    _subscription = events.listen((_) => _schedule(), onError: (Object _) {});
  }

  /// Return an observer of Android default network availability for [session].
  factory NetworkChanges.android(NetworkRefresh session) => NetworkChanges(
    session,
    const EventChannel('org.lotsofus/connectivity').receiveBroadcastStream(),
  );

  /// Only the current account may receive hints.
  final NetworkRefresh session;
  late final AppLifecycleListener _lifecycle;
  late final StreamSubscription<Object?> _subscription;
  Timer? _timer;

  /// Coalesce rapid loss and availability callbacks into one retry.
  void _schedule() {
    _timer?.cancel();
    _timer = Timer(const Duration(milliseconds: 750), _refresh);
  }

  /// Complete after a best-effort hint. The listener may already be stopped.
  Future<void> _refresh() async {
    try {
      await session.refreshNetwork();
    } on Object {
      // The independent periodic retry remains active while connected.
    }
  }

  /// Stop callbacks and discard any pending hint when the account closes.
  void dispose() {
    _timer?.cancel();
    _lifecycle.dispose();
    unawaited(_subscription.cancel());
  }
}
