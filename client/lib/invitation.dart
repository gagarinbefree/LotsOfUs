import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Let the owner choose optional public endpoints before sharing an invitation.
class InvitationComposer extends StatefulWidget {
  /// Use [session] only for offline encoding of the public contact.
  const InvitationComposer(this.session, {super.key});

  /// Active native invitation port.
  final InvitationSession session;

  /// Return an empty editor without importing any saved addresses.
  @override
  State<InvitationComposer> createState() => _InvitationComposerState();
}

/// Keep candidate routes local to this dialog.
class _InvitationComposerState extends State<InvitationComposer> {
  /// Explicitly shared routes, cleared on dismissal.
  final _routes = TextEditingController();

  /// Block repeated actions while encoding.
  bool _busy = false;

  /// Set when validation failed.
  bool _invalid = false;

  /// Release the route editor when this dialog closes.
  @override
  void dispose() {
    _routes.dispose();
    super.dispose();
  }

  /// Validate entered routes, then copy only the public invitation or display a fixed error.
  Future<void> _copy() async {
    if (_busy) return;
    setState(() => _busy = true);
    try {
      final routes = _routes.text
          .split('\n')
          .map((line) => line.trim())
          .where((line) => line.isNotEmpty)
          .toList();
      final text = await widget.session.createInvitation(routes);
      if (!mounted) return;
      await Clipboard.setData(ClipboardData(text: text));
      if (mounted) Navigator.pop(context, true);
    } on Object {
      if (mounted) {
        setState(() {
          _busy = false;
          _invalid = true;
        });
      }
    }
  }

  /// Build a privacy notice and optional route editor in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return AlertDialog(
      scrollable: true,
      title: Text(t.createInvite),
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Text(t.inviteNotice),
          const SizedBox(height: 16),
          TextField(
            controller: _routes,
            enabled: !_busy,
            autocorrect: false,
            enableSuggestions: false,
            minLines: 2,
            maxLines: 4,
            decoration: InputDecoration(
              labelText: t.inviteRoutes,
              border: const OutlineInputBorder(),
              errorText: _invalid ? t.invalidInvite : null,
            ),
          ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text(t.cancel),
        ),
        FilledButton.icon(
          onPressed: _busy ? null : _copy,
          icon: const Icon(Icons.copy),
          label: Text(t.copyInvite),
        ),
      ],
    );
  }
}
