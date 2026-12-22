import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/main.dart';
import 'package:material_ui/material_ui.dart';

/// Provide a synthetic browser account without exposing any native device slots.
final class _Account extends Fake implements AccountCore {
  /// Own one disposable handle for this test.
  final device = _Portable();

  /// Return the supplied test [input] for a nickname preview.
  @override
  NicknameResult check(String input) => (name: input, tooLong: false);

  /// Return the pending disposable device for [name].
  @override
  Future<Registration?> register(String name) async => device;

  /// Accept only synthetic placeholder [words] and return the temporary device.
  @override
  Future<AccountSession?> restore(String words) async =>
      words.startsWith('label') ? device : null;
}

/// Supply an in-memory conversation after an explicit synthetic import.
final class _Portable extends Fake implements Registration, PortableSession {
  /// Return a synthetic public account ID.
  @override
  String get accountId => 'aa' * 32;

  /// Return a synthetic journal ID.
  @override
  String get journalId => 'bb' * 32;

  /// Track the file picker result, including cancellation.
  int? selected;

  /// Indicate when a verified record has become visible.
  bool loaded = false;

  /// Force a public export failure without throwing sensitive data.
  bool failDownload = false;

  /// Count explicit handle releases.
  int releases = 0;

  /// Record the exported position without storing the message body.
  String? downloaded;

  /// Generate numbered test labels that cannot form a real backup.
  @override
  String reveal() => List.generate(24, (i) => 'label$i').join(' ');

  /// Return this fixture's public ID on confirmation.
  @override
  String confirm() => accountId;

  /// Record disposal so the test can detect duplicate releases.
  @override
  void dispose() => releases++;

  /// Return a test count, cancel or reject a simulated malformed segment.
  @override
  Future<int?> importLot() async {
    if (selected == -1) throw const ArchiveException('INVALID_BLOCK');
    if (selected == 1) loaded = true;
    return selected;
  }

  /// Receive a request for [journal] and [number] or throw a synthetic error.
  @override
  void downloadLot(String journal, String number) {
    if (failDownload) throw const ArchiveException('INVALID_PARAMS');
    downloaded = '$journal/$number';
  }

  /// Return the test thread after a successful import.
  @override
  Future<List<ChatPeer>> conversations() async => [
    if (loaded)
      (
        accountId: accountId,
        card: null,
        nickname: 'Robin',
        timestamp: 1,
        unread: null,
      ),
  ];

  /// Return one row for [account] ignoring the unused [before] and [limit].
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async => [
    (
      journalId: journalId,
      number: '1',
      accountId: account,
      nickname: 'Robin',
      timestamp: 1,
      outgoing: false,
      text: 'Example',
      cursor: '1',
    ),
  ];
}

/// Use [tester] to expose and press [target], completing after transitions.
Future<void> _press(WidgetTester tester, Finder target) async {
  await tester.ensureVisible(target);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Register temporary-session navigation, consent and file control tests.
void main() {
  // Use tester to confirm that registration can enter Chats only after backup.
  testWidgets('Temporary registration opens Chats after backup', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final core = _Account();
    await tester.pumpWidget(MainApp(validator: core));
    await tester.enterText(find.byType(TextField), 'Sample');
    await tester.pump();
    for (final label in [
      'Preview',
      'Create account',
      'Show words',
      'I saved all 24 words in order',
      'Finish setup',
    ]) {
      await _press(tester, find.text(label));
    }
    expect(find.text('Conversations'), findsOneWidget);
    expect(find.text('label0'), findsNothing);
    await _press(tester, find.text('Settings'));
    expect(find.text('Temporary session'), findsOneWidget);
    await _press(tester, find.text('End session'));
    await _press(tester, find.text('Cancel'));
    expect(core.device.releases, 0);
    await _press(tester, find.text('End session'));
    await _press(tester, find.text('Leave'));
    expect(core.device.releases, 1);
  });

  // Exercise import, errors and download with tester and finish on a clean exit.
  testWidgets('Restored browser account exchanges encrypted files', (
    tester,
  ) async {
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    final core = _Account();
    final device = core.device;
    await tester.pumpWidget(MainApp(validator: core));
    await _press(tester, find.text('Restore account'));
    await tester.enterText(find.byType(TextField), device.reveal());
    await tester.pump();
    await _press(tester, find.text('Restore'));
    final picker = find.byTooltip('Import .lot file');
    await _press(tester, picker);
    expect(find.byType(SnackBar), findsNothing);
    device.selected = -1;
    await _press(tester, picker);
    expect(find.textContaining('Could not import'), findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    device.selected = 1;
    await _press(tester, picker);
    expect(find.text('New records: 1'), findsOneWidget);
    await tester.pump(const Duration(seconds: 5));
    await tester.pumpAndSettle();
    await _press(tester, find.text('Robin'));
    final download = find.text('Download .lot file');
    device.failDownload = true;
    await _press(tester, download);
    expect(find.textContaining('Could not download'), findsOneWidget);
    device.failDownload = false;
    await _press(tester, download);
    expect(device.downloaded, '${device.journalId}/1');
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    await _press(tester, find.text('Leave'));
    expect(device.releases, 1);
  });
}
