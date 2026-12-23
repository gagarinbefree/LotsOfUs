import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'invitation.dart';

/// Show candidate [routes] in [context]. When [sending], limit selection to three.
/// Return the reviewed subset or null after dismissal. Nothing is selected initially.
Future<List<String>?> _choose(
  BuildContext context,
  List<String> routes, {
  required bool sending,
  Set<String> listeners = const {},
  Set<String> connected = const {},
}) {
  final selected = <String>{};
  return showDialog<List<String>>(
    context: context,
    builder: (ctx) => StatefulBuilder(
      builder: (ctx, update) => AlertDialog(
        scrollable: true,
        title: Text(sending ? 'Share peer addresses' : 'Review addresses'),
        content: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Text(
              sending
                  ? 'Share up to three public endpoints with this contact. Addresses may reveal network locations. Review your draft before sending.'
                  : 'Verify each address separately. Saving adds it to the local list in plain text and disables automatic startup. No connection will start.',
            ),
            for (final route in routes)
              CheckboxListTile(
                contentPadding: EdgeInsets.zero,
                value: selected.contains(route),
                title: Text(route),
                subtitle: !sending
                    ? null
                    : Text(
                        listeners.contains(route)
                            ? 'This listener'
                            : connected.contains(route)
                            ? 'Peer connected · address untested'
                            : 'Saved address',
                      ),
                onChanged:
                    sending && selected.length >= 3 && !selected.contains(route)
                    ? null
                    : (value) => update(() {
                        if (value == true) {
                          selected.add(route);
                        } else {
                          selected.remove(route);
                        }
                      }),
              ),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: selected.isEmpty
                ? null
                : () => Navigator.pop(ctx, selected.toList()),
            child: Text(sending ? 'Insert invitation' : 'Save selected'),
          ),
        ],
      ),
    ),
  );
}

/// Report a fixed [message] in [context] if the owner remains on screen.
void _notice(BuildContext context, String message) {
  if (context.mounted) {
    ScaffoldMessenger.of(context)
        .showSnackBar(SnackBar(content: Text(message)));
  }
}

/// Let the sender choose addresses from [book] in [context]. Return an invitation
/// encoded by [session], or null if dismissed, unsupported or too large for one message.
Future<String?> composeRoutes(
  BuildContext context,
  TrustedPeerSession book,
  InvitationSession session,
) async {
  try {
    final saved = await book.savedPeers();
    var listeners = <String>{};
    final connected = <String>{};
    if (session is NetworkSession) {
      try {
        listeners = shareableListeners(
          await (session as NetworkSession).networkStatus(),
        );
        if (session is NetworkMonitor) {
          final status = await (session as NetworkMonitor).networkActivity();
          if (status.running) {
            for (final peer in status.peers.where((p) => p.connected)) {
              connected.addAll(
                saved.where((route) => route.endsWith('/p2p/${peer.id}')),
              );
            }
          }
        }
      } on Object {
        // A stopped or unavailable listener never blocks sharing saved addresses.
      }
    }
    final routes = <String>{...listeners, ...connected, ...saved}.toList();
    if (!context.mounted) return null;
    if (routes.isEmpty) {
      _notice(context, 'Save verified addresses in Peer network first.');
      return null;
    }
    final chosen = await _choose(
      context,
      routes,
      sending: true,
      listeners: listeners,
      connected: connected,
    );
    if (chosen == null) return null;
    final text = await session.createInvitation(chosen);
    // Canonical invitations contain ASCII only.
    if (text.length <= 1024) return text;
    if (context.mounted) {
      _notice(context, 'Choose fewer addresses for a single message.');
    }
  } on Object {
    if (context.mounted) _notice(context, 'Could not prepare this invitation.');
  }
  return null;
}

/// Inspect the incoming [item] through [session] and require the card owner to be
/// the author. Complete after the user in [context] declines or [book] saves their selection.
Future<void> reviewRoutes(
  BuildContext context,
  ChatMessage item,
  TrustedPeerSession book,
  InvitationSession session,
) async {
  try {
    final preview = await session.previewInvitation(item.text);
    if (preview.accountId != item.accountId) {
      throw const ArchiveException('INVALID_ADDRESS');
    }
    final saved = await book.savedPeers();
    final fresh = preview.peers
        .where((route) => !saved.contains(route))
        .toList();
    if (!context.mounted) return;
    if (fresh.isEmpty) {
      _notice(context, 'No new addresses.');
      return;
    }
    final chosen = await _choose(context, fresh, sending: false);
    if (chosen == null || !context.mounted) return;
    await book.setSavedPeers([...saved, ...chosen]);
    if (context.mounted) {
      _notice(context, 'Addresses saved. Automatic startup is off.');
    }
  } on Object {
    if (context.mounted) {
      _notice(
        context,
        'Could not use these addresses. Check the invitation and stop the network before saving.',
      );
    }
  }
}
