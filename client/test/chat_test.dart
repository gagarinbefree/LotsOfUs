import 'package:flutter/services.dart';
import 'package:lotsofus/invitation.dart';
import 'package:mobile_scanner/mobile_scanner.dart';

import 'package:qr_flutter/qr_flutter.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/chat.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Simulate an isolated session with two pages and explicit storage consent.
final class _Chat extends Fake implements MessagingSession {
  /// One disposable public identifier shared by all message fixtures.
  final id = 'ab' * 32;

  /// Track consent before displaying this peer in the address book.
  bool saved = false;

  /// Exercise validation on the first write from a restored account.
  bool restored = true;

  /// Count native writes to detect repeated submission.
  int writes = 0;

  /// Latest record available from the temporary archive.
  int latest = 20;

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
        (
          accountId: id,
          card: 'sample',
          nickname: 'Robin',
          timestamp: 42,
          unread: this is _ReadingChat ? 20 : null,
        ),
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
    return [for (var i = latest; i > latest - limit; i--) _row(i, 'entry $i')];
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

/// Expose aggregate connection activity without any delivery receipts.
final class _MonitoredChat extends _Chat implements NetworkMonitor {
  /// Simulated progress from offline through a comparison to a lost status.
  int phase = 0;

  /// Return the current aggregate sample or fail when the worker is unavailable.
  @override
  Future<NetworkActivity> networkActivity() async {
    if (phase == 4) throw StateError('unavailable');
    return (
      running: phase > 0,
      connected: phase >= 2 ? 1 : 0,
      waiting: phase == 1 ? 1 : 0,
      active: phase == 2 ? 1 : 0,
      lastSuccess: phase == 3 ? '100' : null,
      lastError: null,
      receivedBlocks: '0',
      sentBlocks: '0',
      sentBytes: '0',
      receivedBytes: '0',
      retries: '0',
      peers: <PeerState>[],
    );
  }
}

/// Remember exactly which incoming records were opened.
final class _ReadingChat extends _Chat implements ReadingSession {
  /// Recorded incoming cursors across successful page loads.
  final seen = <String>{};

  /// Acknowledge [cursors] for [account] and complete without a network request.
  @override
  Future<void> markRead(String account, List<String> cursors) async {
    expect(account, id);
    seen.addAll(cursors);
  }
}

/// Simulate a single saved device that retains a private composer.
final class _DraftChat extends _Chat implements DraftSession, SearchSession {
  /// Current local draft for the test contact.
  String stored = '';

  /// Return the saved text for [account].
  @override
  Future<String> draft(String account) async => stored;

  /// Save [text] for [account] and complete without remote activity.
  @override
  Future<void> setDraft(String account, String text) async {
    stored = text;
  }

