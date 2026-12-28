import 'dart:ui' show AppLifecycleState;

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/background.dart';
import 'package:lotsofus/client_api.dart';

/// Offer only requests through the inbox while the historical API still contains a row.
final class _Requests extends _Inbox implements InboxSession {
  /// Return raw rows in the silent request list for this test session.
  @override
  Future<InboxSnapshot> inbox() async => (
    chats: <ChatPeer>[],
    requests: await conversations(),
    actions: <String>[],
    rules: <InboxRule>[],
  );
}

/// Exercise background polling with the same archive and message ports as the app.
final class _Inbox extends Fake
    implements
        MessagingSession,
        ArchiveSession,
        NetworkSession,
        GroupActivitySession {
  int groupUnread = 0;

  /// Return group counters only, independent of the direct conversation.
  @override
  Future<List<GroupActivity>> groupActivity() async => [
    (
      localId: 'group',
      group: (name: 'private', members: const <String>[]),
      unread: groupUnread,
    ),
  ];
  int number = 1;
  bool running = true;
  bool closed = false;
  bool outgoing = false;

  /// Optional native count allows testing arrivals hidden by newer local sends.
  int? unread;
  int reads = 0;

  /// Return a synthetic connection snapshot, rejecting a detached account.
  @override
  Future<NetworkSnapshot> networkStatus() async {
    if (closed) throw const ArchiveException('ARCHIVE_CLOSED');
    return (running: running, addresses: <String>[], peers: 1);
  }

  /// Return only public counters for the current synthetic activity.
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

  /// Return one active contact and one without messages.
  @override
  Future<List<ChatPeer>> conversations() async => [
    (
      accountId: 'contact',
      card: null,
      nickname: null,
      timestamp: number,
      unread: unread,
    ),
    (
      accountId: 'empty',
      card: null,
      nickname: null,
      timestamp: null,
      unread: null,
    ),
  ];

  /// Return one synthetic row for [account], requiring [limit] one and no [before] cursor.
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async {
    reads++;
    if (before != null || limit != 1) throw StateError('pagination');
    return [
      (
        accountId: account,
        journalId: 'test',
        nickname: 'test',
        text: 'fixture',
        timestamp: number,
        number: '$number',
        cursor: '$number',
        outgoing: outgoing,
      ),
    ];
  }
}

