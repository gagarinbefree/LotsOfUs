import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/chat.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Simulate an isolated session with two pages and explicit storage consent.
final class _Chat implements MessagingSession {
  /// One disposable public identifier shared by all message fixtures.
  final id = 'ab' * 32;

  /// Track consent before displaying this peer in the address book.
  bool saved = false;

  /// Exercise validation on the first write from a restored account.
  bool restored = true;

  /// Count native writes to detect repeated submission.
  int writes = 0;

  /// Fail local operations without exposing sensitive text.
  bool failed = false;

  /// Return the public sample card.
  @override
  Future<String> contactCard() async => 'cd' * 161;

  /// Verify [card] and return the peer ID after optional [save].
  @override
  Future<String> verifyCard(String card, {bool save = false}) async {
    if (card != 'sample') throw const ArchiveException('INVALID_CARD');
    saved = save;
    return id;
  }

  /// Return a peer summary when saved, or simulate a failed scan.
  @override
  Future<List<ChatPeer>> conversations() async {
    if (failed) throw StateError('sensitive');
    return [
      if (saved)
        (accountId: id, card: 'sample', nickname: 'Robin', timestamp: 42),
    ];
  }

  /// Build a test message at [number] with [text] and return its stable ordering key.
  ChatMessage _row(int number, String text) => (
    journalId: id,
    number: '$number',
    accountId: id,
    nickname: 'Robin',
    timestamp: number,
    outgoing: number > 20,
    text: text,
    cursor: '$number',
  );

  /// Return an older page for [account] below [before] with up to [limit] items.
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async {
    if (failed) throw StateError('sensitive');
    if (before != null) return [_row(0, 'first')];
    return [for (var i = limit; i > 0; i--) _row(i, 'entry $i')];
  }

  /// Return an absent fixture at [journal] and [number].
  @override
  Future<ChatMessage?> readMessage(String journal, String number) async => null;

  /// Check [nickname] when recovered, then return a new local message to [card] with [text].
  @override
  Future<ChatMessage> sendMessage(
    String card,
    String text, {
    String? nickname,
  }) async {
    if (failed) throw const ArchiveException('UNSAFE_JOURNAL');
    if (restored && nickname == null) {
      throw const ArchiveException('INVALID_NICKNAME');
    }
    writes++;
    return _row(21, text);
  }
}

/// Tap the visible [label] using [tester] and finish the route transition.
Future<void> _press(WidgetTester tester, String label) async {
  await tester.tap(find.text(label));
  await tester.pumpAndSettle();
}

/// Open [chat] in a themed host using [tester] and wait for contact loading.
Future<void> _start(WidgetTester tester, _Chat chat) async {
  await tester.pumpWidget(
    MaterialApp(
      localizationsDelegates: const [Strings.delegate],
      home: ConversationsPage(session: chat),
    ),
  );
  await tester.pumpAndSettle();
}

/// Register widget scenarios for consent, retry, paging and composing.
void main() {
  // Exercise deliberate card sharing and confirmation before saving.
  testWidgets('Verify and add a peer, then page and compose', (tester) async {
    final chat = _Chat();
    await _start(tester, chat);
    await tester.tap(find.byTooltip('Refresh'));
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Copy card');
    await _press(tester, 'Add contact');
    await tester.enterText(find.byType(TextField), 'invalid');
    await _press(tester, 'Verify');
    expect(find.text('Invalid contact card.'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'sample');
    await _press(tester, 'Verify');
    expect(chat.saved, isFalse);
    await _press(tester, 'Save contact');
    expect(chat.saved, isTrue);
    await _press(tester, 'Robin');
    await tester.enterText(find.byType(TextField), 'draft');
    await tester.tap(find.byTooltip('Refresh'));
    await tester.pumpAndSettle();
    expect(find.text('draft'), findsOneWidget);
    expect(find.text('entry 20'), findsOneWidget);
    await tester.scrollUntilVisible(
      find.text('Load older'),
      320,
      scrollable: find.byType(Scrollable).first,
    );
    await _press(tester, 'Load older');
    expect(find.text('first'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'draft');
    await tester.tap(find.byTooltip('Send'));
    await tester.pumpAndSettle();
    expect(chat.writes, 0);
    await tester.enterText(find.byType(TextField).first, '雪');
    await tester.tap(find.byTooltip('Send'));
    await tester.pumpAndSettle();
    expect(chat.writes, 1);
    expect(find.text('draft'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(find.text('Robin'), findsOneWidget);
  });
  // Expose fixed errors while preserving a failed draft.
  testWidgets('Retry load and keep unsent drafts', (tester) async {
    final chat = _Chat()
      ..saved = true
      ..failed = true;
    await _start(tester, chat);
    expect(find.textContaining('sensitive'), findsNothing);
    chat.failed = false;
    await _press(tester, 'Try again');
    chat.failed = true;
    await _press(tester, 'Robin');
    chat.failed = false;
    await _press(tester, 'Try again');
    chat.failed = true;
    await tester.enterText(find.byType(TextField), 'unsent');
    await tester.tap(find.byTooltip('Send'));
    await tester.pumpAndSettle();
    expect(find.text('unsent'), findsOneWidget);
    expect(chat.writes, 0);
  });
}
