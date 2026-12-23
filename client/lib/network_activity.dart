import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'foreground_timer.dart';

/// Return a bounded decimal [value] or null for malformed counter data.
String? _count(String value) =>
    RegExp(r'^(0|[1-9][0-9]{0,19})$').hasMatch(value) ? value : null;

/// Serialize a fixed set of aggregate fields from [sample]. Exclude identities,
/// routes, exact timestamps, raw errors and free text even on malformed input.
String diagnosticReport(NetworkActivity sample) {
  const categories = {'dial', 'request', 'timeout', 'sync'};
  return const JsonEncoder.withIndent('  ').convert({
    'format': 'lotsofus-network-v1',
    'running': sample.running,
    'connected': sample.connected,
    'waiting': sample.waiting,
    'active': sample.active,
    'completedComparison': sample.lastSuccess != null,
    'lastError': categories.contains(sample.lastError)
        ? sample.lastError
        : null,
    'receivedBlocks': _count(sample.receivedBlocks),
    'sentBlocks': _count(sample.sentBlocks),
    'receivedBytes': _count(sample.receivedBytes),
    'sentBytes': _count(sample.sentBytes),
    'retries': _count(sample.retries),
  });
}

/// Show an observable network state without inferring global completion.
class NetworkActivityPanel extends StatefulWidget {
  /// Observe [monitor] with optional [details] and identify this panel by [key].
  const NetworkActivityPanel({
    required this.monitor,
    this.details = false,
    this.thread = false,
    super.key,
  });

  /// Source of one consistent listener snapshot.
  final NetworkMonitor monitor;

  /// Render only the status and delivery caveat inside a conversation.
  final bool thread;

  /// Include counters and transport identities.
  final bool details;

  /// Return the foreground sampler.
  @override
  State<NetworkActivityPanel> createState() => _PanelState();
}

/// Prevent overlapping reads and background polling.
class _PanelState extends State<NetworkActivityPanel> {
  /// Last public sample.
  NetworkActivity? _value;

  /// True while the worker is preparing a reply.
  bool _reading = false;

  /// Foreground refresh clock.
  late final ForegroundTimer _timer;

  /// Sample immediately and then while visible.
  @override
  void initState() {
    super.initState();
    unawaited(_read());
    _timer = ForegroundTimer(const Duration(seconds: 3), (_) {
      if (ModalRoute.of(context)?.isCurrent == true &&
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
        unawaited(_read());
      }
    });
  }

  /// Stop refresh when leaving the route.
  @override
  void dispose() {
    _timer.cancel();
    super.dispose();
  }

  /// Complete after displaying the latest sample or clearing stale data on failure.
  Future<void> _read() async {
    if (_reading) return;
    _reading = true;
    try {
      final sample = await widget.monitor.networkActivity();
      if (mounted) setState(() => _value = sample);
    } on Object {
      if (mounted) setState(() => _value = null);
    } finally {
      _reading = false;
    }
  }

  /// Open diagnostics on the current navigator and complete when dismissed.
  Future<void> _open() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute<void>(
        builder: (_) => Scaffold(
          appBar: AppBar(title: const Text('Network statistics')),
          body: SafeArea(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(20),
              child: NetworkActivityPanel(
                monitor: widget.monitor,
                details: true,
              ),
            ),
          ),
        ),
      ),
    );
    if (mounted) await _read();
  }

  /// Freeze [sample] before review and copy that exact text only after consent.
  /// Complete on dismissal or after reporting the clipboard result.
  Future<void> _export(NetworkActivity sample) async {
    final report = diagnosticReport(sample);
    final copy = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Review diagnostics'),
        scrollable: true,
        content: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Traffic counts may reveal usage patterns. Other apps may read the clipboard. Nothing is sent automatically.',
            ),
            const SizedBox(height: 12),
            Text(
              report,
              style: const TextStyle(fontFamily: 'monospace', fontSize: 13),
            ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Copy report'),
          ),
        ],
      ),
    );
    if (!mounted || copy != true) return;
    var notice = 'Report copied';
    try {
      await Clipboard.setData(ClipboardData(text: report));
    } on Object {
      notice = 'Could not copy the report';
    }
    if (mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(notice)));
    }
  }

  /// Return a responsive label for [name] and the measured [value].
  Widget _counter(String name, String value) => ListTile(
    contentPadding: EdgeInsets.zero,
    title: Text(name),
    subtitle: Text(value),
  );

  /// Render the latest measurements using [context] for typography.
  @override
  Widget build(BuildContext context) {
    final v = _value;
    final state = v == null
        ? 'Status unavailable'
        : !v.running
        ? 'Offline'
        : v.active > 0
        ? 'Checking history'
        : v.connected > 0
        ? 'Connected'
        : widget.thread || v.waiting > 0
        ? 'Waiting for peers'
        : 'Listening';
    if (widget.thread) {
      return Text(
        '$state • Delivery is unconfirmed by network status alone.',
        textAlign: TextAlign.center,
        style: Theme.of(context).textTheme.bodySmall,
      );
    }

    final last = int.tryParse(v?.lastSuccess ?? '');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(state, style: Theme.of(context).textTheme.titleMedium),
        if (!widget.details)
          TextButton.icon(
            onPressed: _open,
            icon: const Icon(Icons.analytics_outlined),
            label: const Text('Network statistics'),
          )
        else if (v != null) ...[
          OutlinedButton.icon(
            onPressed: () => _export(v),
            icon: const Icon(Icons.copy),
            label: const Text('Export diagnostics'),
          ),
          _counter('Connected / waiting', '${v.connected} / ${v.waiting}'),
          _counter('Active comparisons', '${v.active}'),
          _counter(
            'Last completed comparison',
            last == null
                ? 'None'
                : DateTime.fromMillisecondsSinceEpoch(
                    last * 1000,
                    isUtc: true,
                  ).toIso8601String(),
          ),
          _counter('Blocks received', v.receivedBlocks),
          _counter('Blocks submitted', v.sentBlocks),
          _counter(
            'Payload bytes received / submitted',
            '${v.receivedBytes} / ${v.sentBytes}',
          ),
          _counter('Retry attempts', v.retries),
          _counter('Last error', v.lastError ?? 'None'),
          const Text(
            'A comparison covers one peer. Counts reset when the network stops. Delivery is unconfirmed by network status alone.',
          ),
          for (final peer in v.peers)
            _counter(
              [
                peer.connected ? 'Connected' : 'Waiting',
                if (peer.pinned) '(retry enabled)',
                if (peer.routes.isNotEmpty)
                  peer.routes
                      .map(
                        (route) =>
                            route == 'relay' ? 'Relay' : route.toUpperCase(),
                      )
                      .join(', '),
              ].join(' '),
              peer.id,
            ),
        ],
      ],
    );
  }
}
