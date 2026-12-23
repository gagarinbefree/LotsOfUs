import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/archive_panel.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:material_ui/material_ui.dart';

/// Control the adapter outcome without a live device or filesystem.
final class _Session extends Fake
    implements
        ArchiveSession,
        MessagingSession,
        BootstrapSession,
        StartupSession,
        NetworkMonitor,
        HistorySession {
  /// Permission returned by the test device.
  List<String> approved = [];

  /// Return exactly the addresses approved for this device.
  @override
  Future<List<String>> startupPeers() async => approved;

  int failures = 0;
  int starts = 0;
  bool online = true;
  int attempt = 0;

  /// Record a direct [listen] request with [peers] and no automatic [discover].
  /// Return running state only after all addresses have been accepted.
  @override
  Future<NetworkSnapshot> bootstrap({
    required String? listen,
    required bool discover,
    required List<String> peers,
  }) async {
    starts++;
    if (failures-- > 0) throw const ArchiveException('NETWORK_UNAVAILABLE');
    expect(listen, isNull);
    expect(discover, isFalse);
    if (peers.single != 'source') {
      throw const ArchiveException('INVALID_ADDRESS');
    }
    online = true;
    return networkStatus();
  }

  /// Count a new retry pin for the test [address]. Complete after acceptance.
  @override
  Future<void> connect(String address) async {
    if (address != 'source') {
      throw const ArchiveException('NETWORK_UNAVAILABLE');
    }
    attempt++;
  }

  /// Return the default policy for this synthetic archive.
  @override
  Future<String> historyDays() async => 'all';

  /// Report no cleanup during attachment.
  @override
  Future<HistoryReport> maintainHistory() async =>
      (days: 'all', removed: '0', preserved: '0');

  /// Return live recovery progress or fail when the test detaches its archive.
  @override
  Future<NetworkActivity> networkActivity() async {
    final sample = await networkStatus();
    return (
      running: sample.running,
      connected: sample.peers,
      waiting: 0,
      active: 0,
      lastSuccess: null,
      lastError: null,
      receivedBlocks: '0',
      sentBlocks: '0',
      receivedBytes: '0',
      sentBytes: '0',
      retries: '0',
      peers: <PeerState>[],
    );
  }

  /// Simulate a live listener during navigation.
  @override
  Future<NetworkSnapshot> networkStatus() async => state == "offline"
      ? throw const ArchiveException("ARCHIVE_CLOSED")
      : (running: online, addresses: <String>[], peers: online ? 1 : 0);

  /// Return no local conversations so the page can render its empty state.
  @override
  Future<List<ChatPeer>> conversations() async => [];

  /// Start with another writer holding the lock.
  String state = 'busy';

  /// Track successful scan release requests.
  int closes = 0;

  /// Return the public test account label.
  @override
  String get accountId => 'account';

  /// Return the test journal label.
  @override
  String get journalId => 'journal';

  /// Simulate releasing the test handle without any operating system resource.
  @override
  void dispose() {}

  /// Check [root] and return the selected summary or a simulated access error.
  @override
  Future<ArchiveSnapshot> openArchive(String root) async {
    expect(root, 'test-root');
    if (state == 'busy') throw const ArchiveException('ARCHIVE_BUSY');
    if (state == 'error') throw StateError('sensitive path');
    if (state == 'active') throw const ArchiveException('ARCHIVE_OPEN');
    return archiveStatus();
  }

  /// Return the latest simulated replay result.
  @override
  Future<ArchiveSnapshot> archiveStatus() async => (
    indexed: '14',
    rejected: '0',
    incomplete: '0',
    duplicates: '0',
    conflicts: '0',
    chain: state == 'active' ? 'verified' : state,
    tipNumber: '12',
    tipHash: Uint8List(32),
    tipTimestamp: 12,
  );

  /// Count a completed release without deleting any files.
  @override
  Future<void> closeArchive() async {
    closes++;
  }

  /// Reject any unexpected write of [block] by the status view.
  @override
  Future<String> importBlock(Uint8List block) => throw StateError('write');

  /// Reject unexpected requests for [journal] at [number] from the status view.
  @override
  Future<Uint8List?> readBlock(Uint8List journal, BigInt number) =>
      throw StateError('read');
}

