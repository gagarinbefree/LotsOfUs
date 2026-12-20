import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:lotsofus/main.dart' as app;
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/native_core.dart';
import 'package:material_ui/material_ui.dart';

/// Wait for a public [target] using [tester] while native operations run between frames.
/// Fail after a bounded wait without dumping the widget tree or any private fields.
Future<void> _waitFor(WidgetTester tester, Finder target) async {
  final timer = Stopwatch()..start();
  while (target.evaluate().isEmpty &&
      timer.elapsed < const Duration(seconds: 25)) {
    await tester.pump(const Duration(milliseconds: 150));
  }
  await tester.pumpAndSettle();
  expect(target, findsOneWidget);
}

/// Scroll to the public [label] using [tester] and finish once the action settles.
Future<void> _press(WidgetTester tester, String label) async {
  final target = find.text(label);
  await _waitFor(tester, target);
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Register the device smoke test. The test runner receives failures directly.
void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  // Drive the production loader with tester and finish after recovering a disposable account.
  testWidgets('Packaged native bridge registers and restores an account', (
    tester,
  ) async {
    final directory = await Directory.systemTemp.createTemp(
      'lots-integration-',
    );
    addTearDown(() => directory.delete(recursive: true));
    final core = await openNativeCore();
    if (core == null) throw StateError('No native API');
    final slot = 'integration-${DateTime.now().microsecondsSinceEpoch}';
    await tester.pumpWidget(
      app.MainApp(
        validator: core,
        storage: core,
        slot: slot,
        archiveRoot: directory.path,
      ),
    );
    await tester.pumpAndSettle();
    await _waitFor(tester, find.text('Your nickname'));
    final field = find.byType(TextField);
    await tester.enterText(field, '😀' * 64);
    await tester.pumpAndSettle();
    expect(find.textContaining('255 bytes'), findsOneWidget);
    await tester.enterText(field, '  雨 Анна  ');
    await tester.pumpAndSettle();
    final button = find.byType(FilledButton);
    await tester.ensureVisible(button);
    await tester.tap(button);
    await tester.pumpAndSettle();
    expect(find.text('雨 Анна'), findsOneWidget);
    await _press(tester, 'Create account');
    expect(find.byType(CheckboxListTile), findsNothing);
    // Desktop CI may have no focused window. Exercise both lifecycle states explicitly.
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    await _press(tester, 'Show words');
    expect(find.text('24.'), findsNothing);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await _press(tester, 'Show words');
    expect(find.text('24.'), findsOneWidget);
    // Read only the disposable test backup, without printing words in assertions.
    final backup = List.generate(
      24,
      (i) => tester.widget<Text>(find.byKey(ValueKey('backup-$i'))).data!,
    ).join(' ');
    await _press(tester, 'I saved all 24 words in order');
    await _press(tester, 'Finish setup');
    expect(find.text('24.'), findsNothing);
    expect(find.text('Account created'), findsOneWidget);
    expect(find.text('Public account ID'), findsOneWidget);
    final ids = find.byType(SelectableText);
    final account = tester.widget<SelectableText>(ids.first).data;
    final journal = tester.widget<SelectableText>(ids.last).data;
    expect(account?.length, 64);
    expect(journal?.length, 64);
    await _press(tester, 'Remember this device');
    await _press(tester, 'Settings');
    await _waitFor(tester, find.text('Local archive'));
    expect(find.text('No blocks from this device yet.'), findsOneWidget);
    final peer = await core.register('Test recipient');
    if (peer == null) throw StateError('Test contact unavailable');
    final card = await (peer as MessagingSession).contactCard();
    final peerId = peer.accountId;
    final other = await Directory.systemTemp.createTemp('lots-peer-');
    addTearDown(() => other.delete(recursive: true));
    addTearDown(peer.dispose);
    peer.confirm();
    await (peer as ArchiveSession).openArchive(other.path);
    final network = peer as NetworkSession;
    final endpoint = (await network.startNetwork()).addresses.first;
    await _press(tester, 'History settings');
    await _press(tester, 'Keep all history');
    await tester.enterText(field, '30');
    await _press(tester, 'Apply');
    await _press(tester, 'Confirm');
    await _waitFor(tester, find.textContaining('Files removed: 0'));
    await tester.pageBack();
    await tester.pumpAndSettle();
    await _press(tester, 'Peer network');
    await _press(tester, 'Start network');
    await _waitFor(tester, field);
    await _press(tester, 'Reconnect until stopped');
    expect(
      tester.widget<CheckboxListTile>(find.byType(CheckboxListTile)).value,
      isTrue,
    );
    await tester.enterText(field, endpoint);
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    // A compact keyboard viewport can leave later ListView rows unbuilt.
    await tester.scrollUntilVisible(
      find.text('Connect'),
      120,
      scrollable: find.byType(Scrollable).first,
    );
    await _press(tester, 'Connect');
    final handshake = Stopwatch()..start();
    while ((await network.networkStatus()).peers == 0 &&
        handshake.elapsed < const Duration(seconds: 20)) {
      await tester.pump(const Duration(milliseconds: 150));
    }
    await _press(tester, 'Refresh');
    await _waitFor(tester, find.text('Connected peers: 1'));
    await tester.pageBack();
    await tester.pumpAndSettle();
    await _waitFor(tester, find.text('Network active'));
    await _press(tester, 'Contacts');
    await tester.tap(find.byTooltip('My card'));
    await tester.pumpAndSettle();
    await _waitFor(tester, ids);
    final senderCard = tester.widget<SelectableText>(ids).data!;
    await _press(tester, 'Cancel');
    await _press(tester, 'Add contact');
    await tester.enterText(field, card);
    await tester.pumpAndSettle();
    await _press(tester, 'Verify');
    await _press(tester, 'Save contact');
    await _waitFor(tester, find.byType(ListTile));
    await tester.tap(find.byType(ListTile).first);
    await tester.pumpAndSettle();
    await tester.enterText(field, 'Synthetic local message');
    await tester.pumpAndSettle();
    await tester.tap(find.byTooltip('Send'));
    await tester.pumpAndSettle();
    await _waitFor(
      tester,
      find.byWidgetPredicate(
        (w) => w is Text && w.data == 'Synthetic local message',
      ),
    );
    expect(find.text('Synthetic local message'), findsOneWidget);
    expect(find.byType(TextField), findsOneWidget);
    expect(tester.widget<TextField>(field).controller!.text.isEmpty, isTrue);
    final receipt = Stopwatch()..start();
    final recipient = peer as MessagingSession;
    while ((await recipient.listMessages(account!)).isEmpty &&
        receipt.elapsed < const Duration(seconds: 30)) {
      await tester.pump(const Duration(milliseconds: 150));
    }
    final inbox = await recipient.listMessages(account);
    expect(inbox.length, 1);
    expect(
      !inbox.single.outgoing && inbox.single.text == 'Synthetic local message',
      isTrue,
    );
    // After sending, the editor has just switched out of read-only mode.
    // Reattach the test keyboard and verify input before exercising live updates.
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    await tester.tap(field);
    await tester.pumpAndSettle();
    await tester.enterText(field, 'unsent draft');
    await tester.pumpAndSettle();
    expect(
      tester.widget<TextField>(field).controller!.text == 'unsent draft',
      isTrue,
      reason: 'Draft was not entered',
    );
    await recipient.sendMessage(senderCard, 'Synthetic reply');
    await _waitFor(tester, find.text('Synthetic reply'));
    expect(
      tester.widget<TextField>(field).controller!.text == 'unsent draft',
      isTrue,
    );
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(
      app.MainApp(
        validator: core,
        storage: core,
        slot: slot,
        archiveRoot: directory.path,
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Settings');
    await _waitFor(tester, find.text('Saved device'));
    expect(find.text('Device journal verified.'), findsOneWidget);
    expect(find.text('Last trusted block on this device: 1'), findsOneWidget);
    await _press(tester, 'Chats');
    await _waitFor(tester, find.byType(ListTile));
    expect(find.textContaining(peerId.substring(0, 8)), findsOneWidget);
    await tester.tap(find.byType(ListTile).first);
    await tester.pumpAndSettle();
    await _waitFor(
      tester,
      find.byWidgetPredicate(
        (w) => w is Text && w.data == 'Synthetic local message',
      ),
    );
    expect(find.text('Synthetic local message'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    await _press(tester, 'Settings');
    expect(tester.widget<SelectableText>(ids.first).data == account, isTrue);
    expect(tester.widget<SelectableText>(ids.last).data == journal, isTrue);
    await _press(tester, 'Forget this device');
    await _press(tester, 'Forget');
    expect(find.text('Your nickname'), findsOneWidget);
    // A replacement device has neither the previous archive nor its credential.
    final fresh = await Directory.systemTemp.createTemp('lots-recovered-');
    addTearDown(() => fresh.delete(recursive: true));
    await tester.pumpWidget(const SizedBox());
    await tester.pumpWidget(
      app.MainApp(
        validator: core,
        storage: core,
        slot: slot,
        archiveRoot: fresh.path,
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Restore account');
    await tester.enterText(field, 'abandon ' * 24);
    await tester.pumpAndSettle();
    await _press(tester, 'Restore');
    expect(find.textContaining('Could not restore'), findsOneWidget);
    expect(tester.widget<TextField>(field).controller!.text.isEmpty, isTrue);
    await tester.enterText(field, backup);
    await tester.pumpAndSettle();
    await _press(tester, 'Restore');
    expect(find.text('Account restored'), findsOneWidget);
    expect(tester.widget<SelectableText>(ids.first).data == account, isTrue);
    expect(tester.widget<SelectableText>(ids.last).data != journal, isTrue);
    expect(find.byType(TextField), findsNothing);
    await _press(tester, 'End session');
    await _press(tester, 'Leave');
    await _press(tester, 'Restore account');
    await tester.enterText(field, backup);
    await tester.pumpAndSettle();
    await _press(tester, 'Restore');
    await _press(tester, 'Remember this device');
    await _press(tester, 'Settings');
    await _press(tester, 'Recover history');
    await _waitFor(tester, find.text('Verified blocks across all journals: 0'));
    await tester.enterText(
      find.byKey(const ValueKey('history-source')),
      endpoint,
    );
    FocusManager.instance.primaryFocus?.unfocus();
    await tester.pumpAndSettle();
    await _press(tester, 'Start recovery');
    await _waitFor(tester, find.text('Verified blocks across all journals: 2'));
    await _waitFor(tester, find.text('Readable conversations: 1'));
    await _press(tester, 'Conversations');
    await _waitFor(tester, find.byType(ListTile));
    await tester.tap(find.byType(ListTile).first);
    await _waitFor(tester, find.text('Synthetic reply'));
    expect(find.text('Synthetic local message'), findsOneWidget);
    for (var i = 0; i < 3; i++) {
      await tester.pageBack();
      await tester.pumpAndSettle();
    }
    await _press(tester, 'Forget this device');
    await _press(tester, 'Forget');
    expect(find.text('Your nickname'), findsOneWidget);
  });
}
