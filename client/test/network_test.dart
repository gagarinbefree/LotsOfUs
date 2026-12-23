import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/network_activity.dart';
import 'package:lotsofus/discovery.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/l10n/generated/strings.dart';
import 'package:lotsofus/network.dart';
import 'package:material_ui/material_ui.dart';

/// Simulate a listener without real network access.
final class _Session
    implements
        DirectorySession,
        TraversalSession,
        NetworkMonitor,
        StartupSession,
        RouteSession {
  /// Record a separate startup grant.
  List<String> approved = [];

  /// Return the current opt-in addresses.
  @override
  Future<List<String>> startupPeers() async => approved;

  /// Save [peers] for startup and return this test preference.
  @override
  Future<List<String>> setStartupPeers(List<String> peers) async =>
      approved = peers;

  /// Current in-memory test preference.
  List<String> saved = ['node'];

  /// Return the test list without dialing.
  @override
  Future<List<String>> savedPeers() async => saved;

  /// Save [peers] for later and return the validated addresses.
  @override
  Future<List<String>> setSavedPeers(List<String> peers) async => saved = peers;

  /// Return public test statistics for a connected peer or a waiting target.
  @override
  Future<NetworkActivity> networkActivity() async => (
    running: running,
    connected: connected ? 1 : 0,
    waiting: connected ? 0 : 1,
    active: connected ? 1 : 0,
    lastSuccess: '1000',
    lastError: 'timeout',
    receivedBlocks: '3',
    sentBlocks: '2',
    receivedBytes: '7000',
    sentBytes: '1090',
    retries: '1',
    peers: [
      (
        id: 'example',
        connected: connected,
        pinned: true,
        routes: connected ? ['tcp', 'relay'] : <String>[],
      ),
    ],
  );

  /// Latest explicitly approved alternatives.
  List<String> alternatives = [];

  /// Capture [peers] for this test and complete without real dials.
  @override
  Future<void> connectRoutes(List<String> peers) async {
    alternatives = peers;
  }

  /// Track one voluntary public directory request.
  List<String>? directory;

  /// Use [peers] as the only seeds, returning the chosen [listen] binding.
  @override
  Future<NetworkSnapshot> discover({
    required String? listen,
    required List<String> peers,
  }) {
    directory = peers;
    return startNetwork(listen: listen);
  }

  /// Only explicit traversal may populate this list.
  List<String> probes = [];

  /// Save [peers] for this test session and return the binding for [listen].
  @override
  Future<NetworkSnapshot> traverse({
    required String? listen,
    required List<String> peers,
  }) {
    probes = peers;
    return startNetwork(listen: listen);
  }

  /// Last explicit reservation target.
  String? via;

  /// Record [address] and bind the test listener at [listen]. Return its state.
  @override
  Future<NetworkSnapshot> relay({
    required String? listen,
    required String address,
  }) {
    via = address;
    return startNetwork(listen: listen);
  }

  /// Last explicit discovery choice.
  bool advertised = false;

  /// Snapshot of the requested endpoints.
  List<String> seeds = [];

  /// Record [discover] and [peers] for this [listen] request. Return test state.
  @override
  Future<NetworkSnapshot> bootstrap({
    required String? listen,
    required bool discover,
    required List<String> peers,
  }) {
    advertised = discover;
    seeds = peers;
    return startNetwork(listen: listen);
  }

  /// Chosen interface, absent for local loopback.
  String? binding;

  /// Current local listener state.
  bool running = false;

  /// Whether a test connection succeeded.
  bool connected = false;

  /// Return a snapshot of the simulated listener.
  @override
  Future<NetworkSnapshot> networkStatus() async => (
    running: running,
    addresses: running ? ['endpoint'] : <String>[],
    peers: connected ? 1 : 0,
  );

  /// Start with [listen] and return the simulated address list.
  @override
  Future<NetworkSnapshot> startNetwork({String? listen}) async {
    binding = listen;
    running = true;
    return networkStatus();
  }

  /// Accept only [address] equal to the test endpoint and finish after connecting.
  @override
  Future<void> dial(String address) async {
    if (address == 'busy') throw const ArchiveException('NETWORK_UNAVAILABLE');
    if (address != 'peer') throw const ArchiveException('INVALID_ADDRESS');
    connected = true;
  }

  /// Capture consent to retry the next connection.
  bool retry = false;

  /// Keep retrying [address] until stopped, returning after the first scheduling.
  @override
  Future<void> connect(String address) async {
    retry = true;
    await dial(address);
  }

  /// Finish after clearing all simulated connections.
  @override
  Future<void> stopNetwork() async {
    running = false;
    connected = false;
  }
}