/// Confirm the status panel explains incomplete history and allows deliberate rescans.
void main() {
  // Simulate each archive state with tester and verify opt-in only on healthy startup.
  testWidgets('Only a healthy new attachment can start approved peers', (
    tester,
  ) async {
    for (final state in ['gap', 'empty', 'verified', 'active']) {
      final session = _Session()
        ..online = false
        ..state = state
        ..approved = ['source'];
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: const [Strings.delegate],
          home: Scaffold(
            body: ArchivePanel(
              key: UniqueKey(),
              session: session,
              root: 'test-root',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(session.online, state == 'empty' || state == 'verified');
    }
  });

  // Advance tester through transient failures, revoked consent and a manual rescan.
  testWidgets('Approved startup retries only while consent remains', (
    tester,
  ) async {
    for (final outcome in [
      'ready',
      'revoked',
      'manual',
      'exhausted',
      'disposed',
      'changed',
      'started',
    ]) {
      final session = _Session()
        ..online = false
        ..state = 'verified'
        ..approved = ['source']
        ..failures = outcome == 'exhausted' ? 3 : 1;
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: const [Strings.delegate],
          home: Scaffold(
            body: ArchivePanel(
              key: UniqueKey(),
              session: session,
              root: 'test-root',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(session.starts, 1);
      expect(find.text('Retrying automatic connection...'), findsOneWidget);
      if (outcome == 'revoked') session.approved = [];
      if (outcome == 'manual') await tester.tap(find.text('Rescan'));
      if (outcome == 'disposed') await tester.pumpWidget(const SizedBox());
      if (outcome == 'changed') session.state = 'gap';
      if (outcome == 'started') session.online = true;
      for (final wait in [2, 4, 8]) {
        await tester.pump(Duration(seconds: wait));
        await tester.pump();
      }
      expect(session.starts, switch (outcome) {
        'ready' => 2,
        'exhausted' => 3,
        _ => 1,
      });
      expect(session.online, outcome == 'ready' || outcome == 'started');
      if (outcome == 'exhausted') {
        expect(
          find.text('Automatic connection failed. Open Peer network to retry.'),
          findsOneWidget,
        );
      }
    }
  });

  // Use tester to ensure a one-time source overrides legacy pins only for this recovery.
  testWidgets('Approved recovery starts once on a safe archive', (
    tester,
  ) async {
    for (final state in ['empty', 'gap', 'verified']) {
      final session = _Session()
        ..online = false
        ..state = state
        ..approved = ['invalid'];
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: const [Strings.delegate],
          home: Scaffold(
            body: ArchivePanel(
              key: UniqueKey(),
              session: session,
              root: 'test-root',
              recoverySource: 'source',
            ),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(session.online, state != 'gap');
      if (state == 'gap') {
        session.state = 'verified';
        await tester.tap(find.text('Rescan'));
        await tester.pumpAndSettle();
        expect(session.starts, 0);
      } else {
        expect(session.starts, 1);
      }
    }
  });

  // Use tester to retry a busy archive and exercise the distinct warning states.
  testWidgets('Retry and recheck never expose private paths', (tester) async {
    final session = _Session();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: Scaffold(
          body: ArchivePanel(session: session, root: 'test-root'),
        ),
      ),
    );
    await tester.pumpAndSettle();
    expect(find.textContaining('another process'), findsOneWidget);
    session.state = 'error';
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.textContaining('sensitive'), findsNothing);
    session.online = false;
    session.state = 'active';
    await tester.tap(find.text('Try again'));
    await tester.pumpAndSettle();
    expect(find.textContaining('14'), findsOneWidget);
    expect(find.textContaining('12'), findsOneWidget);
    for (final entry in {
      'behind': 'older',
      'gap': 'missing',
      'damaged': 'damaged',
      'conflict': 'conflict',
      'empty': 'No blocks',
    }.entries) {
      session.state = entry.key;
      await tester.tap(find.text('Rescan'));
      await tester.pumpAndSettle();
      expect(find.textContaining(entry.value), findsOneWidget);
    }
    expect(session.closes, 5);
    session.online = false;
    await tester.tap(find.text('Recover history'));
    await tester.pumpAndSettle();
    expect(find.text('Readable conversations: 0'), findsOneWidget);
    expect(find.text('Network statistics'), findsOneWidget);
    final start = find.text('Start recovery');
    await tester.tap(start);
    await tester.pumpAndSettle();
    expect(find.textContaining('valid peer address'), findsOneWidget);
    await tester.enterText(find.byType(TextField), 'source');
    await tester.tap(start);
    await tester.pumpAndSettle();
    expect(session.online, isTrue);
    await tester.enterText(find.byType(TextField), 'source');
    await tester.tap(start);
    await tester.pumpAndSettle();
    expect(session.attempt, 1);
    await tester.ensureVisible(find.text('History settings'));
    await tester.tap(find.text('History settings'));
    await tester.pumpAndSettle();
    await tester.pageBack();
    await tester.pumpAndSettle();
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.paused);
    session.state = 'offline';
    await tester.pump(const Duration(seconds: 3));
    final warning = find.textContaining('The archive could not be verified');
    expect(warning, findsNothing);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.hidden);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.inactive);
    tester.binding.handleAppLifecycleStateChanged(AppLifecycleState.resumed);
    await tester.pump(const Duration(seconds: 3));
    await tester.pumpAndSettle();
    expect(warning, findsOneWidget);
    session.state = 'empty';
    await tester.pump(const Duration(seconds: 3));
    await tester.pumpAndSettle();
    expect(
      find.text('Verified blocks across all journals: 14'),
      findsOneWidget,
    );
    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Conversations'));
    await tester.pumpAndSettle();
    expect(find.text('Start a conversation'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(session.closes, 5);
    await tester.tap(find.text('History settings'));
    await tester.pumpAndSettle();
    expect(find.text('Keep all history'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    expect(session.closes, 5);
    await tester.tap(find.text('Network active'));
    await tester.pumpAndSettle();
    expect(find.text('Connected peers: 1'), findsOneWidget);
    const channel = MethodChannel('org.lotsofus/sync');
    final events = <String>[];
    final messenger =
        TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
    var allowed = false;
    messenger.setMockMethodCallHandler(channel, (request) async {
      expect(request.arguments, isNull);
      events.add(request.method);
      return allowed;
    });
    addTearDown(() => messenger.setMockMethodCallHandler(channel, null));
    final toggle = find.text('Background sync');
    expect(toggle, findsOneWidget);
    await tester.ensureVisible(toggle);
    await tester.tap(toggle);
    await tester.pumpAndSettle();
    expect(events, ['start']);
    expect(find.textContaining('permission'), findsOneWidget);
    allowed = true;
    await tester.tap(toggle);
    await tester.pumpAndSettle();
    await tester.pump(const Duration(seconds: 6));
    expect(events, contains('active'));
    await tester.tap(toggle);
    await tester.pumpAndSettle();
    expect(events.last, 'stop');
    await tester.pageBack();
    await tester.pumpAndSettle();
    await tester.tap(find.text('Refresh'));
    await tester.pumpAndSettle();
    expect(session.closes, 5);
    expect(find.textContaining('No blocks'), findsOneWidget);
    session.state = 'offline';
    await tester.tap(find.text('Refresh'));
    await tester.pumpAndSettle();
    expect(find.text('Try again'), findsOneWidget);
  });
}
