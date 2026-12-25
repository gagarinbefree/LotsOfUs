import 'dart:async';

import 'package:material_ui/material_ui.dart';

/// Platform authentication and storage for the on-device screen lock.
abstract interface class LockPort {
  /// Return the persisted lock setting. Throw if the preference cannot be read.
  Future<bool> read();

  /// Persist [enabled] after verification or throw on failure.
  Future<void> write(bool enabled);

  /// Return true only after a successful OS challenge. Never obtain a PIN in Dart.
  Future<bool> authenticate();
}

/// Gate the navigator before enrollment or credential lookup. Cover all active routes on pause.
class AppLock extends StatefulWidget {
  /// Protect [child] using [port] and isolate this gate by [key].
  const AppLock({required this.child, required this.port, super.key});

  /// Navigator containing all private routes.
  final Widget child;

  /// Local host adapter. It has no access to the messaging session.
  final LockPort port;

  /// Return a gate initially closed until the stored preference is available.
  @override
  State<AppLock> createState() => _AppLockState();
}

/// Serialize preference changes and unlock requests independently of the archive.
class _AppLockState extends State<AppLock> with WidgetsBindingObserver {
  bool? _enabled;
  bool _visible = false;
  bool _created = false;
  bool _busy = false;
  bool _failed = false;
  Completer<bool>? _focusReturn;

  /// Observe lifecycle events before the first protected lookup.
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    unawaited(_read());
  }

  /// Stop lifecycle observation before removing the protected tree.
  @override
  void dispose() {
    _resolveFocus(false);
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// Read the local choice and complete without opening the account on failure.
  Future<void> _read() async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _failed = false;
    });
    try {
      _enabled = await widget.port.read();
      _created = _visible = _enabled == false;
    } on Object {
      _failed = true;
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Hide the navigator when [state] leaves the foreground. Preserve drafts and active sync.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.inactive) {
      _resolveFocus(state == AppLifecycleState.resumed);
    }
    if (state == AppLifecycleState.hidden ||
        state == AppLifecycleState.paused ||
        state == AppLifecycleState.detached) {
      _lock();
    }
  }

  /// Finish a pending system prompt handoff once. Only [resumed] allows access.
  void _resolveFocus(bool resumed) {
    final pending = _focusReturn;
    _focusReturn = null;
    pending?.complete(resumed);
  }

  /// Return whether a successful system challenge can be used in the foreground.
  /// A native dialog may still own focus when its result reaches Flutter.
  /// Reject background results and expire a pending handoff after three seconds.
  Future<bool> _waitForFocus() async {
    final state = WidgetsBinding.instance.lifecycleState;
    if (state != AppLifecycleState.inactive) {
      return state == AppLifecycleState.resumed;
    }
    final pending = _focusReturn = Completer<bool>();
    try {
      return await pending.future.timeout(
        const Duration(seconds: 3),
        onTimeout: () => false,
      );
    } finally {
      _focusReturn = null;
    }
  }

  /// Hide the app and clear keyboard focus without signing out of a running device.
  void _lock() {
    if (_enabled != true || !_visible) return;
    FocusManager.instance.primaryFocus?.unfocus();
    setState(() => _visible = false);
  }

  /// Authenticate to unlock or to persist [change]. Complete with the gate still
  /// closed on cancellation, an unavailable provider or a stale background result.
  Future<void> _challenge([bool? change]) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _failed = false;
    });
    try {
      final ok = await widget.port.authenticate();
      if (!mounted) return;
      final accepted = ok && await _waitForFocus();
      if (!mounted) return;
      if (!accepted ||
          WidgetsBinding.instance.lifecycleState != AppLifecycleState.resumed) {
        _failed = true;
        return;
      }
      if (change != null) {
        await widget.port.write(change);
        _enabled = change;
      }
      _created = true;
      _visible =
          _enabled == false ||
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed;
    } on Object {
      _failed = true;
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Build a privacy cover in [context]. Keep an existing navigator mounted but
  /// inaccessible to pointer, focus and accessibility input while locked.
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    children: [
      if (_created)
        Offstage(
          offstage: !_visible,
          child: ExcludeFocus(
            excluding: !_visible,
            child: _LockScope(
              owner: this,
              enabled: _enabled == true,
              busy: _busy,
              failed: _failed,
              child: widget.child,
            ),
          ),
        ),
      if (!_visible)
        Material(
          child: SafeArea(
            child: Center(
              child: SingleChildScrollView(
                padding: const EdgeInsets.all(24),
                child: Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    const Icon(Icons.lock_outline, size: 48),
                    Text(
                      'LotsOfUs',
                      style: Theme.of(context).textTheme.headlineSmall,
                    ),
                    if (_failed)
                      const Text(
                        'Could not unlock. Check your device security and try again.',
                      ),
                    if (_busy)
                      const CircularProgressIndicator()
                    else if (_enabled == null)
                      FilledButton(onPressed: _read, child: const Text('Retry'))
                    else
                      FilledButton(
                        onPressed: () => _challenge(),
                        child: const Text('Unlock'),
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
    ],
  );
}

/// Supply a nonsecret preference snapshot to the local settings screen.
class _LockScope extends InheritedWidget {
  /// Expose [owner] and the current [enabled], [busy] and [failed] flags to [child].
  const _LockScope({
    required this.owner,
    required this.enabled,
    required this.busy,
    required this.failed,
    required super.child,
  });
  final _AppLockState owner;
  final bool enabled;
  final bool busy;
  final bool failed;

  /// Return whether controls need a refresh relative to [oldWidget].
  @override
  bool updateShouldNotify(_LockScope oldWidget) =>
      oldWidget.enabled != enabled ||
      oldWidget.busy != busy ||
      oldWidget.failed != failed;
}

/// Offer optional local authentication only when the host installed a gate.
class LockControls extends StatelessWidget {
  /// Identify these optional controls by [key].
  const LockControls({super.key});

  /// Build the settings in [context] without exposing authentication input to Flutter.
  @override
  Widget build(BuildContext context) {
    final gate = context.dependOnInheritedWidgetOfExactType<_LockScope>();
    if (gate == null) return const SizedBox.shrink();
    return Column(
      children: [
        SwitchListTile(
          contentPadding: EdgeInsets.zero,
          title: const Text('App lock'),
          subtitle: const Text(
            'Use your system PIN or biometrics when reopening the app. Keep your recovery words offline.',
          ),
          value: gate.enabled,
          onChanged: gate.busy ? null : gate.owner._challenge,
        ),
        if (gate.failed)
          const Text('Could not change app lock. Check device authentication.'),
        if (gate.enabled)
          OutlinedButton(
            onPressed: gate.busy ? null : gate.owner._lock,
            child: const Text('Lock now'),
          ),
      ],
    );
  }
}
