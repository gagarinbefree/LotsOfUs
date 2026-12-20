import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'client_api.dart';

/// Own a single, opt-in Android service for the lifetime of an attached archive.
/// Keep the Rust network worker in the same process. Send no data to Android.
final class BackgroundSync extends ChangeNotifier {
  /// Observe [archive] and [messages] while [network] runs. Start disabled.
  BackgroundSync(this.archive, this.messages, this.network);

  /// Local counter source used to skip unchanged snapshots.
  final ArchiveSession archive;

  /// Public conversation interface for this account only.
  final MessagingSession messages;

  /// Existing session. Background mode must never initiate a connection.
  final NetworkSession network;
  static const _platform = MethodChannel('org.lotsofus/sync');
  Timer? _timer;
  bool _polling = false;
  int _epoch = 0;
  String? _count;
  Map<String, String> _tips = {};

  /// Report active monitoring only after explicit Android consent.
  bool get enabled => _timer != null;

  /// Send only the control [operation] and return false on denial or lost service.
  Future<bool> _request(String operation) async {
    try {
      return await _platform.invokeMethod<bool>(operation) ?? false;
    } on Exception {
      return false;
    }
  }

  /// Detect the newest inbound record per changed conversation. For [epoch],
  /// return true only for changed inbound tips after the initial baseline.
  Future<bool> _changed(int epoch) async {
    final count = (await archive.archiveStatus()).indexed;
    if (count == _count) return false;
    final next = <String, String>{};
    var changed = false;
    for (final peer in await messages.conversations()) {
      if (epoch != _epoch) return false;
      if (peer.timestamp == null) continue;
      final rows = await messages.listMessages(peer.accountId, limit: 1);
      if (rows.isEmpty) continue;
      final row = rows.first;
      final tip = '${row.journalId}/${row.number}';
      next[peer.accountId] = tip;
      if (!row.outgoing && _tips[peer.accountId] != tip) changed = true;
    }
    if (epoch != _epoch) return false;
    final initial = _count == null;
    _count = count;
    _tips = next;
    return !initial && changed;
  }

  /// Request foreground status from a visible activity. Return false on denial,
  /// closed archive or stopped listener. Do not notify about existing history.
  Future<bool> start() async {
    if (enabled) return true;
    final epoch = ++_epoch;
    try {
      if (!(await network.networkStatus()).running) return false;
      await _changed(epoch);
      if (epoch != _epoch || !await _request('start') || epoch != _epoch) {
        return false;
      }
      _timer = Timer.periodic(
        const Duration(seconds: 5),
        (_) => unawaited(_poll(epoch)),
      );
      notifyListeners();
      return true;
    } on Object {
      return false;
    }
  }

  /// Poll once for [epoch]. Complete after one generic notification at most.
  /// A stopped listener, OS timeout or failed read ends the service.
  Future<void> _poll(int epoch) async {
    if (_polling) return;
    _polling = true;
    try {
      if (!await _request('active') ||
          !(await network.networkStatus()).running) {
        if (epoch == _epoch) await stop();
        return;
      }
      if (await _changed(epoch) &&
          epoch == _epoch &&
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.paused) {
        if (!await _request('alert') && epoch == _epoch) await stop();
      }
    } on Object {
      if (epoch == _epoch) await stop();
    } finally {
      _polling = false;
    }
  }

  /// Cancel polling and forget all local references for the last snapshot.
  void _cancel() {
    _epoch++;
    _timer?.cancel();
    _timer = null;
    _count = null;
    _tips = {};
  }

  /// Stop the Android service without closing the archive. Complete after the request.
  Future<void> stop() async {
    _cancel();
    notifyListeners();
    await _request('stop');
  }

  /// Invalidate outstanding reads and cancel the service with its owning panel.
  @override
  void dispose() {
    _cancel();
    unawaited(_request('stop'));
    super.dispose();
  }
}
