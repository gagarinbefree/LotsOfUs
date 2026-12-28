import 'package:material_ui/material_ui.dart';

import 'client_api.dart';

/// Review authenticated request identities separately from ordinary chats.
class RequestsPage extends StatefulWidget {
  /// Use [session] for the current archive and [key] for navigation identity.
  const RequestsPage({required this.session, super.key});

  /// Native request source for this account.
  final InboxSession session;

  /// Return the route-local inbox reader.
  @override
  State<RequestsPage> createState() => _RequestsState();
}

/// Load summaries without reading bodies or updating read progress.
class _RequestsState extends State<RequestsPage> {
  late Future<InboxSnapshot> _snapshot = widget.session.inbox();

  /// Reload after an explicit refresh or previous archive failure.
  void _reload() => setState(() {
    _snapshot = widget.session.inbox();
  });

  /// Render the full authenticated [peer] ID for out-of-band comparison.
  Widget _request(ChatPeer peer) => Card(
    child: Padding(
      padding: const EdgeInsets.all(16),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            peer.nickname ?? 'Unknown sender',
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 8),
          SelectableText(
            peer.accountId,
            style: const TextStyle(fontFamily: 'monospace'),
          ),
        ],
      ),
    ),
  );

  /// Show the device request list in [context] with a retry on read failure.
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('Message requests'),
      actions: [
        IconButton(
          tooltip: 'Refresh',
          onPressed: _reload,
          icon: const Icon(Icons.refresh),
        ),
      ],
    ),
    body: SafeArea(
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 740),
          child: FutureBuilder<InboxSnapshot>(
            future: _snapshot,
            builder: (context, state) {
              if (state.hasError) {
                return TextButton(
                  onPressed: _reload,
                  child: const Text('Could not load requests. Retry'),
                );
              }
              if (!state.hasData) return const CircularProgressIndicator();
              final rows = state.requireData.requests;
              if (rows.isEmpty) return const Text('No message requests');
              return ListView.builder(
                padding: const EdgeInsets.all(16),
                itemCount: rows.length + 1,
                itemBuilder: (_, index) => index == 0
                    ? const Padding(
                        padding: EdgeInsets.all(8),
                        child: Text(
                          'Check the full account ID with the sender. Names can be copied. Viewing this list sends no receipt.',
                        ),
                      )
                    : _request(rows[index - 1]),
              );
            },
          ),
        ),
      ),
    ),
  );
}
