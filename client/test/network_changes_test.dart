import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/network_changes.dart';

/// Count early retries without starting an actual network.
final class _Hints implements NetworkRefresh {
  int calls = 0;

  /// Fail the first retry to simulate an already stopped listener.
  @override
  Future<void> refreshNetwork() async {
    if (++calls == 1) throw StateError('Stopped');
  }
}

/// Model transient queue pressure on an active network without starting one.
final class _Busy extends Fake implements NetworkRefresh, NetworkSession {
  int calls = 0;
  bool running = true;
  Completer<void>? pending;

  /// Return the current listener state, independent of temporary refresh failure.
  @override
  Future<NetworkSnapshot> networkStatus() async =>
      (running: running, addresses: const <String>[], peers: 0);

  /// Delay a busy hint until the test releases it, then report a transient error.
  @override
  Future<void> refreshNetwork() async {
    calls++;
    await pending?.future;
    throw const ArchiveException('NETWORK_UNAVAILABLE');
  }
}

/// Exercise connectivity signals without an Android system service.
void main() {
  // Use tester to count delayed retries after handover and suppress them after stop.
  testWidgets('Bound handover retries and respect a stopped listener', (
    tester,
  ) async {
    final events = StreamController<Object?>.broadcast(sync: true);
    final hints = _Busy();
    final watcher = NetworkChanges(hints, events.stream);
    addTearDown(watcher.dispose);
    addTearDown(events.close);
    events.add(true);
    for (final seconds in [1, 2, 4, 8]) {
      await tester.pump(Duration(seconds: seconds));
    }
    expect(hints.calls, 3);
    events.add(true);
    await tester.pump(const Duration(seconds: 1));
    expect(hints.calls, 4);
    hints.running = false;
    await tester.pump(const Duration(seconds: 4));
    expect(hints.calls, 4);
    events.add(true);
    await tester.pump(const Duration(seconds: 1));
    expect(hints.calls, 4);
  });

  // Use tester to invalidate a slow hint on transport loss and again on logout.
  testWidgets('A lost link and logout discard delayed work', (tester) async {
    final events = StreamController<Object?>.broadcast(sync: true);
    final hints = _Busy()..pending = Completer<void>();
    final watcher = NetworkChanges(hints, events.stream);
    events.add(true);
    await tester.pump(const Duration(seconds: 1));
    events.add(false);
    hints.pending!.complete();
    await tester.pump();
    await tester.pump(const Duration(seconds: 6));
    expect(hints.calls, 1);
    events.add(true);
    await tester.pump(const Duration(seconds: 1));
    watcher.dispose();
    await tester.pump(const Duration(seconds: 6));
    expect(hints.calls, 2);
    await events.close();
  });

  // Use tester to advance the debounce clock and simulate changing transports.
  testWidgets('Coalesce changes and stop observing on logout', (tester) async {
    final events = StreamController<Object?>.broadcast(sync: true);
    final hints = _Hints();
    final watcher = NetworkChanges(hints, events.stream);
    events
      ..add(null)
      ..add(null);
    await tester.pump(const Duration(seconds: 1));
    expect(hints.calls, 1);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump(const Duration(seconds: 1));
    expect(hints.calls, 2);
    events.add(null);
    watcher.dispose();
    await tester.pump(const Duration(seconds: 1));
    expect(events.hasListener, isFalse);
    expect(hints.calls, 2);
    await events.close();
  });
}
