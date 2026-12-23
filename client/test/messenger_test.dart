import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/design_system/theme.dart';
import 'package:lotsofus/device.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Serve one synthetic saved account with three distinct conversation states.
final class _Account extends Fake
    implements DeviceStorage, ArchiveSession, MessagingSession {
  int opens = 0;
  bool locked = false;
  bool populated = true;

  /// Resolve the disposable [slot] to the same session.
  @override
  Future<AccountSession?> resumeDevice(String slot) async => this;

  /// Return the public test account reference.
  @override
  String get accountId => 'de' * 32;

  /// Return a separate journal reference.
  @override
  String get journalId => 'ff' * 32;

  /// Release the synthetic handle without touching persistent state.
  @override
  void dispose() {}

  /// Attach the test archive at [root] and return its counters unless locked.
  @override
  Future<ArchiveSnapshot> openArchive(String root) async {
    opens++;
    if (locked) throw const ArchiveException('ARCHIVE_BUSY');
    return archiveStatus();
  }

  /// Return a verified archive with two recent records.
  @override
  Future<ArchiveSnapshot> archiveStatus() async => (
    indexed: '2',
    rejected: '0',
    incomplete: '0',
    duplicates: '0',
    conflicts: '0',
    chain: 'empty',
    tipNumber: null,
    tipHash: null,
    tipTimestamp: null,
  );

  /// Return saved, unsaved and inactive peers using unchanged Unicode names.
  @override
  Future<List<ChatPeer>> conversations() async => populated
      ? [
          (
            accountId: 'aa' * 32,
            card: 'a',
            nickname: 'Robin',
            timestamp: 90,
            unread: 2,
          ),
          (
            accountId: 'bb' * 32,
            card: null,
            nickname: '雪花',
            timestamp: 60,
            unread: null,
          ),
          (
            accountId: 'cc' * 32,
            card: 'c',
            nickname: null,
            timestamp: null,
            unread: null,
          ),
        ]
      : [];
}

