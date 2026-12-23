import 'dart:async';

import 'package:flutter/foundation.dart'
    show TargetPlatform, defaultTargetPlatform;
import 'package:material_ui/material_ui.dart';
import 'package:path_provider/path_provider.dart';

import 'background.dart';
import 'client_api.dart';
import 'chat.dart';
import 'network.dart';
import 'network_changes.dart';
import 'messenger.dart';
import 'history.dart';
import 'retrieve.dart';
import 'l10n/generated/strings.dart';

/// Show public archive counters separately from the active signing journal.
class ArchivePanel extends StatefulWidget {
  /// Start optional [recoverySource] only on a fresh and healthy archive.
  /// Attach [session] at [root] or the app support directory. Use [settings] to
  /// wrap the panel for saved accounts. Identify this archive owner by [key].
  const ArchivePanel({
    required this.session,
    this.root,
    this.settings,
    this.recoverySource,
    super.key,
  });

  /// Optional [recoverySource] reviewed for this restored journal. Never saved as a startup pin.
  final String? recoverySource;

  /// Wrap the card in a device page without replacing this state on tab changes.
  final Widget Function(Widget panel)? settings;

  /// The account owns the native handle and releases its lock on disposal.
  final ArchiveSession session;

  /// Optional absolute directory for an isolated test archive.
  final String? root;

  /// Return isolated state for one attached session.
  @override
  State<ArchivePanel> createState() => _ArchivePanelState();
}

/// Keep verification off the UI thread and never read LOT files in Dart.
class _ArchivePanelState extends State<ArchivePanel> {
  /// Last successful scan, excluding any message contents.
  ArchiveSnapshot? _report;

  /// Prevent overlapping open and close requests.
  bool _loading = true;

  /// Never close a live listener implicitly during a rescan.
  bool _running = false;

  /// Distinguish lock contention from other access failures.
  bool _busy = false;

  /// Optional service belongs to the archive, not the network settings route.
  BackgroundSync? _background;
  NetworkChanges? _changes;

  Timer? _retry;
  int _launchId = 0;
  bool _failed = false;

  /// Cancel scheduled startup and invalidate outstanding reads before manual actions.
  void _cancelStartup() {
    _launchId++;
    _retry?.cancel();
    _retry = null;
    _failed = false;
  }

  /// Start approved peers for [id]. On a temporary failure retry [attempt] twice.
  /// Complete after updating the listener status or scheduling a delayed retry.
  Future<void> _startApproved(int id, int attempt) async {
    final session = widget.session as BootstrapSession;
    _retry = null;
    try {
      if (attempt > 0) {
        final status = await widget.session.archiveStatus();
        if (status.chain != 'verified' && status.chain != 'empty') return;
        if ((await session.networkStatus()).running) {
          if (mounted && id == _launchId) _running = true;
          return;
        }
      }
      final source = widget.recoverySource;
      final peers = source == null
          ? await (session as StartupSession).startupPeers()
          : [source];
      if (!mounted || id != _launchId || peers.isEmpty) return;
      final snapshot = await session.bootstrap(
        listen: null,
        discover: false,
        peers: peers,
      );
      if (mounted && id == _launchId) _running = snapshot.running;
    } on Object catch (error) {
      if (!mounted || id != _launchId) return;
      if (error is ArchiveException &&
          error.code == 'NETWORK_UNAVAILABLE' &&
          attempt < 2) {
        _retry = Timer(
          Duration(seconds: 2 << attempt),
          () => unawaited(_startApproved(id, attempt + 1)),
        );
      } else {
        _failed = true;
      }
    } finally {
      if (mounted && id == _launchId && attempt > 0) setState(() {});
    }
  }

  /// Cancel the Android service before releasing the owning panel.
  @override
  void dispose() {
    _cancelStartup();
    _changes?.dispose();
    _background?.dispose();
    super.dispose();
  }

  /// Start the first replay after attaching the account widget.
  @override
  void initState() {
    super.initState();
    final session = widget.session;
    if (defaultTargetPlatform == TargetPlatform.android &&
        session is MessagingSession &&
        session is NetworkSession) {
      if (session is NetworkRefresh) {
        _changes = NetworkChanges.android(session as NetworkRefresh);
      }

      _background = BackgroundSync(
        session,
        session as MessagingSession,
        session as NetworkSession,
      );
    }
    unawaited(_scan(launch: true));
  }

  /// Reopen on explicit rescan and complete after displaying the result or a fixed error.
  /// Only [launch] permits one previously authorized bootstrap on fresh attachment.
  Future<void> _scan({bool launch = false}) async {
    final session = widget.session;
    _cancelStartup();
    if (!_loading) setState(() => _loading = true);
    ArchiveSnapshot? result;
    var busy = false;
    try {
      if (_report != null) await session.closeArchive();
      final root =
          widget.root ??
          (await getApplicationSupportDirectory()).uri
              .resolve('archive')
              .toFilePath();
      if (!mounted) return;
      try {
        result = await session.openArchive(root);
      } on ArchiveException catch (error) {
        if (error.code != 'ARCHIVE_OPEN') rethrow;
        result = await session.archiveStatus();
        launch = false;
        if (session is NetworkSession) {
          _running =
              (await (session as NetworkSession).networkStatus()).running;
        }
      }
      if (mounted &&
          launch &&
          (session is StartupSession || widget.recoverySource != null) &&
          session is BootstrapSession &&
          (result.chain == 'empty' || result.chain == 'verified')) {
        await _startApproved(_launchId, 0);
      }
    } on Object catch (error) {
      busy = error is ArchiveException && error.code == 'ARCHIVE_BUSY';
    }
    if (!mounted) return;
    setState(() {
      _report = result;
      _busy = busy;
      _loading = false;
    });
  }

