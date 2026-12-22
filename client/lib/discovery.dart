import 'package:flutter/services.dart';

import 'client_api.dart';

/// Hold multicast reception only during explicitly consented Android discovery.
final class DiscoveryLease {
  /// Use [toggle] to request or release multicast from the host.
  DiscoveryLease(this._toggle);

  /// Local platform operation, with no network or archive access.
  final Future<bool> Function(bool toggle) _toggle;

  /// Whether this session acquired the host lock.
  bool _held = false;

  /// Create a lease backed by the Android host controls.
  factory DiscoveryLease.android() => DiscoveryLease((enabled) async {
    const channel = MethodChannel('org.lotsofus/sync');
    try {
      return await channel.invokeMethod<bool>('multicast', enabled) ?? false;
    } on PlatformException {
      return false;
    } on MissingPluginException {
      return false;
    }
  });

  /// Start [listener] after acquiring multicast and return its result.
  /// Release on failed startup. Refuse a second request while already active.
  Future<T> start<T>(Future<T> Function() listener) async {
    if (_held) throw const ArchiveException('NETWORK_RUNNING');
    if (!await _toggle(true)) throw const ArchiveException('MULTICAST_DENIED');
    _held = true;
    try {
      return await listener();
    } on Object {
      await release();
      rethrow;
    }
  }

  /// Finish after returning any held multicast lock. Repeated stops are harmless.
  Future<void> release() async {
    if (!_held) return;
    _held = false;
    await _toggle(false);
  }
}
