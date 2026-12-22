import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/foreground_timer.dart';

/// Exercise physical timer cancellation across app visibility changes.
void main() {
  // Use tester to advance the fake clock and dispatch lifecycle transitions.
  testWidgets('Foreground timers sleep, restart once and stay cancelled', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    var count = 0;
    const second = Duration(seconds: 1);
    final timer = ForegroundTimer(second, (_) => count++);
    await tester.pump(second);
    expect(count, 1);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump(const Duration(seconds: 60));
    expect(count, 1);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump(second);
    expect(count, 2);
    timer.cancel();
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump(second);
    expect(count, 2);
  });
}
