import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'chat.dart';
import 'client_api.dart';
import 'foreground_timer.dart';
import 'network_activity.dart';
import 'history.dart';
import 'l10n/generated/strings.dart';

/// Retrieve retained records using an existing account. Never request recovery words here.
class RetrievePage extends StatefulWidget {
  /// Use [archive], [network], [messages] and [history] for the same account.
  /// Route-local progress is identified by [key].
  const RetrievePage({
    required this.archive,
    required this.network,
    required this.messages,
    required this.history,
    super.key,
  });

  /// Source of verified index counters.
  final ArchiveSession archive;

  /// Source of connection and retry operations.
  final NetworkSession network;

  /// Participant-filtered conversation reader.
  final MessagingSession messages;

  /// Local retention settings for this device.
  final HistorySession history;

  /// Return an isolated form with no persistent address cache.
  @override
  State<RetrievePage> createState() => _RetrieveState();
}

/// Show observed progress without claiming that the network has no more records.
class _RetrieveState extends State<RetrievePage> {
  final _endpoint = TextEditingController();
  late final ForegroundTimer _timer;
  String? _count;
  String? _days;
  int _readable = 0;
  NetworkSnapshot? _connection;
  bool _busy = false;
  bool _polling = false;
  bool _failed = false;
  String? _outcome;

  /// Read existing state immediately. Never start the network on page entry.
  @override
  void initState() {
    super.initState();
    unawaited(_read());
    _timer = ForegroundTimer(const Duration(seconds: 2), (_) {
      if (ModalRoute.of(context)?.isCurrent == true &&
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
        unawaited(_read());
      }
    });
  }

  /// Stop reads and release form state while leaving the session available to chat.
  @override
  void dispose() {
    _timer.cancel();
    _endpoint.dispose();
    super.dispose();
  }

  /// Refresh counters and history choice. Complete without exposing read failures.
  Future<void> _read() async {
    if (_polling) return;
    _polling = true;
    try {
      final status = await widget.network.networkStatus();
      final days = await widget.history.historyDays();
      final count = (await widget.archive.archiveStatus()).indexed;
      final readable = count == _count && days == _days
          ? _readable
          : (await widget.messages.conversations())
                .where((peer) => peer.timestamp != null)
                .length;
      if (!mounted) return;
      setState(() {
        _connection = status;
        _days = days;
        _readable = readable;
        _count = count;
        _failed = false;
      });
    } on Object {
      if (mounted) setState(() => _failed = true);
    } finally {
      _polling = false;
    }
  }

  /// Pin the operator-provided endpoint on an existing listener or start on
  /// loopback. Complete after the request is accepted, not after replication.
  Future<void> _start() async {
    final endpoint = _endpoint.text.trim();
    final text = Strings.of(context);
    setState(() {
      _busy = true;
      _outcome = null;
    });
    try {
      final network = widget.network;
      if ((await network.networkStatus()).running) {
        if (network is ReconnectSession) {
          await network.connect(endpoint);
        } else {
          await network.dial(endpoint);
        }
      } else if (network is BootstrapSession) {
        await network.bootstrap(
          listen: null,
          discover: false,
          peers: [endpoint],
        );
      } else {
        throw const ArchiveException('NETWORK_UNAVAILABLE');
      }
      if (!mounted) return;
      _endpoint.clear();
      _outcome = text.recoveryQueued;
      await _read();
    } on Object catch (error) {
      _outcome = error is ArchiveException && error.code == 'INVALID_ADDRESS'
          ? text.badAddress
          : text.netFailure;
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Open [page] and finish once the current archive state has been rechecked.
  Future<void> _open(Widget page) async {
    await Navigator.of(context)
        .push<void>(MaterialPageRoute(builder: (_) => page));
    if (mounted) await _read();
  }

  /// Build a progressive recovery view in [context] with separate consent for networking.
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(t.retrieve)),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(t.retrieveInfo),
            const SizedBox(height: 12),
            if (_days case final days?)
              Text(days == 'all' ? t.keepAll : t.recoveryWindow(days)),
            OutlinedButton.icon(
              onPressed: _busy
                  ? null
                  : () => _open(HistoryPage(session: widget.history)),
              icon: const Icon(Icons.history),
              label: Text(t.historyTitle),
            ),
            const SizedBox(height: 16),
            TextField(
              key: const ValueKey('history-source'),
              controller: _endpoint,
              enabled: !_busy,
              autocorrect: false,
              enableSuggestions: false,
              decoration: InputDecoration(
                labelText: t.peerAddress,
                border: const OutlineInputBorder(),
              ),
            ),
            const SizedBox(height: 8),
            FilledButton.icon(
              onPressed: _busy || _failed || _connection == null
                  ? null
                  : _start,
              icon: const Icon(Icons.download),
              label: Text(t.retrieveStart),
            ),
            if (_outcome case final value?)
              Semantics(liveRegion: true, child: Text(value)),
            const Divider(height: 32),
            if (_failed) Text(t.archiveUnavailable),
            if (_connection case final connection?)
              Text(t.peerCount(connection.peers)),
            if (widget.network case final NetworkMonitor monitor)
              NetworkActivityPanel(monitor: monitor),
            if (_count case final count?) Text(t.archiveBlocks(count)),
            Text(
              t.recoveredThreads(_readable),
              style: Theme.of(context).textTheme.titleMedium,
            ),
            Text(t.retrieveLimit),
            const SizedBox(height: 12),
            FilledButton.tonal(
              onPressed: _busy
                  ? null
                  : () => _open(ConversationsPage(session: widget.messages)),
              child: Text(t.conversations),
            ),
            TextButton(onPressed: _read, child: Text(t.refresh)),
          ],
        ),
      ),
    );
  }
}