/// Tap a visible [label] with [tester] and finish once the request completes.
Future<void> _press(WidgetTester tester, String label) async {
  final target = find.text(label);
  if (target.evaluate().isEmpty) {
    await tester.scrollUntilVisible(
      target,
      140,
      scrollable: find.byType(Scrollable).first,
    );
  }
  await tester.pumpAndSettle();
  await Scrollable.ensureVisible(tester.element(target), alignment: 0.5);
  await tester.pumpAndSettle();
  expect(target.hitTestable(), findsOneWidget);
  await tester.tap(target);
  await tester.pumpAndSettle();
}

/// Register listener consent, error handling and lifecycle checks.
void main() {
  // Verify with tester that the export is a frozen allowlisted sample and copy is explicit.
  testWidgets('Diagnostics export never includes peer data or arbitrary text', (
    tester,
  ) async {
    final network = _Session();
    final activity = await network.networkActivity();
    final report = diagnosticReport(activity);
    expect(report, isNot(contains('example')));
    expect(report, isNot(contains('1000')));
    expect(
      (jsonDecode(report) as Map<String, dynamic>)['lastError'],
      'timeout',
    );
    final bad = diagnosticReport((
      running: true,
      connected: 0,
      waiting: 0,
      active: 0,
      lastSuccess: 'private timestamp',
      lastError: 'private path',
      retries: '12\nprivate',
      receivedBlocks: 'private',
      sentBlocks: '0',
      receivedBytes: '0',
      sentBytes: '0',
      peers: <PeerState>[],
    ));
    expect(bad, isNot(contains('private')));
    String? copied;
    final messenger = tester.binding.defaultBinaryMessenger;
    messenger.setMockMethodCallHandler(SystemChannels.platform, (call) async {
      if (call.method == 'Clipboard.setData') {
        copied = (call.arguments as Map<dynamic, dynamic>)['text'] as String;
      }
      return null;
    });
    addTearDown(
      () => messenger.setMockMethodCallHandler(SystemChannels.platform, null),
    );
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: SingleChildScrollView(
            child: NetworkActivityPanel(monitor: network, details: true),
          ),
        ),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Export diagnostics');
    await _press(tester, 'Cancel');
    expect(copied, isNull);
    await _press(tester, 'Export diagnostics');
    network.connected = !network.connected;
    await tester.pump(const Duration(seconds: 4));
    await _press(tester, 'Copy report');
    expect(copied, report);
  });
  // Use tester to confirm and revoke startup consent without connecting.
  testWidgets('Startup consent is separate from saving addresses', (
    tester,
  ) async {
    final session = _Session();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: NetworkPage(session: session),
      ),
    );
    await tester.pumpAndSettle();
    await _press(tester, 'Connect on launch');
    await _press(tester, 'Cancel');
    expect(session.approved, isEmpty);
    await _press(tester, 'Connect on launch');
    await _press(tester, 'Allow');
    expect(session.approved, session.saved);
    expect(session.running, isFalse);
    await _press(tester, 'Disable automatic startup');
    expect(session.approved, isEmpty);
  });

  // Review an immutable startup snapshot without inheriting draft or LAN preferences.
  testWidgets('Approved peer review starts only selected stored addresses', (
    tester,
  ) async {
    final session = _Session()..saved = ['one', 'two'];
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: NetworkPage(session: session),
      ),
    );
    await tester.pumpAndSettle();
    await tester.enterText(find.byKey(const ValueKey('bootstrap')), 'unsaved');
    await _press(tester, 'Review saved peers');
    expect(find.text('two'), findsOneWidget);
    await _press(tester, 'Cancel');
    expect(find.text('unsaved'), findsOneWidget);
    expect(session.running, isFalse);
    await _press(tester, 'Review saved peers');
    await _press(tester, 'two');
    await _press(tester, 'Start selected');
    expect(session.seeds, ['one']);
    expect(session.advertised, isFalse);
    expect(session.binding, isNull);
    expect(session.saved, ['one', 'two']);
    await _press(tester, 'Stop network');
    expect(session.running, isFalse);
    session.saved = [];
    await _press(tester, 'Review saved peers');
    expect(find.textContaining('No saved peers'), findsOneWidget);
    expect(session.running, isFalse);
  });
  // A fast LAN start has a separate consent boundary and ignores remote startup preferences.
  testWidgets(
    'Nearby discovery requires permission and gives a manual fallback',
    (tester) async {
      final session = _Session();
      await tester.pumpWidget(
        MaterialApp(
          localizationsDelegates: const [Strings.delegate],
          home: NetworkPage(session: session),
        ),
      );
      await tester.pumpAndSettle();
      await _press(tester, 'Use nearby Wi-Fi');
      await _press(tester, 'Cancel');
      expect(session.running, isFalse);
      await _press(tester, 'Use nearby Wi-Fi');
      await _press(tester, 'Start discovery');
      expect(session.advertised, isTrue);
      expect(session.seeds, isEmpty);
      expect(session.binding, '/ip4/0.0.0.0/tcp/0');
      expect(find.textContaining('isolated'), findsOneWidget);
      await _press(tester, 'Stop network');
      expect(session.running, isFalse);
      expect(find.textContaining('isolated'), findsNothing);
    },
  );
  // A multicast exception or a denied lock must not start a listener.
  test(
    'Discovery releases the Android multicast lock on failure and stop',
    () async {
      final actions = <bool>[];
      var allow = false;
      final lease = DiscoveryLease((value) async {
        actions.add(value);
        return allow;
      });
      await expectLater(
        lease.start(() async => 1),
        throwsA(isA<ArchiveException>()),
      );
      allow = true;
      await expectLater(
        lease.start<int>(() async => throw StateError('failed')),
        throwsStateError,
      );
      expect(actions, [true, true, false]);
      expect(await lease.start(() async => 7), 7);
      await lease.release();
      await lease.release();
      expect(actions, [true, true, false, true, false]);
    },
  );
  // Exercise explicit network consent and dial outcomes without revealing diagnostics.
  testWidgets('Only a deliberate action binds beyond this device', (
    tester,
  ) async {
    final session = _Session();
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: const [Strings.delegate],
        home: NetworkPage(session: session),
      ),
    );
    await tester.pumpAndSettle();
    expect(session.running, isFalse);
    await _press(tester, 'Load saved peers');
    expect(find.text('node'), findsOneWidget);
    final field = find.byKey(const ValueKey('bootstrap'));
    await tester.enterText(field, 'replacement');
    await _press(tester, 'Save startup list');
    await _press(tester, 'Cancel');
    expect(session.saved, ['node']);
    await _press(tester, 'Save startup list');
    await _press(tester, 'Save');
    expect(session.saved, ['replacement']);
    expect(session.running, isFalse);
    await tester.enterText(field, '');
    await _press(tester, 'Save startup list');
    await _press(tester, 'Clear');
    expect(session.saved, isEmpty);
    await _press(tester, 'Start network');
    expect(session.binding, isNull);
    expect(find.text('endpoint'), findsOneWidget);
    for (final address in ['invalid', 'busy', 'peer']) {
      await tester.enterText(find.byType(TextField), address);
      await _press(tester, 'Connect');
      expect(
        find.text(switch (address) {
          'invalid' => 'Enter a valid peer address with its peer ID.',
          'busy' => 'Network unavailable. Check the address and try again.',
          _ => 'Connected peers: 1',
        }),
        findsOneWidget,
      );
    }
    expect(session.retry, isFalse);
    await _press(tester, 'Network statistics');
    expect(find.text('Blocks received'), findsOneWidget);
    expect(find.text('example'), findsOneWidget);
    expect(find.textContaining('TCP, Relay'), findsOneWidget);
    await tester.pageBack();
    await tester.pumpAndSettle();
    await _press(tester, 'Reconnect until stopped');
    await _press(tester, 'Connect');
    expect(session.retry, isTrue);
    await _press(tester, 'Reconnect until stopped');
    await tester.enterText(find.byType(TextField), 'primary\nbackup');
    await _press(tester, 'Connect');
    expect(session.alternatives, ['primary', 'backup']);
    await _press(tester, 'Refresh');
    await _press(tester, 'Stop network');
    expect(find.text('Discover nearby peers'), findsNothing);
    await _press(tester, 'Allow connections on all interfaces');
    await _press(tester, 'Discover nearby peers');
    await tester.enterText(
      find.byKey(const ValueKey('bootstrap')),
      'first\nsecond',
    );
    await _press(tester, 'Start network');
    expect(session.binding, '/ip4/0.0.0.0/tcp/0');
    expect(session.advertised, isTrue);
    expect(session.seeds, ['first', 'second']);
    await _press(tester, 'Stop network');
    expect(session.running, isFalse);
    await tester.enterText(find.byKey(const ValueKey('relay')), 'endpoint');
    final seeds = find.byKey(const ValueKey('bootstrap'));
    await tester.enterText(seeds, 'seed');
    await _press(tester, 'Start network');
    expect(session.running, isFalse);
    await tester.enterText(seeds, '');
    await _press(tester, 'Start network');
    expect(session.running, isTrue);
    expect(session.via, 'endpoint');
    expect(session.probes, isEmpty);
    await _press(tester, 'Stop network');
    expect(find.text('Check public reachability'), findsNothing);
    await _press(tester, 'Allow connections on all interfaces');
    await _press(tester, 'Check public reachability');
    await tester.enterText(
      find.byKey(const ValueKey('relay')),
      'probe\nbackup',
    );
    await _press(tester, 'Start network');
    expect(session.probes, ['probe', 'backup']);
    expect(session.directory, isNull);
    await _press(tester, 'Stop network');
    expect(find.text('Public peer discovery'), findsNothing);
    await _press(tester, 'Allow connections on all interfaces');
    await _press(tester, 'Public peer discovery');
    await tester.enterText(find.byKey(const ValueKey('bootstrap')), 'approved');
    await _press(tester, 'Start network');
    expect(session.directory, ['approved']);
    expect(session.binding, '/ip4/0.0.0.0/tcp/0');
  });
}
