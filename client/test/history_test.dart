import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/history.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Record only deliberate changes without touching the user's archive.
final class _History implements HistorySession {
  /// Default to unrestricted retention.
  String days = 'all';

  /// Simulate a transient failure reading the preference.
  bool failed = true;

  /// Return the current choice unless simulating a storage error.
  @override
  Future<String> historyDays() async {
    if (failed) throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    return days;
  }

  /// Apply [value] to synthetic history and return fixed counts or a validation error.
  @override
  Future<HistoryReport> setHistory(String value) async {
    if (value == '0') throw const ArchiveException('INVALID_PARAMS');
    if (value == '9') throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    days = value;
    return maintainHistory();
  }

  /// Simulate a detached archive on maintenance.
  bool detached = false;

  /// Return synthetic counts for the active period.
  @override
  Future<HistoryReport> maintainHistory() async => detached
      ? throw const ArchiveException('ARCHIVE_CLOSED')
      : (days: days, removed: '2', preserved: '1');
}

/// Use [tester] to select [label] and finish the route transition.
Future<void> _tap(WidgetTester tester, String label) async {
  final target = find.text(label);
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Register the consent and error scenarios for local retention.
void main() {
  // Reload counters on cleanup and detach. Cancel the scheduled check on disposal.
  testWidgets('Maintain an attached archive and reopen its choice', (
    tester,
  ) async {
    final session = _History()
      ..failed = false
      ..days = '7';
    var changes = 0;
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: Scaffold(
          body: HistoryButton(
            session: session,
            onChanged: () async {
              changes++;
            },
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(changes, 1);
    await _tap(tester, 'History settings');
    expect(find.text('7'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(changes, 2);
    session.detached = true;
    await tester.pump(const Duration(minutes: 1));
    expect(changes, 3);
    await tester.pumpWidget(const SizedBox());
  });

  // Check that cancellation and invalid settings leave the previous window untouched.
  testWidgets('Only a confirmed choice limits history', (tester) async {
    final session = _History();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: HistoryPage(session: session),
      ),
    );
    await tester.pumpAndSettle();
    session.failed = false;
    await _tap(tester, 'Try again');
    await _tap(tester, 'Keep all history');
    final field = find.byType(TextField);
    await tester.enterText(field, '30');
    await _tap(tester, 'Apply');
    await _tap(tester, 'Cancel');
    expect(session.days, 'all');
    for (final value in ['0', '9', '30']) {
      await tester.enterText(field, value);
      await _tap(tester, 'Apply');
      await _tap(tester, 'Confirm');
      if (value != '30') expect(session.days, 'all');
    }
    expect(session.days, '30');
    expect(find.textContaining('preserved: 1'), findsOneWidget);
    await _tap(tester, 'Keep all history');
    await _tap(tester, 'Apply');
    expect(session.days, 'all');
  });
}