  /// Return up to [limit] local matches for [query] in [account] before [before].
  @override
  Future<List<ChatMessage>> searchMessages(
    String account,
    String query, {
    String? before,
    int limit = 20,
  }) async {
    if (query == 'first' && before == null) return [_row(0, 'first')];
    return [];
  }
}

/// Provide archive changes only to live-update scenarios.
final class _WatchingChat extends _Chat implements ArchiveSession {
  /// Return a cheap snapshot for the foreground refresh timer.
  @override
  Future<ArchiveSnapshot> archiveStatus() async {
    if (failed) throw const ArchiveException('ARCHIVE_CLOSED');
    return (
      indexed: '$latest',
      rejected: '0',
      incomplete: '0',
      duplicates: '0',
      conflicts: '0',
      chain: 'empty',
      tipNumber: null,
      tipTimestamp: null,
      tipHash: null,
    );
  }
}

/// Provide an offline invitation with one untrusted route for widget checks.
final class _Inviting extends _Chat
    implements InvitationSession, TrustedPeerSession, PrivateInvitationSession {
  /// Count explicit saves through the recipient-bound API.
  int privateSaves = 0;

  /// Return a synthetic code for the intended test [card] only.
  @override
  Future<PrivateCode> createPrivateInvitation(String card) async {
    if (card != 'sample') throw const ArchiveException('INVALID_CARD');
    return (text: 'lots:2:private', accountId: id);
  }

  /// Validate test [text] and return the full issuer ID without persisting it.
  @override
  Future<String> previewPrivateInvitation(String text) async {
    if (text != 'lots:2:private') throw const ArchiveException('INVALID_CARD');
    return id;
  }

  /// Compare [text] with [expectedId] and record the saved ID after confirmation.
  @override
  Future<String> acceptPrivateInvitation(String text, String expectedId) async {
    if (await previewPrivateInvitation(text) != expectedId) {
      throw const ArchiveException('INVALID_CARD');
    }
    privateSaves++;
    saved = true;
    return expectedId;
  }

  /// Only explicitly reviewed endpoints enter this test book.
  List<String> book = ['first address', 'second address'];

  /// Return the current saved addresses without starting a network.
  @override
  Future<List<String>> savedPeers() async => book;

  /// Replace test addresses with [peers] and return the new book.
  @override
  Future<List<String>> setSavedPeers(List<String> peers) async => book = peers;

  /// Simulate a forwarded invitation belonging to another sender.
  bool foreign = false;

  /// Record the routes placed in an invitation.
  List<String> shared = [];

  /// Return a synthetic invitation for [account] below [before] and within [limit].
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async => [_row(1, 'lots:1:sample')];

  /// Return a fixture for [peers] without starting networking.
  @override
  Future<String> createInvitation(List<String> peers) async {
    shared = peers;
    return 'lots:1:sample';
  }

  /// Reject unknown [text] and return the validated public preview.
  @override
  Future<Invitation> previewInvitation(String text) async {
    if (text != 'lots:1:sample') {
      throw const ArchiveException('INVALID_ADDRESS');
    }
    return (
      card: 'sample',
      accountId: foreign ? 'other' : id,
      peers: ['test address'],
    );
  }
}

/// Keep invitation connections separate from saved pins and inject a dial failure.
final class _Quick extends _Inviting implements NetworkSession, NetworkMonitor {
  /// Return a snapshot with one connected peer, a disconnected pin and a private unsaved peer.
  @override
  Future<NetworkActivity> networkActivity() async {
    if (fail) throw const ArchiveException('NETWORK_UNAVAILABLE');
    return (
      running: running,
      connected: 2,
      waiting: 1,
      active: 0,
      lastSuccess: null,
      lastError: null,
      receivedBlocks: '0',
      sentBlocks: '0',
      receivedBytes: '0',
      sentBytes: '0',
      retries: '0',
      peers: [
        (id: 'here', connected: true, pinned: true, routes: ['tcp']),
        (id: 'elsewhere', connected: false, pinned: true, routes: <String>[]),
        (id: 'unlisted', connected: true, pinned: false, routes: ['tcp']),
      ],
    );
  }

  bool running = false;
  bool fail = false;
  final dials = <String>[];

  /// Return the current listener state with a loopback and an example address.
  @override
  Future<NetworkSnapshot> networkStatus() async => (
    running: running,
    addresses: [
      '/ip4/127.0.0.1/tcp/1/p2p/example',
      '/ip4/192.0.2.1/tcp/9000/p2p/example',
    ],
    peers: 0,
  );

  /// Start the default listener with no explicit [listen] and return its status.
  @override
  Future<NetworkSnapshot> startNetwork({String? listen}) async {
    if (listen != null) throw StateError('Unexpected public listener');
    running = true;
    return networkStatus();
  }

  /// Record a single [address] after saving the contact and optionally fail.
  @override
  Future<void> dial(String address) async {
    if (!saved || !running) throw StateError('Missing consent');
    dials.add(address);
    if (fail) throw const ArchiveException('NETWORK_UNAVAILABLE');
  }
}

/// Model reviewed receipt actions and a signed response from the other account.
final class _Receipts extends _MonitoredChat
    implements ReceiptSession, NetworkRefresh {
  int hints = 0;

  /// Count network hints without creating messages.
  @override
  Future<void> refreshNetwork() async {
    hints++;
  }

  final confirmed = <String>[];
  bool requiresNickname = false;

  /// Record a manual [cursor] confirmation after any necessary [nickname] prompt.
  @override
  Future<bool> acknowledge(String cursor, {String? nickname}) async {
    if (requiresNickname && nickname == null) {
      throw const ArchiveException('INVALID_NICKNAME');
    }
    confirmed.add(cursor);
    return true;
  }

  /// Return exactly one acknowledged item from [cursors] for this [account].
  @override
  Future<List<String>> receipts(String account, List<String> cursors) async => [
    if (account == id && cursors.contains('21')) '21',
    if (confirmed.contains('20') && cursors.contains('20')) '20',
  ];
}

/// Model enough older rows to exercise a low-memory event and reloading.
final class _LongHistory extends _Chat {
  int pages = 0;

