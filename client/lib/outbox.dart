import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';

/// Display retained outgoing records without a matching recipient confirmation.
class Outbox extends StatefulWidget {
  /// Use [session] with receipt support for one [account]. Keep [key] local to this view.
  const Outbox({required this.session, required this.account, super.key});

  /// Public operations on the locked archive.
  final MessagingSession session;

  /// Peer whose encrypted direct messages are being inspected.
  final String account;

  /// Return isolated pagination state without creating another message store.
  @override
  State<Outbox> createState() => _OutboxState();
}

/// Keep one page of unacknowledged sends. The existing journal remains the queue.
class _OutboxState extends State<Outbox> {
  List<ChatMessage> _pending = [];
  String? _next;
  String? _notice;
  bool _busy = false;

  /// Start with the newest retained page without requesting a network connection.
  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  /// Read one page before [cursor] or the latest. If [hint] is set, ask the
  /// existing listener to refresh approved routes. Complete after displaying
  /// pending messages or an error. Never sign, resend or modify the records.
  Future<void> _load({String? cursor, bool hint = false}) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _notice = null;
    });
    final session = widget.session;
    try {
      if (hint && session is NetworkRefresh) {
        try {
          await (session as NetworkRefresh).refreshNetwork();
          _notice =
              'Network check requested. Refresh to see new confirmations.';
        } on Object {
          _notice = 'Network unavailable. Start Peer network to synchronize.';
        }
      }
      if (!mounted) return;
      final rows = await session.listMessages(widget.account, before: cursor);
      final outgoing = rows.where((m) => m.outgoing);
      final keys = outgoing.map((m) => m.cursor).toList();
      final confirmed = keys.isEmpty
          ? <String>[]
          : await (session as ReceiptSession).receipts(widget.account, keys);
      _pending = outgoing.where((m) => !confirmed.contains(m.cursor)).toList();
      _next = rows.length == 20 ? rows.last.cursor : null;
    } on Object {
      _notice = 'Could not check confirmations. Refresh to try again.';
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Build a paged direct outbox in [context], distinguishing replication from acknowledgement.
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('Outbox'),
      actions: [
        IconButton(
          tooltip: 'Refresh',
          onPressed: _busy ? null : () => _load(),
          icon: const Icon(Icons.refresh),
        ),
      ],
    ),
    body: SafeArea(
      child: ListView(
        padding: const EdgeInsets.all(16),
        children: [
          const Text(
            'Saved on this account. Synchronization shares the original encrypted records while they are retained. The recipient may have received a message without confirming it.',
          ),
          if (widget.session is NetworkRefresh)
            OutlinedButton(
              onPressed: _busy ? null : () => _load(hint: true),
              child: const Text('Check connection'),
            ),
          if (_busy) const LinearProgressIndicator(),
          if (_notice case final String text) Text(text),
          if (!_busy && _pending.isEmpty && _notice == null)
            const Text('No outstanding confirmations on this page.'),
          for (final message in _pending)
            ListTile(
              leading: const Icon(Icons.schedule),
              title: Text(message.text),
              subtitle: const Text('Awaiting confirmation'),
            ),
          if (_next != null)
            TextButton(
              onPressed: _busy ? null : () => _load(cursor: _next),
              child: const Text('Older page'),
            ),
        ],
      ),
    ),
  );
}
