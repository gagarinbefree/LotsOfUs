import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/main.dart';
import 'package:material_ui/material_ui.dart';

/// Simulate the credential API using public data only.
class _Core implements AccountCore, DeviceStorage {
  /// Return a disposable device when the slot has been saved.
  bool saved = false;

  /// Inject storage failures without affecting account recovery.
  bool broken = false;

  /// Count native session releases during navigation.
  int releases = 0;

  /// Allow tests to hold a read until the root is removed.
  Completer<AccountSession?>? pending;

  /// Return a synthetic preview of [input].
  @override
  NicknameResult check(String input) => (name: input, tooLong: false);

  /// Return an enrollment for synthetic [name].
  @override
  Future<Registration?> register(String name) async => _Session(this);

  /// Return a disposable recovered account for synthetic [words].
  @override
  Future<AccountSession?> restore(String words) async => _Session(this);

  /// Read [slot] or throw on access errors without returning a replacement.
  @override
  Future<AccountSession?> resumeDevice(String slot) async {
    if (broken) throw StateError('unavailable');
    if (pending != null) return pending!.future;
    return saved ? _Session(this) : null;
  }
}

/// Test the protected session contract without real credentials.
class _Session implements Registration, DeviceSession {
  /// Observe persistence and disposal through [core].
  _Session(this.core);

  /// The isolated fake storage state.
  final _Core core;

  /// Return a public test ID.
  @override
  String get accountId => 'public-id';

  /// Return the original journal ID across restarts.
  @override
  String get journalId => 'same-journal';

  /// Return synthetic labels in place of recovery words.
  @override
  String? reveal() => List.filled(24, 'test').join(' ');

  /// Return the public test ID after acknowledgement.
  @override
  String? confirm() => accountId;

  /// Record a release of this handle.
  @override
  void dispose() => core.releases++;

  /// Save to [slot] unless storage is unavailable. Return success.
  @override
  Future<bool> rememberDevice(String slot) async {
    if (core.broken) return false;
    return core.saved = true;
  }

  /// Clear [slot] only on success and return the outcome.
  @override
  Future<bool> forgetDevice(String slot) async {
    if (core.broken) return false;
    core.saved = false;
    return true;
  }
}

/// Activate [label] with [tester] and finish when navigation settles.
Future<void> _tap(WidgetTester tester, String label) async {
  final target = find.text(label);
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Exercise consent, startup, error handling and disposal with fake storage.
void main() {
  // Use tester to review an optional route without persisting it in the credential slot.
  testWidgets('Recovery networking needs separate consent', (tester) async {
    final core = _Core();
    await tester.pumpWidget(MainApp(validator: core, storage: core));
    await tester.pumpAndSettle();
    await _tap(tester, 'Restore account');
    await tester.enterText(find.byType(TextField), 'test ' * 24);
    await tester.pumpAndSettle();
    await _tap(tester, 'Restore');
    await _tap(tester, 'Recover history when saved');
    await tester.enterText(find.byType(TextField), 'source');
    await tester.pumpAndSettle();
    await _tap(tester, 'Remember this device');
    expect(find.text('Start history recovery?'), findsOneWidget);
    await _tap(tester, 'Cancel');
    expect(core.saved, isFalse);
    await _tap(tester, 'Remember this device');
    await _tap(tester, 'Save and recover');
    expect(core.saved, isTrue);
  });

  // Use tester to recover, opt in, restart, cancel forgetting and confirm it later.
  testWidgets('Only explicit consent persists a device', (tester) async {
    final core = _Core();
    await tester.pumpWidget(MainApp(validator: core, storage: core));
    await tester.pumpAndSettle();
    await _tap(tester, 'Restore account');
    await tester.enterText(find.byType(TextField), 'test ' * 24);
    await tester.pumpAndSettle();
    await _tap(tester, 'Restore');
    expect(core.saved, isFalse);
    core.broken = true;
    await _tap(tester, 'Remember this device');
    expect(find.textContaining('Could not save'), findsOneWidget);
    core.broken = false;
    await _tap(tester, 'Remember this device');
    expect(core.saved, isTrue);
    expect(find.text('same-journal'), findsOneWidget);
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(MainApp(validator: core, storage: core));
    await tester.pumpAndSettle();
    expect(find.text('same-journal'), findsOneWidget);
    await _tap(tester, 'Forget this device');
    await _tap(tester, 'Cancel');
    expect(core.saved, isTrue);
    core.broken = true;
    await _tap(tester, 'Forget this device');
    await _tap(tester, 'Forget');
    expect(find.textContaining('Could not remove'), findsOneWidget);
    core.broken = false;
    await _tap(tester, 'Forget this device');
    await _tap(tester, 'Forget');
    expect(core.saved, isFalse);
    expect(find.text('Your nickname'), findsOneWidget);
    expect(core.releases, 3);
  });

  // Use tester to ensure an unreadable slot is distinct from a missing one.
  testWidgets('A failed resume supports retry or a temporary session', (
    tester,
  ) async {
    final core = _Core()..broken = true;
    await tester.pumpWidget(MainApp(validator: core, storage: core));
    await tester.pumpAndSettle();
    expect(find.text('Your nickname'), findsNothing);
    await _tap(tester, 'Try again');
    await _tap(tester, 'Continue without saving');
    expect(find.text('Your nickname'), findsOneWidget);
  });

  // Use tester to check a late native result is released without touching the old page.
  testWidgets('Late reads release their device', (tester) async {
    final core = _Core()..pending = Completer<AccountSession?>();
    await tester.pumpWidget(MainApp(validator: core, storage: core));
    await tester.pumpWidget(const SizedBox());
    core.pending!.complete(_Session(core));
    await tester.pumpAndSettle();
    expect(core.releases, 1);
  });
}
