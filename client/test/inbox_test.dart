import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/chat.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Supply only the classified snapshot. A raw fallback would fail the test.
class _Inbox extends Fake implements MessagingSession, InboxSession {
  final id = 'ab' * 32;

  /// Return one unread request without a card and no ordinary chats.
  @override
  Future<InboxSnapshot> inbox() async => (
    chats: <ChatPeer>[],
    requests: <ChatPeer>[
      (accountId: id, card: null, nickname: 'Robin', timestamp: 45, unread: 1),
    ],
    actions: <String>[],
    rules: <InboxRule>[],
  );
}

/// Start the chat destination for [session] with [tester] and await the first snapshot.
Future<void> _open(WidgetTester tester, _Inbox session) async {
  await tester.pumpWidget(
    MaterialApp(
      localizationsDelegates: const [Strings.delegate],
      home: ConversationsPage(
        session: session,
        view: PeerView.chats,
        onFilter: (_) {},
        onNewChat: () {},
      ),
    ),
  );
  await tester.pumpAndSettle();
}

/// Activate the visible [label] with [tester] and wait for pending navigation.
Future<void> _press(WidgetTester tester, String label) async {
  final item = find.text(label);
  await tester.ensureVisible(item);
  await tester.tap(item);
  await tester.pumpAndSettle();
}

/// Register isolated request and consent scenarios.
void main() {
  // Check that tester sees no unknown sender until opening the dedicated destination.
  testWidgets('Inbox requests are separate from chats', (tester) async {
    final session = _Inbox();
    await _open(tester, session);
    expect(find.text('Robin'), findsNothing);
    await _press(tester, 'Requests (1)');
    expect(find.text('Robin'), findsOneWidget);
    expect(find.text(session.id), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(find.text('Robin'), findsNothing);
  });
}
