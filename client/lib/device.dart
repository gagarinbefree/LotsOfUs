import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'archive_panel.dart';
import 'client_api.dart';
import 'l10n/generated/strings.dart';
import 'session.dart';

/// Supply onboarding with a destination and a callback for verified writes.
typedef SaveTarget = ({String slot, VoidCallback reload});

/// Read one protected device before offering enrollment. No secret reaches this screen.
class DeviceHome extends StatefulWidget {
  /// Read [slot] through [storage]. Use [onboarding] when empty and [key] for widget identity.
  /// Pass [archiveRoot] for an isolated test directory.
  const DeviceHome({
    this.archiveRoot,
    required this.storage,
    required this.slot,
    required this.onboarding,
    super.key,
  });

  /// Optional test directory. Production resolves the app support directory.
  final String? archiveRoot;

  /// The public client storage port.
  final DeviceStorage storage;

  /// Application-specific credential identifier.
  final String slot;

  /// Build the editor with an optional save destination.
  final Widget Function(SaveTarget?) onboarding;

  /// Return the owner of the saved device handle.
  @override
  State<DeviceHome> createState() => _DeviceHomeState();
}

/// Own the resumed session until it is forgotten or the application exits.
class _DeviceHomeState extends State<DeviceHome> {
  /// Current reopened device, if any.
  AccountSession? _session;

  /// Block duplicate operations while the OS store is busy.
  bool _busy = true;

  /// Distinguish an unavailable store from an empty slot.
  bool _failed = false;

  /// Avoid further credential access if the user chooses temporary access.
  bool _temporary = false;

  /// Start an asynchronous read on first display.
  @override
  void initState() {
    super.initState();
    unawaited(_open());
  }

  /// Release the in-memory handle only. Closing the window keeps the protected copy.
  @override
  void dispose() {
    _session?.dispose();
    super.dispose();
  }

  /// Read storage and finish with onboarding, an active device or an explicit error.
  Future<void> _open() async {
    setState(() {
      _busy = true;
      _failed = false;
    });
    try {
      final current = await widget.storage.resumeDevice(widget.slot);
      if (!mounted) {
        current?.dispose();
        return;
      }
      setState(() {
        _session = current;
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

  /// Confirm removal of [device]. Complete after successful deletion or a visible failure.
  Future<void> _forget(DeviceSession device) async {
    final text = Strings.of(context);
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (dialog) => AlertDialog(
        scrollable: true,
        title: Text(text.forgetTitle),
        content: Text(text.forgetInfo),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(dialog, false),
            child: Text(text.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(dialog, true),
            child: Text(text.forget),
          ),
        ],
      ),
    );
    if (!mounted || confirmed != true) return;
    setState(() => _busy = true);
    var removed = false;
    try {
      removed = await device.forgetDevice(widget.slot);
    } on Object {
      // Retain the current session on a platform failure.
    }
    if (!mounted) return;
    setState(() {
      _busy = false;
      _failed = !removed;
      if (removed) {
        _session = null;
        device.dispose();
      }
    });
  }

  /// Return an English, scrollable account or recovery view for [context].
  @override
  Widget build(BuildContext context) {
    final device = _session;
    if (_busy) {
      return const Scaffold(body: Center(child: CircularProgressIndicator()));
    }
    if (device == null && !_failed) {
      return widget.onboarding(
        _temporary ? null : (slot: widget.slot, reload: _open),
      );
    }
    if (device is ArchiveSession) {
      return ArchivePanel(
        session: device,
        root: widget.archiveRoot,
        settings: (panel) => _settings(context, device, panel),
      );
    }
    return _settings(context, device, null);
  }

  /// Build the account view for [device] in [context] with its optional [panel].
  /// Return storage recovery actions when access failed before a device opened.
  Widget _settings(
    BuildContext context,
    AccountSession? device,
    Widget? panel,
  ) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: SizedBox(
              width: 440,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Icon(
                    device == null
                        ? Icons.lock_outline
                        : Icons.verified_user_outlined,
                    size: 48,
                    color: theme.colorScheme.primary,
                  ),
                  const SizedBox(height: 18),
                  Text(
                    device == null ? text.storageError : text.remembered,
                    textAlign: TextAlign.center,
                    style: theme.textTheme.headlineSmall,
                  ),
                  const SizedBox(height: 18),
                  if (device == null) ...[
                    Text(text.storageInfo),
                    const SizedBox(height: 16),
                    FilledButton(onPressed: _open, child: Text(text.retry)),
                    TextButton(
                      onPressed: () => setState(() {
                        _failed = false;
                        _temporary = true;
                      }),
                      child: Text(text.withoutSaving),
                    ),
                  ] else ...[
                    Text(text.rememberedInfo),
                    const SizedBox(height: 24),
                    if (panel != null) ...[panel, const SizedBox(height: 20)],
                    PublicIdentifiers(
                      accountId: device.accountId,
                      journalId: device.journalId,
                    ),
                    const SizedBox(height: 24),
                    if (_failed)
                      Text(
                        text.removeError,
                        style: TextStyle(color: theme.colorScheme.error),
                      ),
                    if (device is DeviceSession)
                      OutlinedButton.icon(
                        onPressed: () => _forget(device),
                        icon: const Icon(Icons.logout),
                        label: Text(text.forgetDevice),
                      ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Explicit consent to local key storage after registration or recovery.
class RememberDevice extends StatefulWidget {
  /// Offer to persist [device] at [target]. Use [key] to identify this action.
  const RememberDevice({required this.device, required this.target, super.key});

  /// Public handle for the current confirmed account.
  final AccountSession device;

  /// Null for intentionally temporary sessions.
  final SaveTarget? target;

  /// Return the state that serializes storage requests.
  @override
  State<RememberDevice> createState() => _RememberDeviceState();
}

/// Prevent repeated writes while the native operation is pending.
class _RememberDeviceState extends State<RememberDevice> {
  /// Whether a write is currently outstanding.
  bool _busy = false;

  /// Show a fixed message when the OS rejects the operation.
  bool _failed = false;

  /// Store [device] under [target] and finish by reopening the verified saved identity.
  Future<void> _save(DeviceSession device, SaveTarget target) async {
    if (_busy) return;
    setState(() => _busy = true);
    var saved = false;
    try {
      saved = await device.rememberDevice(target.slot);
    } on Object {
      // Keep the live session on access failures.
    }
    if (!mounted) return;
    if (saved) {
      Navigator.of(context).popUntil((route) => route.isFirst);
      target.reload();
    } else {
      setState(() {
        _busy = false;
        _failed = true;
      });
    }
  }

  /// Return the consent action or a temporary-session notice using [context].
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    final target = widget.target;
    final device = widget.device;
    if (target == null || device is! DeviceSession) return Text(text.temporary);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Text(text.rememberInfo),
        const SizedBox(height: 12),
        if (_failed)
          Text(
            text.saveError,
            style: TextStyle(color: Theme.of(context).colorScheme.error),
          ),
        FilledButton.icon(
          onPressed: _busy ? null : () => _save(device, target),
          icon: const Icon(Icons.lock_outline),
          label: Text(text.remember),
        ),
      ],
    );
  }
}
