import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:lotsofus/client_api.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/native_core.dart';
import 'package:material_ui/material_ui.dart';

/// Return bytes from the public interoperability vector or fail on invalid fixture data.
Uint8List _record() {
  final vectors = jsonDecode(
    File('../interop/vectors.json').readAsStringSync(),
  ) as Map<String, dynamic>;
  final hex = vectors['bobToAliceHex'] as String;
  return Uint8List.fromList([
    for (var i = 0; i < hex.length; i += 2)
      int.parse(hex.substring(i, i + 2), radix: 16),
  ]);
}

/// Register native data, error and cancellation checks with the Flutter test runner.
void main() {
  late ClientApi core;

  // Resolve only after loading a real host library. Never substitute a mock.
  setUpAll(() async {
    final path =
        Platform.environment['LOTSOFUS_TEST_LIBRARY'] ??
        File(
          'rust/target/debug/${Platform.isWindows ? "lotsofus_bridge.dll" : "liblotsofus_bridge.so"}',
        ).absolute.path;
    final loaded = await openNativeCore(libraryPath: path);
    if (loaded == null) throw StateError('Cannot load the public API');
    core = loaded;
    expect(core.version, '1.25.0');
  });

  // Bind group APIs on a real library and keep all messages inside a temporary archive.
  test('Typed group operations round trip', () async {
    final dir = await Directory.systemTemp.createTemp('lots-group-');
    addTearDown(() => dir.delete(recursive: true));
    final owner = (await core.register('A'))!;
    addTearDown(owner.dispose);
    owner.confirm();
    await (owner as ArchiveSession).openArchive(dir.path);
    final chat = owner as GroupSession;
    final members = [chat.accountId];
    for (final name in ['B', 'C']) {
      final contact = (await core.register(name))!;
      addTearDown(contact.dispose);
      final card = await (contact as MessagingSession).contactCard();
      members.add(await chat.verifyCard(card, save: true));
    }
    members.sort();
    final group = (name: 'Private', members: members);
    expect(await chat.sendGroup(group, 'sample'), 2);
    final activity =
        (await (owner as GroupActivitySession).groupActivity()).single;
    expect(activity.group.members, members);
    expect(activity.unread, 0);
    expect(activity.localId, hasLength(64));

    final row = (await chat.groups()).single;
    expect(row.members, members);
    expect((await chat.groupMessages(row)).single.text, 'sample');
  });

  // Check a private invitation against an actual native session with an isolated archive.
  test('Typed private invitation requires recipient consent', () async {
    final dir = await Directory.systemTemp.createTemp('lots-private-');
    addTearDown(() => dir.delete(recursive: true));
    final a = await core.register('A');
    final b = await core.register('B');
    if (a == null || b == null) throw StateError('registration');
    addTearDown(a.dispose);
    addTearDown(b.dispose);
    a.confirm();
    b.confirm();
    final issuer = a as PrivateInvitationSession;
    final reader = b as PrivateInvitationSession;
    final recipient = await (b as MessagingSession).contactCard();
    final code = await issuer.createPrivateInvitation(recipient);
    await expectLater(
      issuer.previewPrivateInvitation(code.text),
      throwsA(isA<ArchiveException>()),
    );
    final id = await reader.previewPrivateInvitation(code.text);
    await (b as ArchiveSession).openArchive(dir.path);
    expect(await (b as MessagingSession).conversations(), isEmpty);
    expect(await reader.acceptPrivateInvitation(code.text, id), id);
    expect(await (b as MessagingSession).conversations(), hasLength(1));
    final inbox = await (b as InboxSession).inbox();
    expect(inbox.chats.single.accountId, id);
    expect(inbox.requests, isEmpty);
    expect(inbox.rules, isEmpty);
  });

  // Exercise all chat calls on a real library using a disposable signed conversation.
  test('Typed contact and chat round trip', () async {
    final dir = await Directory.systemTemp.createTemp('lots-text-');
    addTearDown(() => dir.delete(recursive: true));
    final a = await core.register('R');
    final b = await core.register('B');
    if (a == null || b == null) throw StateError('registration');
    addTearDown(a.dispose);
    addTearDown(b.dispose);
    a.confirm();
    final archive = a as ArchiveSession;
    final chat = a as MessagingSession;
    await archive.openArchive(dir.path);
    final history = a as HistorySession;
    expect(await history.historyDays(), 'all');
    expect((await history.setHistory('30')).days, '30');
    expect((await history.maintainHistory()).removed, '0');
    await expectLater(
      history.setHistory('0'),
      throwsA(isA<ArchiveException>()),
    );
    await history.setHistory('all');
    final network = a as NetworkSession;
    expect((await network.networkStatus()).running, isFalse);
    final invitations = a as InvitationSession;
    final text = await invitations.createInvitation([]);
    final preview = await invitations.previewInvitation(text);
    expect(preview.card, await chat.contactCard());
    expect(preview.accountId, await chat.verifyCard(preview.card));
    expect(preview.peers, isEmpty);
    await expectLater(
      invitations.previewInvitation('bad'),
      throwsA(isA<ArchiveException>()),
    );

    final book = a as TrustedPeerSession;
    final consent = a as StartupSession;
    expect(await consent.startupPeers(), isEmpty);
    expect(await consent.setStartupPeers([]), isEmpty);
    expect(await book.savedPeers(), isEmpty);
    expect(await book.setSavedPeers([]), isEmpty);
    expect((await network.startNetwork()).addresses, isNotEmpty);
    await (a as NetworkRefresh).refreshNetwork();
    await expectLater(
      (a as ReadingSession).markRead('bad', ['bad']),
      throwsA(isA<ArchiveException>()),
    );

    final receipts = a as ReceiptSession;
    await expectLater(
      receipts.acknowledge('bad'),
      throwsA(isA<ArchiveException>()),
    );
    await expectLater(
      receipts.receipts('bad', ['bad']),
      throwsA(isA<ArchiveException>()),
    );

    final drafts = a as DraftSession;
    expect(await drafts.draft(preview.accountId), isEmpty);
    await drafts.setDraft(preview.accountId, 'example');
    expect(await drafts.draft(preview.accountId), 'example');
    expect(
      await (a as SearchSession).searchMessages(preview.accountId, 'example'),
      isEmpty,
    );

    final monitor = a as NetworkMonitor;
    final activity = await monitor.networkActivity();
    expect(activity.running, isTrue);
    expect(activity.peers, isEmpty);
    expect(activity.receivedBlocks, '0');
    await expectLater(
      (a as RouteSession).connectRoutes(['bad', 'other']),
      throwsA(isA<ArchiveException>()),
    );

    await expectLater(network.dial('bad'), throwsA(isA<ArchiveException>()));
    await expectLater(
      (a as ReconnectSession).connect('bad'),
      throwsA(isA<ArchiveException>()),
    );
    await network.stopNetwork();
    await expectLater(
      (a as RelaySession).relay(listen: null, address: 'bad'),
      throwsA(isA<ArchiveException>()),
    );
    await expectLater(
      (a as TraversalSession).traverse(listen: null, peers: ['bad']),
      throwsA(isA<ArchiveException>()),
    );

    await expectLater(
      (a as DirectorySession).discover(listen: null, peers: ['bad']),
      throwsA(isA<ArchiveException>()),
    );

    final startup = a as BootstrapSession;
    expect(
      (await startup.bootstrap(
        listen: null,
        discover: false,
        peers: [],
      )).running,
      isTrue,
    );
    await network.stopNetwork();
    final card = await (b as MessagingSession).contactCard();
    await expectLater(
      chat.verifyCard('invalid'),
      throwsA(
        isA<ArchiveException>().having((e) => e.code, 'code', 'INVALID_CARD'),
      ),
    );
    expect(await chat.verifyCard(card, save: true), b.accountId);
    final sent = await chat.sendMessage(card, 'fixture');
    expect((await chat.conversations()).single.accountId, b.accountId);
    final read = await chat.readMessage(sent.journalId, sent.number);
    expect(read?.text == 'fixture', isTrue);
    expect(await chat.readMessage(sent.journalId, '2'), isNull);
    expect((await chat.listMessages(b.accountId)).single.outgoing, isTrue);
    await archive.closeArchive();
  });

  // Resolve library names for both targets and verify a missing file fails closed.
  test(
    'The loader selects a packaged library and rejects missing files',
    () async {
      final path = File('dist/lotsofus.exe').absolute.path;
      expect(
        packagedLibraryPath(executable: path, windows: true),
        File('dist/lotsofus_bridge.dll').absolute.uri.toFilePath(),
      );
      expect(
        packagedLibraryPath(executable: path, windows: false),
        'liblotsofus_bridge.so',
      );
      expect(
        await openNativeCore(
          libraryPath: File('missing-library').absolute.path,
        ),
        isNull,
      );
    },
  );

  // Check real storage calls without using the Messenger credential.
  test(
    'Native storage rejects invalid slots and reopens only a confirmed device',
    () async {
      final device = await core.register('Robin');
      if (device == null) throw StateError('registration failed');
      addTearDown(device.dispose);
      final protected = device as DeviceSession;
      final slot = 'dart-test-${DateTime.now().microsecondsSinceEpoch}';
      await expectLater(core.resumeDevice('../'), throwsA(anything));
      expect(await protected.rememberDevice(slot), isFalse);
      device.confirm();
      expect(await protected.rememberDevice(slot), Platform.isWindows);
      if (Platform.isWindows) {
        final reopened = await core.resumeDevice(slot);
        if (reopened == null) throw StateError('missing device');
        addTearDown(reopened.dispose);
        expect(reopened.journalId == device.journalId, isTrue);
      }
      expect(await protected.forgetDevice(slot), Platform.isWindows);
      if (Platform.isWindows) expect(await core.resumeDevice(slot), isNull);
    },
  );

  // Reopen an isolated archive through the real bridge and compare signed bytes.
  test(
    'Verified LOT bytes survive close, reopen and device disposal',
    () async {
      final directory = await Directory.systemTemp.createTemp('lots-client-');
      addTearDown(() => directory.delete(recursive: true));
      final device = await core.register('Robin');
      if (device == null) throw StateError('registration failed');
      addTearDown(device.dispose);
      final archive = device as ArchiveSession;
      await expectLater(
        archive.openArchive(directory.path),
        throwsA(isA<ArchiveException>()),
      );
      device.confirm();
      final initial = await archive.openArchive(directory.path);
      expect(initial.chain, 'empty');
      final bytes = _record();
      final journal = Uint8List.sublistView(bytes, 1, 33);
      expect(await archive.readBlock(journal, BigInt.one), isNull);
      expect(await archive.importBlock(bytes), 'stored');
      expect(await archive.importBlock(bytes), 'duplicate');
      expect((await archive.archiveStatus()).indexed, '1');
      await archive.closeArchive();
      expect((await archive.openArchive(directory.path)).indexed, '1');
      expect(await archive.readBlock(journal, BigInt.one), bytes);
      await archive.closeArchive();
    },
  );

  // Pass binary records to Rust and finish after verifying both success and failure.
  test('Authenticates a public block and rejects modified bytes', () async {
    final record = _record();
    expect(await core.verifiedNicknames([record]).toList(), ['Борис']);
    record[record.length - 1] ^= 1;
    await expectLater(
      core.verifiedNicknames([record]),
      emitsInOrder([emitsError(isA<InvalidBlock>()), emitsDone]),
    );
  });

  // Use tester to dispose a subscribed screen and resolve once its stream has been canceled.
  testWidgets('Closing a screen cancels its native subscription', (
    tester,
  ) async {
    var canceled = false;
    final records = List.filled(12, _record());
    final stream = core
        .verifiedNicknames(records)
        .asBroadcastStream(
          onCancel: (subscription) {
            canceled = true;
            unawaited(subscription.cancel());
          },
        );
    await tester.pumpWidget(
      StreamBuilder<String>(
        stream: stream,
        builder: (context, snapshot) => const SizedBox.shrink(),
      ),
    );
    expect(canceled, isFalse);
    await tester.pumpWidget(const SizedBox.shrink());
    expect(canceled, isTrue);
  });
}