  /// Return the localized explanation for the native [state] using [text].
  String _description(String state, Strings text) => switch (state) {
    'empty' => text.archiveEmpty,
    'verified' => text.archiveVerified,
    'gap' => text.archiveGap,
    'conflict' => text.archiveConflict,
    'behind' => text.archiveBehind,
    _ => text.archiveDamaged,
  };

  /// Refresh counters and listener state in place without dropping connections.
  Future<void> _refresh() async {
    if (!mounted) return;
    try {
      final report = await widget.session.archiveStatus();
      final session = widget.session;
      final running =
          session is NetworkSession &&
          (await (session as NetworkSession).networkStatus()).running;
      if (mounted) {
        setState(() {
          _report = report;
          _running = running;
        });
      }
    } on Object {
      if (mounted) {
        setState(() {
          _report = null;
          _running = false;
        });
      }
    }
  }

  /// Start the guided retrieval screen for the current attachment. Complete
  /// after refreshing the local listener and archive without closing either.
  Future<void> _retrieve() async {
    _cancelStartup();
    final session = widget.session;
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => RetrievePage(
          archive: session,
          network: session as NetworkSession,
          messages: session as MessagingSession,
          history: session as HistorySession,
        ),
      ),
    );
    await _refresh();
  }

  /// Open listener settings for [session] and finish after refreshing the archive card.
  Future<void> _network(NetworkSession session) async {
    _cancelStartup();
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => NetworkPage(session: session, background: _background),
      ),
    );
    await _refresh();
  }

  /// Open local conversations for [session] and refresh counters when the route closes.
  Future<void> _chats(MessagingSession session) async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(builder: (_) => ConversationsPage(session: session)),
    );
    await _refresh();
  }

  /// Build a compact archive card in [context], with warnings and a retry or rescan action.
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    final report = _report;
    final healthy = report?.chain == 'empty' || report?.chain == 'verified';
    final color = healthy || _loading
        ? theme.colorScheme.primary
        : theme.colorScheme.error;
    final card = Card.filled(
      margin: EdgeInsets.zero,
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              children: [
                Icon(Icons.inventory_2_outlined, color: color),
                const SizedBox(width: 10),
                Expanded(
                  child: Text(
                    text.archiveTitle,
                    style: theme.textTheme.titleMedium,
                  ),
                ),
              ],
            ),
            const SizedBox(height: 12),
            if (_loading) ...[
              Text(text.archiveReading),
              const SizedBox(height: 8),
              const LinearProgressIndicator(),
            ] else ...[
              if (report != null) ...[
                Text(text.archiveBlocks(report.indexed)),
                if (report.tipNumber case final String number)
                  Text(text.archiveTip(number)),
                const SizedBox(height: 8),
                Text(
                  _description(report.chain, text),
                  style: TextStyle(color: color),
                ),
              ] else
                Text(
                  _busy ? text.archiveBusy : text.archiveUnavailable,
                  style: TextStyle(color: color),
                ),
              if (report != null &&
                  widget.settings == null &&
                  widget.session is MessagingSession) ...[
                const SizedBox(height: 12),
                FilledButton.icon(
                  onPressed: () => _chats(widget.session as MessagingSession),
                  icon: const Icon(Icons.forum_outlined),
                  label: Text(text.conversations),
                ),
              ],
              if (_retry != null)
                const Text('Retrying automatic connection...'),
              if (_failed)
                const Text(
                  'Automatic connection failed. Open Peer network to retry.',
                ),
              if (report != null && widget.session is NetworkSession)
                OutlinedButton.icon(
                  onPressed: () => _network(widget.session as NetworkSession),
                  icon: const Icon(Icons.hub_outlined),
                  label: Text(_running ? text.networkActive : text.network),
                ),
              if (report != null &&
                  widget.session is NetworkSession &&
                  widget.session is HistorySession &&
                  widget.session is MessagingSession)
                OutlinedButton.icon(
                  onPressed: _retrieve,
                  icon: const Icon(Icons.cloud_download_outlined),
                  label: Text(text.retrieve),
                ),
              if (report != null && widget.session is HistorySession)
                HistoryButton(
                  session: widget.session as HistorySession,
                  onChanged: _refresh,
                ),
              Align(
                alignment: AlignmentDirectional.centerStart,
                child: TextButton.icon(
                  onPressed: _running ? _refresh : _scan,
                  icon: const Icon(Icons.refresh),
                  label: Text(
                    report == null
                        ? text.retry
                        : _running
                        ? text.refresh
                        : text.rescan,
                  ),
                ),
              ),
            ],
          ],
        ),
      ),
    );
    final wrap = widget.settings;
    if (wrap == null) return card;
    final settings = wrap(card);
    final session = widget.session;
    if (session is! MessagingSession || report == null) return settings;
    return MessengerHome(
      session: session as MessagingSession,
      settings: settings,
      onSettings: _refresh,
    );
  }
}
