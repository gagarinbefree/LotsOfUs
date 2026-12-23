import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'client_api.dart';

/// Notify an attached session of default network changes without exposing addresses.
final class NetworkChanges {
  /// Observe [events] and app resumes for [session] until this watcher is disposed.
  NetworkChanges(this.session, Stream<Object?> events) {
    _lifecycle = AppLifecycleListener(onResume: _schedule);
    _subscription = events.listen(
      (available) => available == false ? _cancel() : _schedule(),
      onError: (Object _) {},
    );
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

  /// Invalidate pending status reads and retries on route changes or logout.
  int _generation = 0;

  /// Cancel pending work, including any continuation of a running hint.
  void _cancel() {
    _generation++;
    _timer?.cancel();
  }

  /// Coalesce availability and interface callbacks into one refresh.
  void _schedule() {
    _cancel();
    final generation = _generation;
    _timer = Timer(
      const Duration(milliseconds: 750),
      () => _refresh(generation, 0),
    );
  }

  /// Submit [attempt] for the current [generation] and defer transient failures twice.
  /// Never start a stopped listener or change the list of approved endpoints.
  Future<void> _refresh(int generation, int attempt) async {
    try {
      final current = session;
      if (current is NetworkSession) {
        final status = await (current as NetworkSession).networkStatus();
        if (generation != _generation || !status.running) return;
      }
      await current.refreshNetwork();
    } on ArchiveException catch (error) {
      if (generation == _generation &&
          attempt < 2 &&
          error.code == 'NETWORK_UNAVAILABLE') {
        _timer = Timer(
          Duration(seconds: 2 << attempt),
          () => _refresh(generation, attempt + 1),
        );
      }
    } on Object {
      // Permanent failures are left to the session owner.
    }
  }

  /// Stop callbacks and discard any pending hint when the account closes.
  void dispose() {
    _cancel();
    _lifecycle.dispose();
    unawaited(_subscription.cancel());
  }
}