  /// Return a synthetic [limit] page for [account] below [before] and count reads.
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async {
    pages++;
    final end = before == null ? 100 : int.parse(before) - 1;
    return [for (var i = end; i > end - limit; i--) _row(i, 'row $i')];
  }
}

/// Register widget scenarios for consent, retry, paging and composing.
void main() {
  // Reopen the outbox with tester. Only the original unconfirmed row may appear.
  testWidgets('Outbox rebuilds from retained messages without sending twice', (
    tester,
  ) async {
    final chat = _Receipts()
      ..saved = true
      ..latest = 22
      ..restored = false;
    await _start(tester, chat);
    await _press(tester, 'Robin');
    for (var i = 0; i < 2; i++) {
      await tester.tap(find.byTooltip('Outbox'));
      await tester.pumpAndSettle();
      expect(find.text('entry 22'), findsOneWidget);
      expect(find.text('entry 21'), findsNothing);
      expect(find.text('entry 20'), findsNothing);
      await _press(tester, 'Check connection');
      expect(chat.hints, i + 1);
      expect(chat.writes, 0);
      await _press(tester, 'Older page');
      expect(
        find.text('No outstanding confirmations on this page.'),
        findsOneWidget,
      );
      await tester.pageBack();
      await tester.pumpAndSettle();
    }
  });

  // Use tester to ensure a recovered account never auto-retries a failed receipt.
  testWidgets('A recovered receipt needs a reviewed nickname', (tester) async {
    final chat = _Receipts()
      ..saved = true
      ..requiresNickname = true;
    await _start(tester, chat);
    await _press(tester, 'Robin');
    await _press(tester, 'entry 20');
    await _press(tester, 'Confirm receipt');
    await _press(tester, 'Send confirmation');
    expect(find.text('Enter your nickname before confirming.'), findsOneWidget);
    expect(chat.confirmed, isEmpty);
    await tester.enterText(find.byType(TextField).first, '雪');
    await tester.pump(const Duration(seconds: 5));
    expect(chat.confirmed, isEmpty);
    await tester.pageBack();
    await tester.pumpAndSettle();
  });

  // Use tester to ensure browsing never sends a receipt and deliberate confirmation does.
  testWidgets(
    'Only an explicit action acknowledges an incoming direct message',
    (tester) async {
      final chat = _Receipts()
        ..saved = true
        ..latest = 21;
      await _start(tester, chat);
      await _press(tester, 'Robin');
      expect(chat.confirmed, isEmpty);
      expect(find.textContaining('Recipient acknowledged'), findsOneWidget);
      await _press(tester, 'entry 20');
      await _press(tester, 'Confirm receipt');
      await _press(tester, 'Cancel');
      expect(chat.confirmed, isEmpty);
      await _press(tester, 'entry 20');
      await _press(tester, 'Confirm receipt');
      await _press(tester, 'Send confirmation');
      expect(chat.confirmed, ['20']);
      expect(find.textContaining('Confirmation saved'), findsOneWidget);
      await tester.pageBack();
      await tester.pumpAndSettle();
    },
  );

  // Use tester to release old pages only at the newest position, then reload them.
  testWidgets(
    'Memory pressure respects reading position and keeps paging available',
    (tester) async {
      final chat = _LongHistory()..saved = true;
      await _start(tester, chat);
      await _press(tester, 'Robin');
      await tester.enterText(find.byType(TextField), 'draft');
      final scrollable = find.byType(Scrollable).first;
      await tester.scrollUntilVisible(
        find.text('Load older'),
        320,
        scrollable: scrollable,
      );
      await _press(tester, 'Load older');
      final list = find.byType(ListView).first;
      expect(
        tester.widget<ListView>(list).childrenDelegate.estimatedChildCount,
        41,
      );
      tester.binding.handleMemoryPressure();
      await tester.pumpAndSettle();
      expect(
        tester.widget<ListView>(list).childrenDelegate.estimatedChildCount,
        41,
      );
      tester.state<ScrollableState>(scrollable).position.jumpTo(0);
      await tester.pumpAndSettle();
      tester.binding.handleMemoryPressure();
      await tester.pumpAndSettle();
      expect(
        tester.widget<ListView>(list).childrenDelegate.estimatedChildCount,
        21,
      );
      expect(find.text('draft'), findsOneWidget);
      await tester.scrollUntilVisible(
        find.text('Load older'),
        320,
        scrollable: scrollable,
      );
      await _press(tester, 'Load older');
      expect(chat.pages, 3);
      await tester.pageBack();
      await tester.pumpAndSettle();
    },
  );

  // Use tester to verify the complete account fingerprint without saving or dialing.
  testWidgets('Verify contact uses the expected identity and ignores routes', (
    tester,
  ) async {
    final chat = _Quick()..saved = true;
    String? scan = 'lots:1:sample';
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: ConversationsPage(
          session: chat,
          scanInvitation: (_) async => scan,
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Robin');
    await tester.tap(find.byTooltip('Verify contact'));
    await tester.pumpAndSettle();
    expect(find.text(List.filled(8, 'abababab').join(' ')), findsOneWidget);
    await _press(tester, 'Scan QR code');
    expect(find.text('Account matches'), findsOneWidget);
    chat.foreign = true;
    await _press(tester, 'Scan QR code');
    expect(
      find.text('Different account. Do not trust this code.'),
      findsOneWidget,
    );
    scan = null;
    await _press(tester, 'Scan QR code');
    expect(find.text('Account matches'), findsNothing);
    await tester.enterText(find.byType(TextField).last, 'invalid');
    await tester.pumpAndSettle();
    await _press(tester, 'Compare');
    expect(find.text('Invalid invitation'), findsOneWidget);
    chat.foreign = false;
    await tester.enterText(find.byType(TextField).last, 'lots:1:sample');
    await tester.pumpAndSettle();
    expect(find.text('Invalid invitation'), findsNothing);
    await _press(tester, 'Compare');
    expect(find.text('Account matches'), findsOneWidget);
    expect(chat.dials, isEmpty);
    expect(chat.book, hasLength(2));
    expect(chat.saved, isTrue);
  });

  // Use tester to select one endpoint and verify a single, explicit dial.
  testWidgets('One QR invitation can save and connect without saving routes', (
    tester,
  ) async {
    final chat = _Quick();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: ConversationsPage(
          session: chat,
          scanInvitation: (_) async => 'lots:1:sample',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Add contact');
    await _press(tester, 'Scan QR code');
    expect(chat.running, isFalse);
    await _press(tester, 'Connect once');
    expect(chat.dials, isEmpty);
    await _press(tester, 'Save and connect');
    expect(chat.dials, ['test address']);
    expect(chat.book, hasLength(2));
    expect(find.text('Contact saved. Connection requested.'), findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Create invitation');
    await _press(tester, 'Choose listening address');
    expect(find.textContaining('127.0.0.1'), findsNothing);
    await _press(tester, '/ip4/192.0.2.1/tcp/9000/p2p/example');
    await _press(tester, 'Show QR code');
    expect(chat.shared, ['/ip4/192.0.2.1/tcp/9000/p2p/example']);
  });

  // Use tester to verify a contact is retained even when the network declines a dial.
  testWidgets('A rejected dial still leaves the verified card saved', (
    tester,
  ) async {
    final chat = _Quick()
      ..running = true
      ..fail = true;
    await _start(tester, chat);
    await _press(tester, 'Add contact');
    await tester.enterText(find.byType(TextField), 'lots:1:sample');
    await _press(tester, 'Verify');
    await _press(tester, 'Connect once');
    await _press(tester, 'Save and connect');
    expect(chat.saved, isTrue);
    expect(
      find.text('Contact saved. Could not request a connection.'),
      findsOneWidget,
    );
  });

  // Use tester to confirm quotes preserve a saved draft, survive reopening and send once.
  testWidgets('Reply includes an editable excerpt and preserves the draft', (
    tester,
  ) async {
    final session = _DraftChat()
      ..saved = true
      ..restored = false;
    await _start(tester, session);
    await _press(tester, 'Robin');
    await tester.enterText(find.byType(TextField), 'answer');
    await tester.longPress(find.text('entry 20'));
    await tester.pumpAndSettle();
    await _press(tester, 'Reply');
    const reply = '> Robin: entry 20\n\nanswer';
    expect(find.text(reply), findsOneWidget);
    expect(session.writes, 0);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(session.stored, reply);
    await _press(tester, 'Robin');
    expect(find.text(reply), findsOneWidget);
    await tester.tap(find.byIcon(Icons.send_rounded));
    await tester.pumpAndSettle();
    expect(session.writes, 1);
    expect(session.stored, isEmpty);
    expect(find.text(reply), findsOneWidget);
  });

  // Use tester to protect a nearly full multilingual draft when a quote would overflow.
  testWidgets('A quote cannot invalidate the saved draft', (tester) async {
    await _start(tester, _Chat()..saved = true);
    await _press(tester, 'Robin');
    final draft = '雨' * 340;
    await tester.enterText(find.byType(TextField), draft);
    await tester.tap(find.text('entry 20'));
    await tester.pumpAndSettle();
    await _press(tester, 'Reply');
    expect(find.text(draft), findsOneWidget);
    expect(find.textContaining('Your draft is unchanged'), findsOneWidget);
  });

  // Use tester to allow a clipboard write only for an explicit copy of this message.
  testWidgets('Copy exports only the selected text', (tester) async {
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    final copies = <Object?>[];
    messenger.setMockMethodCallHandler(SystemChannels.platform, (
      request,
    ) async {
      if (request.method == 'Clipboard.setData') copies.add(request.arguments);
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await _start(tester, _Chat()..saved = true);
    await _press(tester, 'Robin');
    await tester.longPress(find.text('entry 20'));
    await tester.pumpAndSettle();
    expect(copies, isEmpty);
    await _press(tester, 'Copy text');
    expect(copies, [
      {'text': 'entry 20'},
    ]);
    expect(find.text('Copied to clipboard'), findsOneWidget);
  });

  // Use tester to separate local listeners from online identities and unverified routes.
  testWidgets('Share available routes without exposing discovered peers', (
    tester,
  ) async {
    const current = '/ip4/192.0.2.1/tcp/9000/p2p/example';
    const connected = '/ip4/192.0.2.2/tcp/9001/p2p/here';
    const other = '/ip4/192.0.2.3/tcp/9001/p2p/elsewhere';
    final session = _Quick()
      ..saved = true
      ..running = true
      ..restored = false
      ..book = [other, connected];
    await _start(tester, session);
    await _press(tester, 'Robin');
    await tester.tap(find.byTooltip('Share peer addresses'));
    await tester.pumpAndSettle();
    expect(find.text('This listener'), findsOneWidget);
    expect(find.text('Peer connected · address untested'), findsOneWidget);
    expect(find.textContaining('unlisted'), findsNothing);
    expect(find.textContaining('127.0.0.1'), findsNothing);
    expect(
      tester.getTopLeft(find.text(connected)).dy,
      lessThan(tester.getTopLeft(find.text(other)).dy),
    );
    await _press(tester, current);
    await _press(tester, 'Insert invitation');
    expect(session.shared, [current]);
    expect(session.book, [other, connected]);
    expect(session.dials, isEmpty);
    expect(session.writes, 0);
  });

  // Use tester to require a choice on each side before any address leaves the device or enters the book.
  testWidgets('Share reviewed addresses and inspect suggestions in chat', (
    tester,
  ) async {
    final session = _Inviting()
      ..saved = true
      ..restored = false;
    await _start(tester, session);
    await _press(tester, 'Robin');
    await tester.tap(find.byTooltip('Share peer addresses'));
    await tester.pumpAndSettle();
    await _press(tester, 'second address');
    await _press(tester, 'Insert invitation');
    expect(session.shared, ['second address']);
    expect(session.writes, 0);
    expect(find.text('lots:1:sample'), findsNWidgets(2));
    await _press(tester, 'Review addresses');
    await _press(tester, 'Cancel');
    expect(session.book, hasLength(2));
    await _press(tester, 'Review addresses');
    await _press(tester, 'test address');
    await _press(tester, 'Save selected');
    expect(session.book, ['first address', 'second address', 'test address']);
    expect(session.writes, 0);
  });

  // Protect existing drafts and reject invitations whose signed owner differs from the author.
  testWidgets('Forwarded cards and existing drafts need manual action', (
    tester,
  ) async {
    final session = _Inviting()
      ..saved = true
      ..foreign = true;
    await _start(tester, session);
    await _press(tester, 'Robin');
    await tester.enterText(find.byType(TextField), 'pending');
    await tester.tap(find.byTooltip('Share peer addresses'));
    await tester.pumpAndSettle();
    expect(find.text('pending'), findsOneWidget);
    expect(session.shared, isEmpty);
    await _press(tester, 'Review addresses');
    expect(find.text('Save selected'), findsNothing);
    expect(session.book, hasLength(2));
  });

  // Use tester to reopen the same draft, find an older entry and confirm clearing after send.
  testWidgets('Saved drafts survive navigation and local search', (
    tester,
  ) async {
    final session = _DraftChat()
      ..saved = true
      ..restored = false;
    await _start(tester, session);
    await _press(tester, 'Robin');
    await tester.enterText(find.byType(TextField), 'example');
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(session.stored, 'example');
    await _press(tester, 'Robin');
    expect(find.text('example'), findsOneWidget);
    await tester.tap(find.byTooltip('Search messages'));
    await tester.pumpAndSettle();
    await tester.enterText(find.byType(TextField), 'first');
    await tester.testTextInput.receiveAction(TextInputAction.search);
    await tester.pumpAndSettle();
    expect(find.text('first'), findsNWidgets(2));
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(find.text('example'), findsOneWidget);
    await tester.tap(find.byIcon(Icons.send_rounded));
    await tester.pumpAndSettle();
    expect(session.stored, isEmpty);
    expect(session.writes, 1);
  });
  // Use tester to open an unread thread and verify the loaded page boundary.
  testWidgets('Unread badges only clear loaded incoming rows', (tester) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final session = _ReadingChat()..saved = true;
    await _start(tester, session);
    expect(find.text('20'), findsOneWidget);
    expect(session.seen, isEmpty);
    await _press(tester, 'Robin');
    expect(session.seen.length, 20);
    expect(session.seen.contains('0'), isFalse);
    await tester.pageBack();
    await tester.pumpAndSettle();
  });
  // Use tester to follow one local write across an outage and a peer comparison.
  testWidgets('A stored message never gains a delivery receipt', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final chat = _MonitoredChat()
      ..saved = true
      ..restored = false;
    await _start(tester, chat);
    await _press(tester, 'Robin');
    expect(find.textContaining('Offline'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'example');
    await tester.tap(find.byIcon(Icons.send_rounded));
    await tester.pumpAndSettle();
    expect(find.textContaining('Saved locally'), findsOneWidget);
    for (final label in [
      'Waiting for peers',
      'Checking history',
      'Connected',
      'Status unavailable',
    ]) {
      chat.phase++;
      await tester.pump(const Duration(seconds: 3));
      await tester.pumpAndSettle();
      expect(find.textContaining(label), findsOneWidget);
      expect(find.textContaining('Delivery is unconfirmed'), findsOneWidget);
      expect(find.textContaining('Delivered'), findsNothing);
    }
    expect(chat.writes, 1);
    await tester.pageBack();
    await tester.pumpAndSettle();
  });
  // Check that the Android QR filter forwards a single v2 code but never unknown versions.
  test('Private invitation QR filter', () {
    const code = Barcode(
      format: BarcodeFormat.qrCode,
      rawValue: 'lots:2:sample',
    );
    expect(
      invitationCandidate(const BarcodeCapture(barcodes: [code])),
      code.rawValue,
    );
    expect(
      invitationCandidate(const BarcodeCapture(barcodes: [code, code])),
      isNull,
    );
    expect(
      invitationCandidate(
        const BarcodeCapture(
          barcodes: [
            Barcode(format: BarcodeFormat.qrCode, rawValue: 'lots:3:sample'),
          ],
        ),
      ),
      isNull,
    );
  });
  // Reject ambiguous frames, empty input, unrelated links and oversized data.
  test('Only a single invitation QR can reach the preview', () {
    const valid = Barcode(
      format: BarcodeFormat.qrCode,
      rawValue: 'lots:1:sample',
    );
    expect(
      invitationCandidate(const BarcodeCapture(barcodes: [valid])),
      'lots:1:sample',
    );
    for (final codes in <List<Barcode>>[
      [],
      [valid, valid],
      [const Barcode(rawValue: 'lots:1:sample')],
      [const Barcode(format: BarcodeFormat.qrCode)],
      [const Barcode(format: BarcodeFormat.qrCode, rawValue: 'other')],
      [Barcode(format: BarcodeFormat.qrCode, rawValue: 'lots:1:${'x' * 1100}')],
    ]) {
      expect(invitationCandidate(BarcodeCapture(barcodes: codes)), isNull);
    }
  });
  // Use tester to check recipient review before sharing and the same consent flow on paste and scan.
  testWidgets('Private invitation review and explicit acceptance', (
    tester,
  ) async {
    final chat = _Inviting();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: ConversationsPage(
          session: chat,
          scanInvitation: (_) async => 'lots:2:private',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Create invitation');
    await _press(tester, 'Private invitation');
    await tester.enterText(find.byType(TextField), 'sample');
    await _press(tester, 'Show QR code');
    expect(find.text('Check recipient'), findsOneWidget);
    expect(find.byType(QrImageView), findsNothing);
    await _press(tester, 'Continue');
    expect(find.byType(QrImageView), findsOneWidget);
    await _press(tester, 'Close');
    await _press(tester, 'Cancel');
    await _press(tester, 'Add contact');
    await tester.enterText(find.byType(TextField), 'lots:2:private');
    await _press(tester, 'Verify');
    expect(find.text('Private invitation'), findsOneWidget);
    expect(find.text('test address'), findsNothing);
    await _press(tester, 'Cancel');
    expect(chat.privateSaves, 0);
    await _press(tester, 'Add contact');
    await _press(tester, 'Scan QR code');
    expect(find.text('Private invitation'), findsOneWidget);
    expect(chat.saved, isFalse);
    await _press(tester, 'Save contact');
    expect(chat.privateSaves, 1);
    expect(chat.saved, isTrue);
  });

  // Use tester to reject an unauthenticated scan without exposing the reason or a save action.
  testWidgets('Private invitation rejects a different recipient', (
    tester,
  ) async {
    final chat = _Inviting();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: ConversationsPage(
          session: chat,
          scanInvitation: (_) async => 'lots:2:other',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Add contact');
    await _press(tester, 'Scan QR code');
    expect(find.text('Invalid invitation.'), findsOneWidget);
    expect(find.text('Save contact'), findsNothing);
    expect(chat.privateSaves, 0);
    expect(chat.saved, isFalse);
  });

  // Exercise private copy cancellation, accessible QR labelling and confirmation with tester.
  testWidgets('Private invitation shares only after review', (tester) async {
    final messenger = tester.binding.defaultBinaryMessenger;
    final copies = <Object?>[];
    messenger.setMockMethodCallHandler(SystemChannels.platform, (
      request,
    ) async {
      if (request.method == 'Clipboard.setData') copies.add(request.arguments);
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await _start(tester, _Inviting());
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Create invitation');
    await _press(tester, 'Private invitation');
    await tester.enterText(find.byType(TextField), 'sample');
    await _press(tester, 'Copy invitation');
    expect(copies, isEmpty);
    await tester.tap(find.text('Cancel').hitTestable());
    await tester.pumpAndSettle();
    expect(copies, isEmpty);
    await _press(tester, 'Show QR code');
    await _press(tester, 'Continue');
    expect(find.text('Private contact invitation'), findsOneWidget);
    expect(
      tester.widget<QrImageView>(find.byType(QrImageView)).semanticsLabel,
      'Private contact invitation',
    );
    expect(find.text('Public contact invitation'), findsNothing);
    await _press(tester, 'Close');
    await _press(tester, 'Copy invitation');
    await _press(tester, 'Continue');
    expect(copies, [
      {'text': 'lots:2:private'},
    ]);
  });

  // A camera cancellation preserves pasted input. A successful scan takes the same consent path.
  testWidgets('QR preview is offline and requires confirmation', (
    tester,
  ) async {
    final chat = _Inviting();
    var calls = 0;
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: ConversationsPage(
          session: chat,
          scanInvitation: (_) async => ++calls == 1 ? null : 'lots:1:sample',
        ),
      ),
    );
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Create invitation');
    await _press(tester, 'Show QR code');
    expect(find.byType(QrImageView), findsOneWidget);
    await _press(tester, 'Close');
    await _press(tester, 'Cancel');
    await _press(tester, 'Add contact');
    await tester.enterText(find.byType(TextField), 'partial input');
    await _press(tester, 'Scan QR code');
    expect(find.text('partial input'), findsOneWidget);
    await _press(tester, 'Scan QR code');
    expect(find.text('test address'), findsOneWidget);
    expect(chat.saved, isFalse);
    await _press(tester, 'Save contact');
    expect(chat.saved, isTrue);
  });
  // Preview an untrusted address separately from explicit contact consent.
  testWidgets('Invite previews never save an endpoint', (tester) async {
    final messenger = tester.binding.defaultBinaryMessenger;
    String? copied;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (
      request,
    ) async {
      if (request.method == 'Clipboard.setData') {
        copied =
            (request.arguments as Map<Object?, Object?>)['text'] as String?;
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    final chat = _Inviting();
    await _start(tester, chat);
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _press(tester, 'Create invitation');
    await _press(tester, 'Copy invitation');
    expect(copied, 'lots:1:sample');
    expect(find.text('Invitation copied.'), findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    await _press(tester, 'Add contact');
    await tester.enterText(find.byType(TextField), 'lots:1:broken');
    await _press(tester, 'Verify');
    expect(find.text('Invalid invitation.'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'lots:1:sample');
    await _press(tester, 'Verify');
    expect(find.text('test address'), findsOneWidget);
    await tester.ensureVisible(find.text('Copy addresses'));
    await _press(tester, 'Copy addresses');
    expect(copied, 'test address');
    expect(chat.saved, isFalse);
    await _press(tester, 'Save contact');
    expect(chat.saved, isTrue);
  });
  // Update visible conversations and the open thread without losing the live draft.
  testWidgets(
    'Incoming archive activity updates both routes without tapping refresh',
    (tester) async {
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      final chat = _WatchingChat();
      await _start(tester, chat);
      expect(find.text('Start a conversation'), findsOneWidget);
      chat.saved = true;
      chat.latest++;
      await tester.pump(const Duration(seconds: 3));
      await tester.pump();
      await tester.pumpAndSettle();
      expect(find.text('Robin'), findsOneWidget);
      await _press(tester, 'Robin');
      await tester.enterText(find.byType(TextField), 'draft');
      chat.failed = true;
      await tester.pump(const Duration(seconds: 3));
      chat.failed = false;
      chat.latest++;
      await tester.pump(const Duration(seconds: 3));
      await tester.pumpAndSettle();
      expect(find.text('entry 22'), findsOneWidget);
      await tester.scrollUntilVisible(
        find.text('Load older'),
        320,
        scrollable: find.byType(Scrollable).first,
      );
      await _press(tester, 'Load older');
      chat.latest++;
      await tester.pump(const Duration(seconds: 3));
      await tester.pumpAndSettle();
      expect(find.text('first'), findsOneWidget);
      expect(find.text('draft'), findsOneWidget);
      await tester.pumpWidget(const SizedBox());
    },
  );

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