/// Exercise permission changes, cancellation and synthetic application lifecycle.
void main() {
  // Use tester to prove requests do not cause generic Android alerts or body reads.
  testWidgets('Inbox requests stay silent', (tester) async {
    const channel = MethodChannel('org.lotsofus/sync');
    final messenger = tester.binding.defaultBinaryMessenger;
    final calls = <String>[];
    messenger.setMockMethodCallHandler(channel, (request) async {
      calls.add(request.method);
      return true;
    });
    final inbox = _Requests()..unread = 0;
    final sync = BackgroundSync(inbox, inbox, inbox);
    addTearDown(() {
      sync.dispose();
      messenger.setMockMethodCallHandler(channel, null);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    });
    expect(await sync.start(), isTrue);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump();
    inbox.number++;
    inbox.unread = 2;
    await tester.pump(const Duration(seconds: 5));
    expect(calls, isNot(contains('alert')));
    expect(inbox.reads, 0);
  });

  // Use tester to deliver two incoming records behind a local tip and verify a single generic alert.
  testWidgets('Unread growth behind a local tip alerts without reading bodies', (
    tester,
  ) async {
    const channel = MethodChannel('org.lotsofus/sync');
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    final calls = <String>[];
    final payloads = <Object?>[];
    messenger.setMockMethodCallHandler(channel, (request) async {
      payloads.add(request.arguments);
      calls.add(request.method);
      return true;
    });
    final inbox = _Inbox()
      ..unread = 2
      ..outgoing = true;
    final sync = BackgroundSync(inbox, inbox, inbox);
    addTearDown(() {
      sync.dispose();
      messenger.setMockMethodCallHandler(channel, null);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    });
    expect(await sync.start(), isTrue);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump();
    expect(tester.binding.lifecycleState, AppLifecycleState.paused);
    inbox.number += 3;
    inbox.unread = 4;
    await tester.pump(const Duration(seconds: 5));
    expect(
      calls.where((m) => m == 'alert'),
      hasLength(1),
      reason:
          '$calls running=${sync.enabled} state=${tester.binding.lifecycleState} reads=${inbox.reads}',
    );
    inbox.number++;
    inbox.unread = 1;
    await tester.pump(const Duration(seconds: 5));
    expect(
      calls.where((m) => m == 'alert'),
      hasLength(1),
      reason:
          '$calls running=${sync.enabled} state=${tester.binding.lifecycleState} reads=${inbox.reads}',
    );
    expect(inbox.reads, 0);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump();
    expect(calls, contains('dismiss'));
    inbox.unread = 0;
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    await tester.pump();
    inbox.number++;
    inbox.unread = 1;
    await tester.pump(const Duration(seconds: 5));
    expect(calls.where((m) => m == 'alert'), hasLength(2));
    inbox.groupUnread = 1;
    inbox.number++;
    await tester.pump(const Duration(seconds: 5));
    expect(calls.where((m) => m == 'alert'), hasLength(3));
    await sync.stop();
    expect(payloads, everyElement(isNull));
  });

  // Use tester to measure ten idle minutes, catch-up latency and the return to fast polling.
  testWidgets(
    'Long quiet periods cap service polling at fourteen checks in ten minutes',
    (tester) async {
      const channel = MethodChannel('org.lotsofus/sync');
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      final calls = <String>[];
      final payloads = <Object?>[];
      messenger.setMockMethodCallHandler(channel, (request) async {
        payloads.add(request.arguments);
        calls.add(request.method);
        return true;
      });
      final inbox = _Inbox()..unread = 0;
      final sync = BackgroundSync(inbox, inbox, inbox);
      addTearDown(() {
        sync.dispose();
        messenger.setMockMethodCallHandler(channel, null);
        tester.binding.handleAppLifecycleStateChanged(
          AppLifecycleState.resumed,
        );
      });
      expect(await sync.start(), isTrue);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      await tester.pump();
      for (var i = 0; i < 120; i++) {
        await tester.pump(const Duration(seconds: 5));
      }
      expect(
        calls.where((m) => m == 'active'),
        hasLength(14),
        reason:
            '$calls running=${sync.enabled} state=${tester.binding.lifecycleState}',
      );
      expect(payloads, everyElement(isNull));
      expect(inbox.reads, 0);
      inbox.number++;
      inbox.unread = 1;
      await tester.pump(const Duration(seconds: 10));
      expect(calls.where((m) => m == 'alert'), hasLength(1));
      await tester.pump(const Duration(seconds: 5));
      expect(calls.where((m) => m == 'active'), hasLength(16));
      await sync.stop();
    },
  );

  // Advance the clock with tester and count idle polls, activity and cancellation.
  testWidgets(
    'Idle background checks back off and activity restores fast polling',
    (tester) async {
      const channel = MethodChannel('org.lotsofus/sync');
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      final calls = <String>[];
      messenger.setMockMethodCallHandler(channel, (request) async {
        calls.add(request.method);
        return true;
      });
      final inbox = _Inbox();
      final sync = BackgroundSync(inbox, inbox, inbox);
      addTearDown(() {
        sync.dispose();
        messenger.setMockMethodCallHandler(channel, null);
        tester.binding.handleAppLifecycleStateChanged(
          AppLifecycleState.resumed,
        );
      });
      expect(await sync.start(), isTrue);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      const tick = Duration(seconds: 5);
      for (var i = 0; i < 24; i++) {
        await tester.pump(tick);
      }
      expect(calls.where((m) => m == 'active').length, 6);
      inbox.number++;
      await tester.pump(const Duration(seconds: 10));
      expect(calls.where((m) => m == 'alert').length, 1);
      await tester.pump(tick);
      expect(calls.where((m) => m == 'active').length, 8);
      await sync.stop();
      final stopped = calls.length;
      await tester.pump(const Duration(minutes: 1));
      expect(calls.length, stopped);
    },
  );

  // Drive the service clock with tester and check that all platform calls are payload-free.
  testWidgets(
    'Only incoming activity while minimized triggers one private notification',
    (tester) async {
      const channel = MethodChannel('org.lotsofus/sync');
      final messenger =
          TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
      final calls = <String>[];
      var active = true;
      final arguments = <Object?>[];
      messenger.setMockMethodCallHandler(channel, (request) async {
        arguments.add(request.arguments);
        calls.add(request.method);
        if (request.method == 'active' && !active) {
          throw PlatformException(code: 'TIMEOUT');
        }
        return true;
      });
      final inbox = _Inbox();
      final sync = BackgroundSync(inbox, inbox, inbox);
      addTearDown(() {
        sync.dispose();
        messenger.setMockMethodCallHandler(channel, null);
      });
      const tick = Duration(seconds: 5);
      inbox.running = false;
      expect(await sync.start(), isFalse);
      inbox.running = true;
      expect(await sync.start(), isTrue);
      expect(await sync.start(), isTrue);
      inbox.number++;
      await tester.pump(tick);
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
      inbox.outgoing = true;
      inbox.number++;
      await tester.pump(tick);
      expect(calls, isNot(contains('alert')));
      inbox.outgoing = false;
      inbox.number++;
      await tester.pump(tick);
      await tester.pump(tick);
      expect(sync.enabled, isTrue, reason: calls.toString());
      expect(
        tester.binding.lifecycleState,
        AppLifecycleState.paused,
        reason: calls.toString(),
      );
      expect(
        calls.where((e) => e == 'alert').length,
        1,
        reason: calls.toString(),
      );
      tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
      active = false;
      await tester.pump(tick);
      expect(sync.enabled, isFalse);
      active = true;
      expect(await sync.start(), isTrue);
      inbox.closed = true;
      await tester.pump(tick);
      expect(sync.enabled, isFalse);
      expect(await sync.start(), isFalse);
      expect(arguments, everyElement(isNull));
    },
  );
}
