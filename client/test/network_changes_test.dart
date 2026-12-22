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

/// Exercise connectivity signals without an Android system service.
void main() {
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
