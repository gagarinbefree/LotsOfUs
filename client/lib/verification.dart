import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'invitation.dart';

/// Compare a direct chat with a public invitation without saving any contact or route.
class Verification extends StatefulWidget {
  /// Validate through [session] against [expected]. Use [scanner] when available.
  /// Give [key] to the dialog for this comparison only.
  const Verification({
    required this.session,
    required this.expected,
    required this.scanner,
    super.key,
  });

  /// API for authenticated invitation previews.
  final InvitationSession session;

  /// Complete account key from the active conversation.
  final String expected;

  /// Optional host camera reader.
  final ScanInvitation? scanner;

  /// Return isolated comparison state with no persistent trust flag.
  @override
  State<Verification> createState() => _VerificationState();
}

/// Discard each comparison result before accepting new input.
class _VerificationState extends State<Verification> {
  String? _result;
  String _text = '';
  bool _busy = false;

  /// Compare a fresh capture from [scan] or the pasted invitation.
  /// Complete with an exact match, mismatch, cancellation or fixed failure.
  Future<void> _check(ScanInvitation? scan) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _result = null;
    });
    try {
      final input = scan == null ? _text.trim() : await scan(context);
      if (input == null || !mounted) return;
      final session = widget.session;
      final id =
          input.startsWith('lots:2:') && session is PrivateInvitationSession
          ? await (session as PrivateInvitationSession)
                .previewPrivateInvitation(scan == null ? _text : input)
          : (await session.previewInvitation(input)).accountId;
      _result = id == widget.expected
          ? 'Account matches'
          : 'Different account. Do not trust this code.';
    } on Object {
      _result = 'Invalid invitation';
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Display every hexadecimal digit in [context]. Never use the shortened chat label.
  @override
  Widget build(BuildContext context) {
    final id = widget.expected;
    final fingerprint = RegExp('.{1,8}')
        .allMatches(id)
        .map((m) => m.group(0)!)
        .join(' ');
    return AlertDialog(
      scrollable: true,
      title: const Text('Verify contact'),
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          const Text(
            'Compare this entire account fingerprint with the person over a trusted channel, or check their invitation. Addresses are ignored.',
          ),
          const SizedBox(height: 12),
          SelectableText(
            fingerprint,
            style: const TextStyle(fontFamily: 'monospace'),
          ),
          if (widget.scanner != null)
            OutlinedButton.icon(
              onPressed: _busy ? null : () => _check(widget.scanner),
              icon: const Icon(Icons.qr_code_scanner),
              label: const Text('Scan QR code'),
            ),
          TextField(
            enabled: !_busy,
            autocorrect: false,
            enableSuggestions: false,
            decoration: const InputDecoration(labelText: 'Paste invitation'),
            onChanged: (text) => setState(() {
              _text = text;
              _result = null;
            }),
          ),
          if (_result case final String result)
            Semantics(liveRegion: true, child: Text(result)),
        ],
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: const Text('Close'),
        ),
        FilledButton(
          onPressed: _busy || _text.trim().isEmpty ? null : () => _check(null),
          child: const Text('Compare'),
        ),
      ],
    );
  }
}
