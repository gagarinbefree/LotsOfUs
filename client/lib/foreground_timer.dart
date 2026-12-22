import 'dart:async';

import 'package:flutter/widgets.dart';

/// Schedule periodic work only while the application is resumed.
final class ForegroundTimer with WidgetsBindingObserver {
  /// Start [_callback] every [_period] when visible, observing subsequent resumes.
  ForegroundTimer(this._period, this._callback) {
    WidgetsBinding.instance.addObserver(this);
    didChangeAppLifecycleState(
      WidgetsBinding.instance.lifecycleState ?? AppLifecycleState.detached,
    );
  }

  /// Time between visible checks.
  final Duration _period;

  /// Consumer of the current periodic timer.
  final void Function(Timer) _callback;

  /// Absent whenever the application is outside the foreground.
  Timer? _timer;

  /// Start one timer on resumed [state] and remove it on every other transition.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      _timer ??= Timer.periodic(_period, _callback);
    } else {
      _timer?.cancel();
      _timer = null;
    }
  }

  /// Permanently unregister this timer and cancel any pending tick.
  void cancel() {
    WidgetsBinding.instance.removeObserver(this);
    _timer?.cancel();
    _timer = null;
  }
}
