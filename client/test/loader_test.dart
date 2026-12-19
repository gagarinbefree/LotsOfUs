import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/main.dart' as app;
import 'package:material_ui/material_ui.dart';

/// Exercise the production bootstrap from the unpackaged host test runner.
void main() {
  // Use tester to confirm that the SDK runner has no adjacent application DLL.
  // Complete after the English startup error replaces all editable fields.
  testWidgets('Unpackaged runner fails closed without a bundled library', (
    tester,
  ) async {
    await app.main();
    await tester.pumpAndSettle();
    expect(find.text('Nickname preview unavailable'), findsOneWidget);
    expect(find.byType(TextField), findsNothing);
  });
}
