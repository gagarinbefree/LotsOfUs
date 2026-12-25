import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/app_lock.dart';
import 'package:material_ui/material_ui.dart';

/// Simulate OS authentication and a nonsecret preference with no device interaction.
class _Auth implements LockPort {
  bool enabled = true;
  bool allow = false;
  bool broken = false;
  VoidCallback? beforeResult;
  int checks = 0;

  /// Return the stored choice or fail without exposing a sensitive value.
  @override
  Future<bool> read() async {
    if (broken) throw StateError('unavailable');
    return enabled;
  }

  /// Persist [value] only when the simulated store is available.
  @override
  Future<void> write(bool value) async {
    if (broken) throw StateError('unavailable');
    enabled = value;
  }

  /// Return the next local challenge result and count requests.
  @override
  Future<bool> authenticate() async {
    checks++;
    beforeResult?.call();
    return allow;
  }
}

/// Attach a guarded fake account for [auth] using [tester]. Complete after preference lookup.
Future<void> _open(WidgetTester tester, _Auth auth) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(
    MaterialApp(
      builder: (_, navigator) => AppLock(port: auth, child: navigator!),
      home: const Scaffold(
        body: Column(children: [Text('Device contents'), LockControls()]),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// Select [label] using [tester]. Wait for all asynchronous updates.
Future<void> _tap(WidgetTester tester, String label) async {
  await tester.tap(find.text(label));
  await tester.pumpAndSettle();
}

/// Verify cold launch, cancellation, resuming, local toggles and failed preference reads.
void main() {
  // Ensure tester cannot reach account contents before a successful challenge.
  testWidgets('Cold start and pause require authentication', (tester) async {
    final auth = _Auth();
    await _open(tester, auth);
    expect(find.text('Device contents', skipOffstage: false), findsNothing);
    await _tap(tester, 'Unlock');
    expect(find.text('Device contents'), findsNothing);
    auth.allow = true;
    await _tap(tester, 'Unlock');
    expect(find.text('Device contents'), findsOneWidget);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pumpAndSettle();
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(find.text('Device contents'), findsNothing);
    await _tap(tester, 'Unlock');
    await _tap(tester, 'Lock now');
    expect(find.text('Device contents'), findsNothing);
    await _tap(tester, 'Unlock');
    expect(auth.checks, 4);
  });

  // Deliver an otherwise valid result to tester after hiding the app.
  testWidgets('Background verification cannot reveal the account', (
    tester,
  ) async {
    final auth = _Auth()..allow = true;
    await _open(tester, auth);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    await _tap(tester, 'Unlock');
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(find.text('Device contents', skipOffstage: false), findsNothing);
    expect(find.text('Unlock'), findsOneWidget);
  });

  // Deliver success to tester while the OS dialog still owns focus.
  testWidgets('PIN result waits for focus before enabling and unlocking', (
    tester,
  ) async {
    final auth = _Auth()
      ..enabled = false
      ..allow = true
      ..beforeResult = () => tester.binding.handleAppLifecycleStateChanged(
        AppLifecycleState.inactive,
      );
    await _open(tester, auth);
    await tester.tap(find.text('App lock'));
    await tester.pump();
    expect(auth.enabled, isFalse);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(auth.enabled, isTrue);
    await _tap(tester, 'Lock now');
    await tester.tap(find.text('Unlock'));
    await tester.pump();
    expect(find.text('Device contents'), findsNothing);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(find.text('Device contents'), findsOneWidget);
    expect(auth.checks, 2);
  });

  // Exercise expiry and background cancellation using tester lifecycle events.
  testWidgets('Late focus or a hidden app invalidates the PIN result', (
    tester,
  ) async {
    final auth = _Auth()
      ..allow = true
      ..beforeResult = () => tester.binding.handleAppLifecycleStateChanged(
        AppLifecycleState.inactive,
      );
    await _open(tester, auth);
    for (final hide in [true, false]) {
      await tester.tap(find.text('Unlock'));
      await tester.pump();
      if (hide) {
        tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
      } else {
        await tester.pump(const Duration(seconds: 5));
      }
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pumpAndSettle();
      expect(find.text('Device contents', skipOffstage: false), findsNothing);
      expect(find.text('Unlock'), findsOneWidget);
    }
    expect(auth.checks, 2);
  });

  // Exercise explicit opt-in and rejected changes with tester.
  testWidgets('Changing the app lock requires fresh consent', (tester) async {
    final auth = _Auth()..enabled = false;
    await _open(tester, auth);
    await _tap(tester, 'App lock');
    expect(auth.enabled, isFalse);
    auth.allow = true;
    await _tap(tester, 'App lock');
    expect(auth.enabled, isTrue);
    auth.allow = false;
    await _tap(tester, 'App lock');
    expect(auth.enabled, isTrue);
    auth.allow = true;
    await _tap(tester, 'App lock');
    expect(auth.enabled, isFalse);
    expect(find.text('Lock now'), findsNothing);
  });

  // Use tester to confirm that an unreadable preference never defaults to unlocked.
  testWidgets('Storage failure keeps the navigator hidden', (tester) async {
    final auth = _Auth()..broken = true;
    await _open(tester, auth);
    expect(find.text('Device contents', skipOffstage: false), findsNothing);
    auth.broken = false;
    await _tap(tester, 'Retry');
    expect(find.text('Unlock'), findsOneWidget);
    expect(auth.checks, 0);
  });
}
