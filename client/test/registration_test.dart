import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/main.dart';
import 'package:lotsofus/nickname.dart';
import 'package:material_ui/material_ui.dart';

/// Provide a synthetic numbered list that cannot be used to restore any account.
class _Session implements Registration {
  /// Public identifier of the synthetic account.
  @override
  String get accountId => 'public-id';

  /// Public signing key of the synthetic device.
  @override
  String get journalId => 'fresh-journal';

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

  /// Count recovery requests without retaining their input.
  int recoveries = 0;

  /// Accept nonempty synthetic [words] and complete with the test's result.
  @override
  Future<AccountSession?> restore(String words) {
    if (words.isEmpty) throw StateError('Empty request');
    recoveries++;
    return result.future;
  }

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

/// Open recovery with [tester] and [core], completing once the entry form is ready.
Future<void> _openRecovery(WidgetTester tester, _Core core) async {
  tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
  await tester.pumpWidget(MainApp(validator: core));
  await tester.pumpAndSettle();
  await _tap(tester, 'Restore account');
}

/// Return an invalid synthetic list of [count] labels for UI tests.
String _labels(int count) => List.generate(count, (i) => 'label$i').join(' ');

/// Register the UI tests and report assertion failures through Flutter.
void main() {
  // Drive tester through the private editor and finish after discarding the restored device.
  testWidgets(
    'Only a complete phrase enables recovery and leaving releases the device',
    (tester) async {
      final session = _Session();
      final core = _Core()..result.complete(session);
      await _openRecovery(tester, core);
      final field = find.byType(TextField);
      final input = tester.widget<TextField>(field);
      expect(input.enableSuggestions, isFalse);
      expect(input.enableIMEPersonalizedLearning, isFalse);
      expect(input.autocorrect, isFalse);
      final button = find.widgetWithText(FilledButton, 'Restore');
      for (final count in [0, 23, 25]) {
        await tester.enterText(field, _labels(count));
        await tester.pump();
        expect(tester.widget<FilledButton>(button).onPressed, isNull);
      }
      await tester.enterText(field, '  ${_labels(24)}  ');
      await tester.pump();
      await tester.tap(find.byTooltip('Show words'));
      await tester.pump();
      expect(tester.widget<TextField>(field).obscureText, isFalse);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
      await tester.pump();
      expect(input.controller!.text.isEmpty, isTrue);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      await tester.pumpAndSettle();
      expect(tester.widget<TextField>(field).obscureText, isTrue);
      await tester.enterText(field, _labels(24));
      await tester.pump();
      await _tap(tester, 'Restore');
      expect(core.recoveries, 1);
      expect(core.submissions, isEmpty);
      expect(find.text('Account restored'), findsOneWidget);
      expect(find.text('public-id'), findsOneWidget);
      expect(find.text('fresh-journal'), findsOneWidget);
      expect(find.byType(TextField), findsNothing);
      expect(find.text('Show words'), findsNothing);
      await tester.binding.handlePopRoute();
      await tester.pumpAndSettle();
      await _tap(tester, 'Cancel');
      expect(session.releases, 0);
      await _tap(tester, 'End session');
      await _tap(tester, 'Leave');
      expect(session.releases, 1);
    },
  );

  // Exercise duplicate submissions and rejection with tester, finishing with a clear, masked input.
  testWidgets(
    'Recovery failure is private and never falls back to registration',
    (tester) async {
      final core = _Core();
      await _openRecovery(tester, core);
      final field = find.byType(TextField);
      await tester.enterText(field, _labels(24));
      await tester.pump();
      final button = find.text('Restore');
      await tester.ensureVisible(button);
      await tester.tap(button);
      await tester.tap(button);
      await tester.pump();
      expect(core.recoveries, 1);
      expect(tester.widget<TextField>(field).controller!.text.isEmpty, isTrue);
      core.result.completeError(StateError('private diagnostic'));
      await tester.pumpAndSettle();
      expect(find.textContaining('private diagnostic'), findsNothing);
      expect(find.textContaining('Could not restore'), findsOneWidget);
      expect(find.text('Account restored'), findsNothing);
      expect(core.submissions, isEmpty);
    },
  );

  // Use tester to close the route during recovery and complete after disposing the delayed result.
  testWidgets('An abandoned recovery cannot leave a live device', (
    tester,
  ) async {
    final session = _Session();
    final core = _Core();
    await _openRecovery(tester, core);
    await tester.enterText(find.byType(TextField), _labels(24));
    await tester.pump();
    final button = find.text('Restore');
    await tester.ensureVisible(button);
    await tester.tap(button);
    await tester.pumpWidget(const SizedBox.shrink());
    core.result.complete(session);
    await tester.pumpAndSettle();
    expect(session.releases, 1);
  });

  // Use tester to check scrolling on small displays and finish on an invalid phrase error.
  testWidgets('Recovery supports a narrow screen and large text', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(320, 560);
    tester.view.devicePixelRatio = 1;
    tester.platformDispatcher.textScaleFactorTestValue = 2;
    addTearDown(tester.view.reset);
    addTearDown(tester.platformDispatcher.clearTextScaleFactorTestValue);
    await _openRecovery(tester, _Core()..result.complete(null));
    await tester.enterText(find.byType(TextField), _labels(24));
    await tester.pump();
    await _tap(tester, 'Restore');
    expect(find.textContaining('Could not restore'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  // Use tester to correct a name before creating keys and follow the setup steps.
  testWidgets('Setup allows a correction before a single registration', (
    tester,
  ) async {
    final core = _Core()..result.complete(_Session());
    await _preview(tester, core);
    expect(find.text('1 of 3 • Review'), findsOneWidget);
    await _tap(tester, 'Edit nickname');
    expect(
      tester.widget<EditableText>(find.byType(EditableText)).controller.text,
      '  夏  ',
    );
    expect(core.submissions, isEmpty);
    await tester.enterText(find.byType(TextField), '  Ева  ');
    await tester.pump();
    await _tap(tester, 'Preview');
    await _tap(tester, 'Create account');
    expect(core.submissions, ['Ева']);
    expect(find.text('2 of 3 • Back up'), findsOneWidget);
    expect(find.text('Edit nickname'), findsNothing);
    await _tap(tester, 'Show words');
    await _tap(tester, 'I saved all 24 words in order');
    await _tap(tester, 'Finish setup');
    expect(find.text('3 of 3 • Ready'), findsOneWidget);
    expect(find.text('sample1'), findsNothing);
  });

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
