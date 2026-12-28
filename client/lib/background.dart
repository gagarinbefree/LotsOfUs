import 'dart:async';

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import 'client_api.dart';

/// Own a single, opt-in Android service for the lifetime of an attached archive.
/// Keep the Rust network worker in the same process. Send no data to Android.
final class BackgroundSync extends ChangeNotifier with WidgetsBindingObserver {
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

  /// Consecutive paused polls with unchanged inventory, capped at seven.
  int _quiet = 0;
  int _epoch = 0;
  String? _count;
  Map<String, String> _tips = {};

  /// Last device-local unread counts. Never passed to the Android service.
  Map<String, int> _unread = {};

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

  /// Return whether unread counts rose during [epoch] after the baseline.
  /// Fall back to the newest inbound tip when counts are unavailable.
  Future<bool> _changed(int epoch) async {
    final count = (await archive.archiveStatus()).indexed;
    if (count == _count) return false;
    final next = <String, String>{};
    final counts = <String, int>{};
    var changed = false;
    for (final peer in (await loadInbox(messages)).chats) {
      if (epoch != _epoch) return false;
      if (peer.timestamp == null) continue;
      if (peer.unread case final int unread) {
        counts[peer.accountId] = unread;
        if (unread > (_unread[peer.accountId] ?? 0)) changed = true;
        continue;
      }
      final rows = await messages.listMessages(peer.accountId, limit: 1);
      if (rows.isEmpty) continue;
      final row = rows.first;
      final tip = '${row.journalId}/${row.number}';
      next[peer.accountId] = tip;
      if (!row.outgoing && _tips[peer.accountId] != tip) changed = true;
    }
    if (messages case final GroupActivitySession groups) {
      for (final room in await groups.groupActivity()) {
        if (room.unread case final int value) {
          final key = 'group/${room.localId}';
          counts[key] = value;
          if (value > (_unread[key] ?? 0)) changed = true;
        }
      }
    }

    if (epoch != _epoch) return false;
    final initial = _count == null;
    _count = count;
    _tips = next;
    _unread = counts;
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
      WidgetsBinding.instance.addObserver(this);
      _schedule(epoch);
      notifyListeners();
      return true;
    } on Object {
      return false;
    }
  }

  /// Schedule the next poll for [epoch] only after the previous read completed.
  void _schedule(int epoch) {
    _timer?.cancel();
    final seconds = const [5, 5, 10, 20, 30, 30, 30, 60][_quiet];
    _timer = Timer(Duration(seconds: seconds), () => unawaited(_poll(epoch)));
  }

  /// Account for messages read before pausing without suppressing new arrivals.
  /// Complete only for the current [epoch] and ignore a concurrent poll or stop.
  Future<void> _readBaseline(int epoch) async {
    final snapshot = _unread;
    try {
      final rows = (await loadInbox(messages)).chats;
      final rooms = messages is GroupActivitySession
          ? await (messages as GroupActivitySession).groupActivity()
          : const <GroupActivity>[];

      if (_epoch != epoch || !identical(snapshot, _unread)) return;
      for (final room in rooms) {
        final key = 'group/${room.localId}';
        final before = snapshot[key];
        final current = room.unread;
        if (before != null && current != null && current < before) {
          snapshot[key] = current;
        }
      }

      for (final peer in rows) {
        final before = snapshot[peer.accountId];
        final current = peer.unread;
        if (before != null && current != null && current < before) {
          snapshot[peer.accountId] = current;
        }
      }
    } on Object {
      // The next scheduled poll checks the archive and service independently.
    }
  }

  /// Reset the delay when [state] returns to the foreground.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.paused && _unread.isNotEmpty) {
      unawaited(_readBaseline(_epoch));
    }
    if (state != AppLifecycleState.resumed) return;
    unawaited(_request('dismiss'));
    _quiet = 0;
    if (_timer?.isActive ?? false) _schedule(_epoch);
  }

  /// Poll once for [epoch]. Complete after one generic notification at most.
  /// A stopped listener, OS timeout or failed read ends the service.
  Future<void> _poll(int epoch) async {
    final previous = _count;
    try {
      if (!await _request('active') ||
          !(await network.networkStatus()).running) {
        if (epoch == _epoch) await stop();
        return;
      }
      if (epoch != _epoch) return;
      final inbound = await _changed(epoch);
      if (epoch != _epoch) return;
      final paused =
          WidgetsBinding.instance.lifecycleState == AppLifecycleState.paused;
      _quiet = paused && previous == _count ? (_quiet + 1).clamp(0, 7) : 0;
      if (inbound && paused) {
        if (!await _request('alert') && epoch == _epoch) await stop();
      }
    } on Object {
      if (epoch == _epoch) await stop();
    } finally {
      if (epoch == _epoch && enabled) _schedule(epoch);
    }
  }

  /// Cancel polling and forget all local references for the last snapshot.
  void _cancel() {
    WidgetsBinding.instance.removeObserver(this);
    _quiet = 0;
    _epoch++;
    _timer?.cancel();
    _timer = null;
    _count = null;
    _tips = {};
    _unread = {};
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