/// Render [session] with [tester] at [width] in [brightness] and [scale].
/// Complete after opening the archive and settling all route animations.
Future<void> _open(
  WidgetTester tester,
  _Account session,
  double width,
  Brightness brightness,
  double scale,
) async {
  await tester.binding.setSurfaceSize(Size(width, 680));
  addTearDown(() => tester.binding.setSurfaceSize(null));
  await tester.pumpWidget(
    MaterialApp(
      theme: appTheme(brightness),
      localizationsDelegates: const [Strings.delegate],
      home: MediaQuery(
        data: MediaQueryData(
          size: Size(width, 680),
          textScaler: TextScaler.linear(scale),
        ),
        child: DeviceHome(
          storage: session,
          slot: 'demo',
          archiveRoot: 'sample',
          onboarding: (_) => const SizedBox(),
        ),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// Select [item] with [tester] and finish the tab transition.
Future<void> _tap(WidgetTester tester, Finder item) async {
  await tester.ensureVisible(item);
  await tester.tap(item);
  await tester.pumpAndSettle();
}

/// Check responsive navigation and local filtering without reopening an archive.
void main() {
  // Use tester to filter local history and retain the selection across tab changes.
  testWidgets('Unread and unsaved filters compose with search on a phone', (
    tester,
  ) async {
    final account = _Account();
    await _open(tester, account, 340, Brightness.light, 1.4);
    await _tap(tester, find.text('Unread (1)'));
    expect(find.text('Robin'), findsOneWidget);
    expect(find.text('雪花'), findsNothing);
    expect(find.byType(Badge), findsOneWidget);
    await _tap(tester, find.text('Contacts'));
    await _tap(tester, find.text('Chats'));
    expect(find.text('雪花'), findsNothing);
    await _tap(tester, find.byTooltip('Search'));
    await tester.enterText(find.byType(TextField), '雪');
    await tester.pumpAndSettle();
    expect(find.text('No matches'), findsOneWidget);
    await _tap(tester, find.text('Unsaved'));
    expect(find.text('雪花'), findsOneWidget);
    await _tap(tester, find.byTooltip('Close search'));
    expect(find.text('Robin'), findsNothing);
    await _tap(tester, find.text('All'));
    expect(find.byType(ListTile), findsNWidgets(2));
    expect(account.opens, 1);
  });

  // Use tester to switch tabs without losing the two local search editors.
  testWidgets('Each tab keeps its own search until explicitly closed', (
    tester,
  ) async {
    final account = _Account();
    await _open(tester, account, 1120, Brightness.dark, 1);
    await _tap(tester, find.byTooltip('Search'));
    await tester.enterText(find.byType(TextField), '雪');
    await tester.pumpAndSettle();
    await _tap(tester, find.text('Contacts'));
    await _tap(tester, find.byTooltip('Search'));
    await tester.enterText(find.byType(TextField), 'cccc');
    await tester.pumpAndSettle();
    await _tap(tester, find.text('Chats'));
    expect(
      tester.widget<TextField>(find.byType(TextField)).controller?.text,
      '雪',
    );
    expect(find.text('Robin'), findsNothing);
    await _tap(tester, find.byTooltip('Close search'));
    await _tap(tester, find.text('Contacts'));
    expect(
      tester.widget<TextField>(find.byType(TextField)).controller?.text,
      'cccc',
    );
    await _tap(tester, find.text('Chats'));
    expect(find.byType(TextField), findsNothing);
    expect(account.opens, 1);
  });

  // Drive the same navigation model from tester with desktop keyboard shortcuts.
  testWidgets('Control shortcuts switch between three destinations', (
    tester,
  ) async {
    final account = _Account();
    await _open(tester, account, 1120, Brightness.light, 1);
    await tester.sendKeyDownEvent(LogicalKeyboardKey.controlLeft);
    try {
      for (final key in [
        LogicalKeyboardKey.digit2,
        LogicalKeyboardKey.digit3,
        LogicalKeyboardKey.digit1,
      ]) {
        await tester.sendKeyEvent(key);
        await tester.pumpAndSettle();
        if (key == LogicalKeyboardKey.digit2) {
          expect(find.textContaining('cccccccc'), findsOneWidget);
        }
        if (key == LogicalKeyboardKey.digit3) {
          expect(find.text('Saved device'), findsOneWidget);
        }
        if (key == LogicalKeyboardKey.digit1) {
          expect(find.text('雪花'), findsOneWidget);
        }
      }
    } finally {
      await tester.sendKeyUpEvent(LogicalKeyboardKey.controlLeft);
    }
    expect(account.opens, 1);
  });

  // Exercise the wide desktop with tester while an empty filter remains reversible.
  testWidgets('Empty unread filter remains accessible on the rail', (
    tester,
  ) async {
    await _open(
      tester,
      _Account()..populated = false,
      1120,
      Brightness.dark,
      1.0,
    );
    await _tap(tester, find.text('Unread (0)'));
    expect(find.text('All caught up'), findsOneWidget);
    await _tap(tester, find.text('Unsaved'));
    expect(find.text('No unsaved chats'), findsOneWidget);
    await _tap(tester, find.text('All'));
    expect(find.text('Start a conversation'), findsOneWidget);
  });

  // Exercise a narrow device with tester, including search and a saved card without history.
  testWidgets('Chats and contacts are distinct on a phone', (tester) async {
    final session = _Account();
    await _open(tester, session, 340, Brightness.light, 1.4);
    expect(find.byType(NavigationBar), findsOneWidget);
    expect(find.text('Robin'), findsOneWidget);
    expect(find.text('雪花'), findsOneWidget);
    expect(find.textContaining('cccccccc'), findsNothing);
    await _tap(tester, find.byTooltip('Search'));
    final field = find.byType(TextField);
    await tester.enterText(field, '雪');
    await tester.pumpAndSettle();
    expect(find.text('Robin'), findsNothing);
    expect(find.byType(ListTile), findsOneWidget);
    await tester.enterText(field, 'missing');
    await tester.pumpAndSettle();
    expect(find.text('No matches'), findsOneWidget);
    await tester.enterText(field, '  ROBIN ');
    await tester.pumpAndSettle();
    expect(find.text('Robin'), findsOneWidget);
    await _tap(tester, find.byTooltip('Close search'));
    expect(find.text('雪花'), findsOneWidget);
    await _tap(tester, find.text('Contacts'));
    expect(find.text('雪花'), findsNothing);
    expect(find.textContaining('cccccccc'), findsOneWidget);
    await _tap(tester, find.byTooltip('Search'));
    await tester.enterText(find.byType(TextField), 'cccc');
    await tester.pumpAndSettle();
    expect(find.text('Robin'), findsNothing);
    expect(find.textContaining('cccccccc'), findsOneWidget);
    await _tap(tester, find.text('Settings'));
    expect(find.text('Local archive'), findsOneWidget);
    await _tap(tester, find.text('Chats'));
    expect(find.text('雪花'), findsOneWidget);
    expect(session.opens, 1);
  });

  // Exercise a failed initial scan with tester and switch views in dark mode.
  testWidgets('Wide layout recovers after a locked archive', (tester) async {
    final session = _Account()
      ..locked = true
      ..populated = false;
    await _open(tester, session, 1120, Brightness.dark, 1);
    expect(find.textContaining('another process'), findsOneWidget);
    expect(find.byType(NavigationRail), findsNothing);
    session.locked = false;
    await _tap(tester, find.text('Try again'));
    expect(find.byType(NavigationRail), findsOneWidget);
    expect(find.text('Start a conversation'), findsOneWidget);
    await _tap(tester, find.text('New chat'));
    expect(find.text('No saved contacts'), findsOneWidget);
    expect(find.text('Add contact'), findsOneWidget);
    await _tap(tester, find.text('Settings'));
    expect(find.text('Saved device'), findsOneWidget);
    await _tap(tester, find.text('Chats'));
    expect(session.opens, 2);
  });
}
