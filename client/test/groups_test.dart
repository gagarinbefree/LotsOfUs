import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/groups.dart';
import 'package:material_ui/material_ui.dart';

/// Emulate a saved account with two verified contacts and no external side effects.
final class _Session extends Fake implements GroupSession {
  /// Return the current member's synthetic ID.
  @override
  String get accountId => 'c' * 64;

  /// Groups appear in history only after committing at least one message.
  final saved = <ChatGroup>[];
  int sends = 0;
  bool uncertain = false;
  bool restored = false;

  /// Return the local roster list.
  @override
  Future<List<ChatGroup>> groups() async => saved;

  /// Return two contacts and a stranger without a card.
  @override
  Future<List<ChatPeer>> conversations() async => [
    for (final n in ['a', 'b', 'd'])
      (
        accountId: n * 64,
        nickname: n,
        card: n == 'd' ? null : 'card',
        timestamp: null,
        unread: 0,
      ),
  ];

  /// Return the latest example for [group] only after a write and enforce [before] and [limit].
  @override
  Future<List<ChatMessage>> groupMessages(
    ChatGroup group, {
    String? before,
    int limit = 20,
  }) async => [
    if (before == null && limit > 0 && saved.contains(group))
      (
        accountId: 'a' * 64,
        journalId: '0' * 64,
        nickname: 'Alice',
        text: 'demo',
        number: '1',
        cursor: 'x',
        timestamp: 0,
        outgoing: false,
      ),
  ];

  /// Check [text], save [group] with optional [nickname] or simulate uncertain storage.
  /// Return the number of copies written.
  @override
  Future<int> sendGroup(
    ChatGroup group,
    String text, {
    String? nickname,
  }) async {
    sends++;
    if (restored && nickname == null) {
      throw const ArchiveException('INVALID_NICKNAME');
    }
    if (uncertain) throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    if (text.isEmpty) throw const ArchiveException('INVALID_TEXT');
    saved.add(group);
    return 2;
  }
}

/// Simulate encrypted local state and change counters for one established group.
final class _Active extends _Session
    implements
        GroupActivitySession,
        ArchiveSession,
        ReadingSession,
        DraftSession {
  int number = 1;
  int unread = 1;
  String savedDraft = 'draft';
  bool storageError = false;

  /// Return disposable archive counters with a monotonically increasing inventory.
  @override
  Future<ArchiveSnapshot> archiveStatus() async => (
    indexed: '$number',
    rejected: '0',
    incomplete: '0',
    duplicates: '0',
    conflicts: '0',
    chain: 'verified',
    tipNumber: null,
    tipHash: null,
    tipTimestamp: null,
  );

  /// Report the unread counter for the sole synthetic group.
  @override
  Future<List<GroupActivity>> groupActivity() async => [
    (localId: 'room', group: saved.single, unread: unread),
  ];

  /// Return the local text only for [account] matching this room.
  @override
  Future<String> draft(String account) async =>
      account == 'room' ? savedDraft : '';

  /// Retain [text] only for the selected room [account] until the test ends.
  @override
  Future<void> setDraft(String account, String text) async {
    expect(account, 'room');
    if (storageError) throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    savedDraft = text;
  }

  /// Acknowledge only incoming [cursors] from [account] and reset local progress.
  @override
  Future<void> markRead(String account, List<String> cursors) async {
    expect(account, 'a' * 64);
    expect(cursors, ['x']);
    if (storageError) throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    unread = 0;
  }
}

/// Tap the exact [label] using [tester] and await the resulting transition.
Future<void> _tap(WidgetTester tester, String label) async {
  await tester.tap(find.text(label));
  await tester.pumpAndSettle();
}

