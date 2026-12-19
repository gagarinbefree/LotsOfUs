import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/main.dart';
import 'package:lotsofus/nickname.dart';
import 'package:material_ui/material_ui.dart';

/// Provide a synthetic numbered list that cannot be used to restore any account.
class _Session implements Registration {
  /// Simulate a truncated bridge response when requested.
  bool truncated = false;

  /// Simulate loss of the native handle during confirmation.
  bool broken = false;

  /// Count native releases so a missing or duplicate disposal fails the test.
  int releases = 0;

  /// Count irreversible confirmations.
  int confirmations = 0;

  /// Return numbered placeholders instead of a mnemonic.
  @override
  String reveal() =>
      List.generate(truncated ? 23 : 24, (i) => 'sample${i + 1}').join(' ');

  /// Return a synthetic public identifier and count this confirmation.
  @override
  String confirm() {
    confirmations++;
    if (broken) throw StateError("private diagnostic");
    return 'public-id';
  }

  /// Record a synchronous release for assertions.
  @override
  void dispose() => releases++;
}

/// Control the timing of registration while keeping the widget tests deterministic.
class _Core implements AccountCore {
  /// Complete this request from the test, with a session or a rejection.
  final result = Completer<Registration?>();

  /// Record every nickname submitted for registration.
  final submissions = <String>[];

  /// Return the trimmed synthetic [input] used in this fixture.
  @override
  NicknameResult check(String input) => (name: input.trim(), tooLong: false);

  /// Record [name] and resolve when the test supplies a session or an error.
  @override
  Future<Registration?> register(String name) {
    submissions.add(name);
    return result.future;
  }
}

/// Ask [tester] to bring [label] on screen and complete after the tap is rendered.
Future<void> _tap(WidgetTester tester, String label) async {
  final target = find.text(label);
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Open the warning with [tester] and [core], completing before keys are requested.
Future<void> _preview(WidgetTester tester, _Core core) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(MainApp(validator: core));
  await tester.pumpAndSettle();
  await tester.enterText(find.byType(TextField), '  夏  ');
  await tester.pump();
  await _tap(tester, 'Preview');
  expect(core.submissions, isEmpty);
}

/// Register the UI tests and report assertion failures through Flutter.
void main() {
  // Use tester to confirm that hiding resets consent and finishing removes every word.
  testWidgets('Only an explicit backup confirmation activates the session', (
    tester,
  ) async {
    final session = _Session();
    final core = _Core()..result.complete(session);
    await _preview(tester, core);
    await _tap(tester, 'Create account');
    expect(core.submissions, ['夏']);
    expect(find.text('sample1'), findsNothing);
    await _tap(tester, 'Show words');
    expect(find.text('sample1'), findsOneWidget);
    expect(find.text('sample24'), findsOneWidget);
    final finish = find.widgetWithText(FilledButton, 'Finish setup');
    expect(tester.widget<FilledButton>(finish).onPressed, isNull);
    await _tap(tester, 'I saved all 24 words in order');
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await tester.pumpAndSettle();
    expect(find.text('sample1'), findsNothing);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pumpAndSettle();
    expect(find.text('sample1'), findsNothing);
    await _tap(tester, 'Show words');
    expect(tester.widget<FilledButton>(finish).onPressed, isNull);
    await _tap(tester, 'Hide words');
    await _tap(tester, 'Show words');
    await _tap(tester, 'I saved all 24 words in order');
    await _tap(tester, 'Finish setup');
    expect(session.confirmations, 1);
    expect(find.text('sample1'), findsNothing);
    expect(find.text('Show words'), findsNothing);
    expect(find.text('public-id'), findsOneWidget);
    expect(session.releases, 0);
    await _tap(tester, 'End session');
    await _tap(tester, 'Cancel');
    expect(session.releases, 0);
    await _tap(tester, 'End session');
    await _tap(tester, 'Leave');
    expect(session.releases, 1);
    expect(find.byType(TextField), findsOneWidget);
  });

  // Exercise a narrow screen with tester and finish after discarding a hidden draft.
  testWidgets(
    'Back hides words and requires a deliberate exit at large text scale',
    (tester) async {
      tester.view.physicalSize = const Size(320, 560);
      tester.view.devicePixelRatio = 1;
      tester.platformDispatcher.textScaleFactorTestValue = 2;
      addTearDown(tester.view.reset);
      addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
      final session = _Session();
      await _preview(tester, _Core()..result.complete(session));
      await _tap(tester, 'Create account');
      await _tap(tester, 'Show words');
      expect(find.text('sample24'), findsOneWidget);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      expect(find.text('sample24'), findsNothing);
      await _tap(tester, 'Leave');
      expect(session.releases, 1);
      expect(session.confirmations, 0);
      expect(tester.takeException(), isNull);
    },
  );

  // Drive rapid taps with tester and finish after a rejected request leaves no phrase.
  testWidgets(
    'Repeated taps create one request and failures disclose nothing',
    (tester) async {
      final core = _Core();
      await _preview(tester, core);
      final button = find.text('Create account');
      await tester.ensureVisible(button);
      await tester.tap(button);
      await tester.tap(button);
      await tester.pump();
      expect(core.submissions, ['夏']);
      core.result.completeError(StateError('private diagnostic'));
      await tester.pumpAndSettle();
      expect(find.textContaining('private diagnostic'), findsNothing);
      expect(
        find.text('Could not create an account. Try again.'),
        findsOneWidget,
      );
      expect(find.text('Show words'), findsNothing);
    },
  );

  // Ask tester to show a malformed response and finish without displaying partial words.
  testWidgets('A truncated list cannot be displayed or confirmed', (
    tester,
  ) async {
    final session = _Session()..truncated = true;
    await _preview(tester, _Core()..result.complete(session));
    await _tap(tester, 'Create account');
    await _tap(tester, 'Show words');
    expect(find.text('sample1'), findsNothing);
    expect(find.text('Finish setup'), findsNothing);
    expect(find.textContaining('Could not access'), findsOneWidget);
    expect(session.confirmations, 0);
  });

  // Exercise an invalid handle with tester and finish after both words and diagnostics are hidden.
  testWidgets('A failed confirmation never activates an account', (
    tester,
  ) async {
    final session = _Session()..broken = true;
    await _preview(tester, _Core()..result.complete(session));
    await _tap(tester, 'Create account');
    await _tap(tester, 'Show words');
    await _tap(tester, 'I saved all 24 words in order');
    await _tap(tester, 'Finish setup');
    expect(find.text('sample1'), findsNothing);
    expect(find.textContaining('private diagnostic'), findsNothing);
    expect(find.text('Account created'), findsNothing);
    expect(find.textContaining('Could not access'), findsOneWidget);
  });

  // Remove the page with tester while waiting and finish after the late result is released.
  testWidgets('A result arriving after disposal is immediately released', (
    tester,
  ) async {
    final core = _Core();
    await _preview(tester, core);
    final button = find.text('Create account');
    await tester.ensureVisible(button);
    await tester.tap(button);
    await tester.pumpWidget(const SizedBox.shrink());
    final session = _Session();
    core.result.complete(session);
    await tester.pumpAndSettle();
    expect(session.releases, 1);
  });
}
