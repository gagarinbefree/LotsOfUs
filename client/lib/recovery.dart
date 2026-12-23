import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'device.dart';
import 'l10n/generated/strings.dart';
import 'client_api.dart';
import 'portable_home.dart';
import 'session.dart';

/// Restore the same account on a fresh device without requiring a nickname.
class RecoveryPage extends StatefulWidget {
  /// Use [core] for offline recovery and [key] to identify this page.
  /// Offer optional persistence at [target] after recovery.
  const RecoveryPage({required this.core, this.target, super.key});

  /// Optional local persistence destination.
  final SaveTarget? target;

  /// Native account operations. Recovery never invokes registration.
  final AccountCore core;

  /// Return route-local state, isolated from the public nickname draft.
  @override
  State<RecoveryPage> createState() => _RecoveryState();
}

/// Keep the editor transient and dispose of the native device when leaving.
class _RecoveryState extends State<RecoveryPage> with WidgetsBindingObserver {
  /// Input is never stored in a provider, restoration bucket or clipboard action.
  final _input = TextEditingController();

  /// Hold a successful native session for the lifetime of this page.
  AccountSession? _session;

  /// Count tokens for display only. Rust validates the phrase and checksum.
  int _count = 0;

  /// Replace the editable widget on clearing to discard its undo history.
  int _revision = 0;

  /// Show the words only while explicitly requested in the foreground.
  bool _visible = false;

  /// Prevent duplicate calls while a worker is deriving the device.
  bool _busy = false;

  /// Show a fixed error without displaying input or native diagnostics.
  bool _failed = false;

  /// Observe focus changes as soon as the route is mounted.
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  /// Stop observing, clear the editor and release the device on route disposal.
  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _input.clear();
    _input.dispose();
    _session?.dispose();
    super.dispose();
  }

  /// Clear private input whenever [state] leaves the foreground.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed && _session == null) {
      setState(_clear);
    }
  }

  /// Reset the field and its undo history as part of the current state change.
  void _clear() {
    _input.clear();
    _revision++;
    _visible = false;
    _count = 0;
  }

  /// Count the words in [draft] without storing individual strings.
  void _changed(String draft) => setState(() {
    _failed = false;
    _count = RegExp(r'\S+', unicode: true).allMatches(draft).length;
  });

  /// Toggle visibility only when the app is active.
  void _toggle() {
    if (WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) {
      setState(() => _visible = !_visible);
    }
  }

  /// Hand off the input once and clear the editor before waiting for Rust.
  /// Complete after adopting the device or disposing a late result.
  Future<void> _restore() async {
    if (_busy || _count != 24 || _session != null) return;
    FocusScope.of(context).unfocus();
    final pending = Future.sync(() => widget.core.restore(_input.text));
    setState(() {
      _clear();
      _busy = true;
    });
    AccountSession? device;
    try {
      device = await pending;
    } on Object {
      // Do not surface exceptions containing platform details or input.
      device = null;
    }
    if (!mounted) {
      device?.dispose();
      return;
    }
    setState(() {
      _busy = false;
      _failed = device == null;
      _session = device;
    });
  }

  /// Build a scrollable entry or result screen using [context] for theme and text.
  @override
  Widget build(BuildContext context) {
    final session = _session;
    if (session case final PortableSession active) {
      return PortableHome(session: active);
    }
    final text = Strings.of(context);
    final theme = Theme.of(context);
    return PopScope<void>(
      canPop: session == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && session != null) unawaited(requestSessionExit(context));
      },
      child: Scaffold(
        appBar: AppBar(),
        body: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              key: ValueKey(session != null),
              padding: const EdgeInsets.fromLTRB(24, 8, 24, 28),
              child: SizedBox(
                width: 480,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Icon(
                      session == null
                          ? Icons.key_outlined
                          : Icons.check_circle_outline,
                      color: theme.colorScheme.primary,
                      size: 48,
                    ),
                    const SizedBox(height: 16),
                    Text(
                      session == null ? text.recover : text.restored,
                      style: theme.textTheme.headlineSmall,
                      textAlign: TextAlign.center,
                    ),
                    const SizedBox(height: 20),
                    if (session == null) ...[
                      Text(text.recoverHint),
                      const SizedBox(height: 18),
                      TextField(
                        key: ValueKey(_revision),
                        controller: _input,
                        enabled: !_busy,
                        onChanged: _changed,
                        obscureText: !_visible,
                        autocorrect: false,
                        enableSuggestions: false,
                        enableIMEPersonalizedLearning: false,
                        enableInteractiveSelection: false,
                        autofillHints: null,
                        keyboardType: TextInputType.visiblePassword,
                        smartDashesType: SmartDashesType.disabled,
                        smartQuotesType: SmartQuotesType.disabled,
                        decoration: InputDecoration(
                          labelText: text.recoveryLabel,
                          border: const OutlineInputBorder(),
                          suffixIcon: IconButton(
                            icon: Icon(
                              _visible
                                  ? Icons.visibility_off_outlined
                                  : Icons.visibility_outlined,
                            ),
                            tooltip: _visible ? text.hide : text.show,
                            onPressed: _busy ? null : _toggle,
                          ),
                        ),
                      ),
                      const SizedBox(height: 8),
                      Text(
                        text.wordCount(_count),
                        style: theme.textTheme.bodySmall,
                      ),
                      if (_failed) ...[
                        const SizedBox(height: 10),
                        Text(
                          text.recoveryFailed,
                          style: TextStyle(color: theme.colorScheme.error),
                        ),
                      ],
                      const SizedBox(height: 18),
                      FilledButton(
                        onPressed: _busy || _count != 24 ? null : _restore,
                        child: _busy
                            ? const SizedBox.square(
                                dimension: 22,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              )
                            : Text(text.restore),
                      ),
                      const SizedBox(height: 18),
                      Text(text.recoveryWarning),
                    ] else ...[
                      PublicIdentifiers(
                        accountId: session.accountId,
                        journalId: session.journalId,
                      ),
                      const SizedBox(height: 20),
                      Text(text.restoredInfo),
                    ],
                    const SizedBox(height: 12),
                    if (session == null)
                      Text(text.temporary)
                    else
                      RememberDevice(
                        device: session,
                        target: widget.target,
                        recovered: true,
                      ),
                    if (session != null) ...[
                      const SizedBox(height: 12),
                      TextButton(
                        onPressed: () => requestSessionExit(context),
                        child: Text(text.exit),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
