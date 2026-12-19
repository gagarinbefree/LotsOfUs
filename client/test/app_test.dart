import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/main.dart';
import 'package:lotsofus/native_core.dart';
import 'package:lotsofus/nickname.dart';
import 'package:material_ui/material_ui.dart';

/// Register tests without arguments. Failures are reported by Flutter's test runner.
void main() {
  late AccountCore validator;

  // Load the actual host library once. The returned future fails on a missing ABI.
  setUpAll(() async {
    final file = Platform.isWindows
        ? 'lotsofus_bridge.dll'
        : 'liblotsofus_bridge.so';
    final path =
        Platform.environment['LOTSOFUS_TEST_LIBRARY'] ??
        File('rust/target/debug/$file').absolute.path;
    final core = await openNativeCore(libraryPath: path);
    if (core == null) throw StateError('Cannot load the Rust bridge');
    validator = core;
  });

  // Exercise the real synchronous call. The test returns after all expectations pass.
  test(
    'Rust checks the UTF-8 limit without translating or normalizing names',
    () {
      for (final name in [
        'Анна',
        'ليلى',
        '小明',
        'みゆき',
        'नमस्ते',
        'e\u0301',
        '👩‍💻',
      ]) {
        expect(validator.check('  $name  '), (name: name, tooLong: false));
      }
      final full = '${'😀' * 63}abc';
      expect(validator.check(full).name, full);
      expect(validator.check('😀' * 64), (name: '', tooLong: true));
    },
  );

  // Complete after exercising the native handle without logging any word or key.
  test('A native session exposes a backup only until confirmation', () async {
    expect(await validator.register('  '), isNull);
    final session = await validator.register('夏');
    if (session == null) fail('No session');
    try {
      expect(session.reveal()?.split(' ').length, 24);
      expect(session.confirm()?.length, 64);
      expect(session.reveal() == null, isTrue);
      expect(session.confirm() == null, isTrue);
    } finally {
      session.dispose();
    }
  });

  // Round-trip a disposable backup through Rust and finish without retaining its session.
  test('Real recovery keeps the account and renews the journal', () async {
    final created = await validator.register('夏');
    if (created == null) fail('No test device');
    final words = created.reveal();
    final journal = created.journalId;
    final id = created.confirm();
    created.dispose();
    if (words == null || id == null) fail('No test backup');
    expect(await validator.restore('abandon ' * 24), isNull);
    final restored = await validator.restore(words);
    if (restored == null) fail('Recovery failed');
    try {
      expect(restored.accountId == id, isTrue);
      expect(restored.journalId != journal, isTrue);
      expect(restored.journalId.length, 64);
    } finally {
      restored.dispose();
    }
  });

  // Open recovery with tester and finish before creating or naming any device.
  testWidgets('Recovery is available without a nickname', (tester) async {
    await tester.pumpWidget(MainApp(validator: validator));
    await tester.pumpAndSettle();
    final restore = find.text('Restore account');
    expect(restore, findsOneWidget);
    await tester.ensureVisible(restore);
    await tester.tap(restore);
    await tester.pumpAndSettle();
    expect(find.text('Recovery phrase'), findsOneWidget);
    expect(find.text('Nickname'), findsNothing);
    expect(
      tester.widget<TextField>(find.byType(TextField)).obscureText,
      isTrue,
    );
  });

  // Use tester to verify that startup failure returns an English, read-only screen.
  testWidgets('A missing core cannot silently allow a preview', (tester) async {
    await tester.pumpWidget(const MainApp(validator: null));
    await tester.pumpAndSettle();
    expect(find.text('Nickname preview unavailable'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
    expect(find.byType(FilledButton), findsNothing);
  });

  // Drive tester through a round trip. The future completes after returning to the editor.
  testWidgets('English preview accepts Unicode on a Russian device', (
    tester,
  ) async {
    tester.platformDispatcher.localesTestValue = const [Locale('ru')];
    addTearDown(tester.platformDispatcher.clearLocalesTestValue);
    await tester.pumpWidget(MainApp(validator: validator));
    await tester.pumpAndSettle();
    expect(find.text('Your nickname'), findsOneWidget);
    expect(find.text('LotsOfUs'), findsOneWidget);
    expect(
      Localizations.localeOf(tester.element(find.byType(Scaffold))),
      const Locale('en'),
    );
    final field = find.byType(TextField);
    final button = find.byType(FilledButton);
    await tester.enterText(field, '   ');
    await tester.pump();
    expect(tester.widget<FilledButton>(button).onPressed, isNull);
    await tester.enterText(field, '😀' * 64);
    await tester.pump();
    expect(find.textContaining('255 bytes'), findsOneWidget);
    await tester.enterText(field, '  Анна  ');
    await tester.pump();
    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('Анна'), findsOneWidget);
    expect(find.text('Create account'), findsOneWidget);
    expect(find.textContaining('Anyone with these words'), findsOneWidget);
    expect(find.text('Show words'), findsNothing);
    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle();
    expect(find.byType(TextField), findsOneWidget);
  });

  // Use tester to increase the text scale. Resolve after checking layout and byte limits.
  testWidgets('Compact dark screen stays usable at large text scale', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(320, 560);
    tester.view.devicePixelRatio = 1;
    final platform = tester.platformDispatcher;
    platform.localesTestValue = const [Locale('en')];
    addTearDown(platform.clearLocalesTestValue);
    platform.platformBrightnessTestValue = Brightness.dark;
    platform.textScaleFactorTestValue = 2;
    addTearDown(tester.view.reset);
    addTearDown(platform.clearPlatformBrightnessTestValue);
    addTearDown(platform.clearTextScaleFactorTestValue);
    await tester.pumpWidget(MainApp(validator: validator));
    await tester.pumpAndSettle();
    expect(
      Theme.of(tester.element(find.byType(Scaffold))).brightness,
      Brightness.dark,
    );
    expect(find.text('Your nickname'), findsOneWidget);
    expect(tester.takeException(), isNull);
    await tester.ensureVisible(find.byType(TextField));
    await tester.enterText(find.byType(TextField), 'Я' * 128);
    await tester.pump();
    expect(
      tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
      isNull,
    );
  });
}
