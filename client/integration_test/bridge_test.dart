import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:lotsofus/main.dart' as app;
import 'package:material_ui/material_ui.dart';

/// Scroll to the public [label] using [tester] and finish once the action settles.
Future<void> _press(WidgetTester tester, String label) async {
  final target = find.text(label);
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Register the device smoke test. The test runner receives failures directly.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  // Drive the production loader with tester and finish after confirming a disposable account.
  testWidgets('Packaged native bridge registers a Unicode account', (
    tester,
  ) async {
    await app.main();
    await tester.pumpAndSettle();
    expect(find.text('Your nickname'), findsOneWidget);
    final field = find.byType(TextField);
    await tester.enterText(field, '😀' * 64);
    await tester.pumpAndSettle();
    expect(find.textContaining('255 bytes'), findsOneWidget);
    await tester.enterText(field, '  雨 Анна  ');
    await tester.pumpAndSettle();
    final button = find.byType(FilledButton);
    await tester.ensureVisible(button);
    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('雨 Анна'), findsOneWidget);
    await _press(tester, 'Create account');
    expect(find.byType(CheckboxListTile), findsNothing);
    // Desktop CI may have no focused window. Exercise both lifecycle states explicitly.
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await _press(tester, 'Show words');
    expect(find.text('24.'), findsNothing);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await _press(tester, 'Show words');
    expect(find.text('24.'), findsOneWidget);
    await _press(tester, 'I saved all 24 words in order');
    await _press(tester, 'Finish setup');
    expect(find.text('24.'), findsNothing);
    expect(find.text('Account created'), findsOneWidget);
    expect(find.text('Public account ID'), findsOneWidget);
    await _press(tester, 'End session');
    await _press(tester, 'Leave');
    expect(find.text('Your nickname'), findsOneWidget);
  });
}
