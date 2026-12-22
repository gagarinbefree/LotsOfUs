import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';
import 'package:mobile_scanner/mobile_scanner.dart';
import 'package:qr_flutter/qr_flutter.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Read an invitation in [context], resolving to null when dismissed or denied.
typedef ScanInvitation = Future<String?> Function(BuildContext context);

/// Select the bundled camera only for native Android. Other clients can paste text.
ScanInvitation? get cameraScanner =>
    !kIsWeb && defaultTargetPlatform == TargetPlatform.android ? _scan : null;

/// Return a single candidate from [capture]. Ignore ambiguous frames and other barcode formats.
String? invitationCandidate(BarcodeCapture capture) {
  if (capture.barcodes.length != 1) return null;
  final code = capture.barcodes.single;
  final value = code.rawValue;
  if (code.format != BarcodeFormat.qrCode ||
      value == null ||
      value.length > 1100 ||
      !value.startsWith('lots:1:')) {
    return null;
  }
  return value;
}

/// Open a temporary camera in [context] and resolve with the first invitation or null.
/// The plugin owns the camera controller and stops it when the route is removed.
Future<String?> _scan(BuildContext context) {
  final t = Strings.of(context);
  var closed = false;
  return showDialog<String>(
    context: context,
    builder: (ctx) => AlertDialog(
      scrollable: true,
      title: Text(t.scanQr),
      content: SizedBox(
        width: 320,
        height: 320,
        child: AspectRatio(
          aspectRatio: 1,
          child: MobileScanner(
            onDetect: (capture) {
              final text = invitationCandidate(capture);
              if (closed ||
                  text == null ||
                  !ctx.mounted ||
                  ModalRoute.of(ctx)?.isCurrent != true) {
                return;
              }
              closed = true;
              Navigator.pop(ctx, text);
            },
            errorBuilder: (_, _) => Center(child: Text(t.noCamera)),
          ),
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(ctx),
          child: Text(t.pasteInstead),
        ),
      ],
    ),
  );
}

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

  /// Validate routes and display the public invitation when [qr] is true or copy it otherwise.
  /// Finish on dismissal or after reporting a fixed validation error.
  Future<void> _share({required bool qr}) async {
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
      if (qr) {
        final t = Strings.of(context);
        await showDialog<void>(
          context: context,
          builder: (ctx) => AlertDialog(
            scrollable: true,
            title: Text(t.qrLabel),
            content: SizedBox(
              width: 360,
              height: 360,
              child: AspectRatio(
                aspectRatio: 1,
                child: QrImageView(
                  data: text,
                  backgroundColor: Colors.white,
                  gapless: true,
                  padding: const EdgeInsets.all(24),
                  semanticsLabel: t.qrLabel,
                ),
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: Text(t.closeQr),
              ),
            ],
          ),
        );
        if (mounted) {
          setState(() {
            _busy = false;
            _invalid = false;
          });
        }
        return;
      }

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
        TextButton.icon(
          onPressed: _busy ? null : () => _share(qr: true),
          icon: const Icon(Icons.qr_code),
          label: Text(t.showQr),
        ),
        FilledButton.icon(
          onPressed: _busy ? null : () => _share(qr: false),
          icon: const Icon(Icons.copy),
          label: Text(t.copyInvite),
        ),
      ],
    );
  }
}