/// Exercise explicit membership, separate sending and failure handling.
void main() {
  // Use tester to exercise live updates, progress and draft persistence with no network.
  testWidgets('Group activity tracks local reading and restores drafts', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final session = _Active();
    session.saved.add((name: 'Room', members: ['a' * 64, 'b' * 64, 'c' * 64]));
    await tester.pumpWidget(MaterialApp(home: GroupsPage(session: session)));
    await tester.pumpAndSettle();
    expect(find.text('1 unread'), findsOneWidget);
    session.unread = 2;
    session.number++;
    await tester.pump(const Duration(seconds: 3));
    await tester.pumpAndSettle();
    expect(find.text('2 unread'), findsOneWidget);
    await _tap(tester, 'Room');
    expect(session.unread, 0);
    expect(find.text('draft'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'keep');
    session.number++;
    await tester.pump(const Duration(seconds: 3));
    await tester.pumpAndSettle();
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(session.savedDraft, 'keep');
    expect(find.text('2 unread'), findsNothing);
    await _tap(tester, 'Room');
    expect(find.text('keep'), findsOneWidget);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  // Use tester to ensure local storage errors preserve visible text and unread counts.
  testWidgets('Group draft failures remain visible while editing', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final session = _Active()..storageError = true;
    session.saved.add((name: 'Room', members: ['a' * 64, 'b' * 64, 'c' * 64]));
    await tester.pumpWidget(MaterialApp(home: GroupsPage(session: session)));
    await tester.pumpAndSettle();
    await _tap(tester, 'Room');
    expect(find.text('Could not save reading progress.'), findsOneWidget);
    expect(session.unread, 1);
    await tester.enterText(find.byType(TextField), 'keep');
    await tester.pump(const Duration(seconds: 1));
    await tester.pumpAndSettle();
    expect(find.text('Draft storage unavailable.'), findsOneWidget);
    expect(find.text('keep'), findsOneWidget);
    session.storageError = false;
    await tester.enterText(find.byType(TextField), 'ok');
    await tester.pump(const Duration(seconds: 1));
    await tester.pumpAndSettle();
    expect(find.text('Draft storage unavailable.'), findsNothing);
    expect(session.savedDraft, 'ok');
    await tester.pumpWidget(const SizedBox.shrink());
  });

  // Use tester to exercise a recovered group that needs a fresh public nickname.
  testWidgets(
    'Restored group checks recipients and keeps the message until commit',
    (tester) async {
      final session = _Session()..restored = true;
      session.saved.add((
        name: 'Trip',
        members: ['a' * 64, 'b' * 64, 'c' * 64],
      ));
      await tester.pumpWidget(MaterialApp(home: GroupsPage(session: session)));
      await tester.pumpAndSettle();
      await _tap(tester, 'Trip');
      await _tap(tester, 'Members (3)');
      await _tap(tester, 'Close');
      expect(
        tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
        isNull,
      );
      await _tap(tester, 'Members (3)');
      await _tap(tester, 'Confirm recipients');
      await tester.enterText(find.byType(TextField), 'example');
      await _tap(tester, 'Send');
      expect(find.text('example'), findsOneWidget);
      await tester.enterText(find.byType(TextField).first, '雪');
      await _tap(tester, 'Send');
      expect(find.text('example'), findsNothing);
      expect(session.sends, 2);
    },
  );

  // Use tester to create a named group and verify the full sorted roster before sending.
  testWidgets('Only saved contacts may enter a group', (tester) async {
    final session = _Session();
    await tester.pumpWidget(MaterialApp(home: GroupsPage(session: session)));
    await tester.pumpAndSettle();
    await _tap(tester, 'New group');
    expect(find.text('d'), findsNothing);
    await tester.enterText(find.byType(TextField), '旅');
    await _tap(tester, 'a');
    expect(
      tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
      isNull,
    );
    await _tap(tester, 'a');
    await _tap(tester, 'a');
    await _tap(tester, 'b');
    await _tap(tester, 'Review group');
    expect(session.sends, 0);
    await _tap(tester, 'Members (3)');
    expect(find.text('b' * 64), findsOneWidget);
    await _tap(tester, 'Confirm recipients');
    await tester.enterText(find.byType(TextField), 'demo');
    await _tap(tester, 'Send');
    expect(session.saved.single.members, ['a' * 64, 'b' * 64, 'c' * 64]);
    expect(find.text('demo'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    await _tap(tester, '旅');
    expect(find.text('demo'), findsOneWidget);
    expect(
      tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
      isNull,
    );
    await _tap(tester, 'Members (3)');
    await _tap(tester, 'Confirm recipients');
    session.uncertain = true;
    await tester.enterText(find.byType(TextField), 'pending');
    await _tap(tester, 'Send');
    expect(find.text('pending'), findsOneWidget);
    expect(
      tester.widget<FilledButton>(find.byType(FilledButton)).onPressed,
      isNull,
    );
    expect(session.sends, 2);
  });
}
