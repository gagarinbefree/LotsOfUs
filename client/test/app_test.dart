import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/main.dart';
import 'package:material_ui/material_ui.dart';

/// Exercise the localized nickname flow across screen sizes.
void main() {
  // Reject blank input and preserve navigation back to the editor.
  testWidgets('Only a nonblank nickname can open the local preview', (
    tester,
  ) async {
    tester.platformDispatcher.localesTestValue = const [Locale('ru')];
    addTearDown(tester.platformDispatcher.clearLocalesTestValue);
    await tester.pumpWidget(const MainApp());
    await tester.pumpAndSettle();
    expect(find.text('Ваш никнейм'), findsOneWidget);
    expect(find.text('LotsOfUs'), findsOneWidget);
    final field = find.byType(TextField);
    final button = find.byType(FilledButton);
    await tester.enterText(field, '   ');
    await tester.pump();
    expect(tester.widget<FilledButton>(button).onPressed, isNull);
    await tester.enterText(field, '  Анна  ');
    await tester.pump();
    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('Анна'), findsOneWidget);
    await tester.tap(find.byType(BackButton));
    await tester.pumpAndSettle();
    expect(find.byType(TextField), findsOneWidget);
  });

  // Check layout and the UTF-8 limit at a large text scale.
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
    await tester.pumpWidget(const MainApp());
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
