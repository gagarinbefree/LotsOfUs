import 'package:material_ui/material_ui.dart';

import 'l10n/generated/strings.dart';

/// Use [context] to confirm discarding a live device, explaining [temporary]
/// data loss for browser sessions. Complete after handling the decision.
Future<void> requestSessionExit(
  BuildContext context, {
  bool temporary = false,
}) async {
  final text = Strings.of(context);
  final leave = await showDialog<bool>(
    context: context,
    builder: (dialog) => AlertDialog(
      scrollable: true,
      title: Text(text.leaveTitle),
      content: Text(temporary ? text.webLeave : text.leaveBody),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(dialog, false),
          child: Text(text.cancel),
        ),
        FilledButton(
          onPressed: () => Navigator.pop(dialog, true),
          child: Text(text.leave),
        ),
      ],
    ),
  );
  if (context.mounted && leave == true) Navigator.pop(context);
}

/// Present the stable account ID and the per-device journal ID together.
class PublicIdentifiers extends StatelessWidget {
  /// Render the public [accountId] and [journalId] in the widget identified by [key].
  const PublicIdentifiers({
    required this.accountId,
    required this.journalId,
    super.key,
  });

  /// Hexadecimal public account key.
  final String accountId;

  /// Hexadecimal public key for the device's journal.
  final String journalId;

  /// Return a selectable identifier pair styled using [context].
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    final heading = Theme.of(context).textTheme.titleMedium;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(text.publicId, style: heading),
        const SizedBox(height: 6),
        SelectableText(accountId),
        const SizedBox(height: 16),
        Text(text.journalId, style: heading),
        const SizedBox(height: 6),
        SelectableText(journalId),
      ],
    );
  }
}
