import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Local message lookup that leaves the thread and its current draft intact.
class MessageSearch extends StatefulWidget {
  /// Use [session] to search [account] with optional widget identity [key].
  const MessageSearch({
    required this.session,
    required this.account,
    super.key,
  });

  /// Capability for searching the retained archive.
  final SearchSession session;

  /// Peer account bound to this view.
  final String account;

  /// Return isolated page state. No query or result survives this route.
  @override
  State<MessageSearch> createState() => _SearchState();
}

/// Serialize searches to avoid overlapping large archive scans.
class _SearchState extends State<MessageSearch> {
  final _query = TextEditingController();
  final _rows = <ChatMessage>[];
  bool _busy = false;
  bool _searched = false;
  bool _failed = false;
  bool _more = false;

  /// Release the query editor and clear local results.
  @override
  void dispose() {
    _query.dispose();
    _rows.clear();
    super.dispose();
  }

  /// Request a new page or append [older] results. Complete after publishing rows or a fixed failure.
  Future<void> _search({bool older = false}) async {
    if (_busy || _query.text.trim().isEmpty) return;
    setState(() {
      _busy = true;
      _failed = false;
      if (!older) _rows.clear();
    });
    try {
      final rows = await widget.session.searchMessages(
        widget.account,
        _query.text,
        before: _rows.lastOrNull?.cursor,
      );
      if (!mounted) return;
      setState(() {
        _rows.addAll(rows);
        _searched = true;
        _more = rows.length == 20;
        _busy = false;
      });
    } on Object {
      if (mounted) {
        setState(() {
          _failed = true;
          _busy = false;
        });
      }
    }
  }

  /// Render the private query and matching retained messages in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(t.searchMessages)),
      body: SafeArea(
        child: Column(
          children: [
            Padding(
              padding: const EdgeInsets.all(14),
              child: TextField(
                controller: _query,
                autofocus: true,
                readOnly: _busy,
                autocorrect: false,
                enableSuggestions: false,
                enableIMEPersonalizedLearning: false,
                textInputAction: TextInputAction.search,
                onSubmitted: (_) => unawaited(_search()),
                onChanged: (_) => setState(() {
                  _searched = false;
                  _more = false;
                  _failed = false;
                  _rows.clear();
                }),
                decoration: InputDecoration(
                  labelText: t.searchHint,
                  suffixIcon: IconButton(
                    tooltip: t.search,
                    icon: const Icon(Icons.search),
                    onPressed: _busy ? null : () => _search(),
                  ),
                ),
              ),
            ),
            if (_busy)
              const LinearProgressIndicator()
            else if (_failed)
              Text(t.searchError)
            else if (_searched && _rows.isEmpty)
              Text(t.noMatches),
            Expanded(
              child: ListView.builder(
                itemCount: _rows.length + (_more && !_busy ? 1 : 0),
                itemBuilder: (context, index) {
                  if (index == _rows.length) {
                    return TextButton(
                      onPressed: () => _search(older: true),
                      child: Text(t.older),
                    );
                  }
                  final item = _rows[index];
                  final date = DateTime.fromMillisecondsSinceEpoch(
                    item.timestamp * 1000,
                  );
                  return ListTile(
                    title: Text(item.text),
                    subtitle: Text(
                      '${item.nickname} • ${MaterialLocalizations.of(context).formatMediumDate(date)}',
                    ),
                  );
                },
              ),
            ),
          ],
        ),
      ),
    );
  }
}
