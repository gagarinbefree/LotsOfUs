import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/native_core.dart';

/// Register the host round trip only when the standalone test harness supplies a peer.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();
  const endpoint = String.fromEnvironment('TEST_ENDPOINT');
  const card = String.fromEnvironment('TEST_CARD');

  // Use only public synthetic data from the companion Python process.
  testWidgets('Android and host authenticate messages in both directions', (
    tester,
  ) async {
    final core = await openNativeCore();
    if (core == null) throw StateError('Library unavailable');
    final directory = await Directory.systemTemp.createTemp('lots-host-');
    addTearDown(() => directory.delete(recursive: true));
    final peer = await core.register('Emulator');
    if (peer == null) throw StateError('Cannot register');
    addTearDown(peer.dispose);
    peer.confirm();
    final archive = peer as ArchiveSession;
    final chat = peer as MessagingSession;
    final network = peer as NetworkSession;
    await archive.openArchive(directory.path);
    final host = await chat.verifyCard(card);
    await network.startNetwork();
    await chat.sendMessage(card, await chat.contactCard());
    await network.dial(endpoint);
    final clock = Stopwatch()..start();
    var received = false;
    while (!received && clock.elapsed < const Duration(seconds: 45)) {
      await tester.pump(const Duration(milliseconds: 200));
      final rows = await chat.listMessages(host);
      received = rows.any((m) => !m.outgoing && m.text == 'received');
    }
    await network.stopNetwork();
    await archive.closeArchive();
    expect(received, isTrue);
  }, skip: endpoint.isEmpty || card.isEmpty);
}
