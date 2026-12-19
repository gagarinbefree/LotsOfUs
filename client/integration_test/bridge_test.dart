import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:lotsofus/main.dart' as app;
import 'package:material_ui/material_ui.dart';

/// Register the device smoke test. The test runner receives failures directly.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  // Drive the production loader with tester and finish after a native Unicode round trip.
  testWidgets('Packaged native bridge validates and previews Unicode', (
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
  });
}
