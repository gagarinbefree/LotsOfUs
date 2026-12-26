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
      (!value.startsWith('lots:1:') && !value.startsWith('lots:2:'))) {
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

/// Return unique, direct IPv4 listener suggestions from a running [status].
/// The API still validates selected routes before encoding them.
Set<String> shareableListeners(NetworkSnapshot status) => !status.running
    ? <String>{}
    : status.addresses
          .where(
            (a) =>
                a.startsWith('/ip4/') &&
                !a.startsWith('/ip4/127.') &&
                !a.startsWith('/ip4/0.0.0.0/') &&
                !a.contains('/p2p-circuit'),
          )
          .toSet();

/// Let the owner choose optional public endpoints before sharing an invitation.
class InvitationComposer extends StatefulWidget {
  /// Use [session] to encode the public contact and optionally review bound addresses.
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

  /// Hold the intended recipient card until dismissal only.
  final _recipient = TextEditingController();

  /// Select account binding without sharing any public routes.
  bool _private = false;

  /// Block repeated actions while encoding.
  bool _busy = false;

  /// Set when validation failed.
  bool _invalid = false;

  /// Release the route editor when this dialog closes.
  @override
  void dispose() {
    _recipient.dispose();
    _routes.dispose();
    super.dispose();
  }

  /// List direct addresses from [network] on request. Only append a confirmed selection.
  Future<void> _choose(NetworkSession network) async {
    final t = Strings.of(context);
    setState(() => _busy = true);
    try {
      final status = await network.networkStatus();
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      final options = shareableListeners(status);
      if (!status.running || options.isEmpty) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(t.noListener)));
        return;
      }
      final choice = await showDialog<String>(
        context: context,
        builder: (ctx) => AlertDialog(
          scrollable: true,
          title: Text(t.pickListener),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              for (final address in options)
                ListTile(
                  title: Text(address),
                  onTap: () => Navigator.pop(ctx, address),
                ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: Text(t.cancel),
            ),
          ],
        ),
      );
      if (!mounted || choice == null) return;
      final routes = _routes.text
          .split('\n')
          .map((line) => line.trim())
          .where((line) => line.isNotEmpty)
          .toSet();
      if (routes.length < 3) {
        _routes.text = (routes..add(choice)).join('\n');
      } else {
        setState(() => _invalid = true);
      }
    } on Object {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(t.noListener)));
      }
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Return a private code after full recipient review or null on cancellation.
  /// No clipboard write or display occurs before explicit confirmation.
  Future<String?> _reviewPrivate() async {
    final session = widget.session as PrivateInvitationSession;
    final code = await session.createPrivateInvitation(_recipient.text.trim());
    if (!mounted) return null;
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Check recipient'),
        scrollable: true,
        content: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Compare this full account ID with the recipient. All their devices can open this invitation, including after recovery.',
            ),
            const SizedBox(height: 12),
            SelectableText(
              code.accountId,
              style: const TextStyle(fontFamily: 'monospace'),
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
            child: const Text('Continue'),
          ),
        ],
      ),
    );
    return ok == true ? code.text : null;
  }

  /// Validate the invitation, then display it when [qr] is true or copy it otherwise.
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
      final text = _private
          ? await _reviewPrivate()
          : await widget.session.createInvitation(routes);
      if (!mounted) return;
      if (text == null) {
        setState(() => _busy = false);
        return;
      }
      if (qr) {
        final t = Strings.of(context);
        final label = _private ? 'Private contact invitation' : t.qrLabel;
        await showDialog<void>(
          context: context,
          builder: (ctx) => AlertDialog(
            scrollable: true,
            title: Text(label),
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
                  semanticsLabel: label,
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
          if (widget.session is PrivateInvitationSession)
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: const Text('Private invitation'),
              value: _private,
              onChanged: _busy
                  ? null
                  : (value) => setState(() {
                      _private = value;
                      _invalid = false;
                    }),
            ),
          if (_private) ...[
            const Text(
              'Only the recipient account can open this code. Reusable, with no expiry or network addresses. The recipient can share your public card.',
            ),
            const SizedBox(height: 16),
            TextField(
              controller: _recipient,
              enabled: !_busy,
              autocorrect: false,
              enableSuggestions: false,
              maxLines: 3,
              decoration: InputDecoration(
                labelText: 'Recipient contact card',
                border: const OutlineInputBorder(),
                errorText: _invalid
                    ? 'Check the recipient card and try again.'
                    : null,
              ),
            ),
          ] else ...[
            Text(t.inviteNotice),
            if (widget.session case final NetworkSession network)
              TextButton(
                onPressed: _busy ? null : () => _choose(network),
                child: Text(t.pickListener),
              ),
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
