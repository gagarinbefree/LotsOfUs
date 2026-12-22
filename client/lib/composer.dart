import 'dart:async';

import 'package:flutter/widgets.dart';

import 'client_api.dart';

/// Order encrypted writes and prevent late loads from replacing current input.
final class DraftWriter {
  /// Bind [_session] to [_account] and notify [_failure] of storage failures and recovery.
  DraftWriter(this._session, this._account, this._failure) {
    _lifecycle = AppLifecycleListener(onInactive: _flush);
  }

  final DraftSession _session;
  final String _account;
  final ValueChanged<bool> _failure;
  late final AppLifecycleListener _lifecycle;
  Future<void> _tail = Future.value();
  Timer? _timer;
  String? _pending;
  bool _edited = false;
  bool _closed = false;

  /// Load saved text into [controller] unless edited or disposed first.
  /// Complete after updating the field or reporting a local read failure.
  Future<void> restore(TextEditingController controller) async {
    try {
      final text = await _session.draft(_account);
      if (!_closed && !_edited && text.isNotEmpty) {
        controller.value = TextEditingValue(
          text: text,
          selection: TextSelection.collapsed(offset: text.length),
        );
      }
    } on Object {
      if (!_closed) _failure(true);
    }
  }

  /// Replace pending [text] and coalesce typing bursts before a local write.
  void changed(String text) {
    _edited = true;
    _pending = text;
    _timer?.cancel();
    _timer = Timer(const Duration(milliseconds: 300), _flush);
  }

  /// Queue the latest text after earlier writes. Keep failures separate from send results.
  void _flush() {
    _timer?.cancel();
    final text = _pending;
    if (text == null) return;
    _pending = null;
    _tail = _tail.then((_) async {
      try {
        await _session.setDraft(_account, text);
        if (!_closed) _failure(false);
      } on Object {
        if (!_closed) _failure(true);
      }
    });
  }

  /// Complete after clearing any pending or saved draft following a successful append.
  Future<void> clear() {
    _edited = true;
    _pending = '';
    _flush();
    return _tail;
  }

  /// Stop events and enqueue any unsaved change before leaving the thread.
  void dispose() {
    _closed = true;
    _lifecycle.dispose();
    _flush();
  }
}
