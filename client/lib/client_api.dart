import 'dart:typed_data';

import 'nickname.dart';

export 'nickname.dart';

/// Public operations available to Dart clients of LotsOfUs API v1.
abstract interface class ClientApi implements AccountCore, DeviceStorage {
  /// Return the native contract version independently of the app release.
  String get version;

  /// Stream verified public names for [records] in order and stop on [InvalidBlock].
  Stream<String> verifiedNicknames(List<Uint8List> records);
}

/// Report failed block authentication without any record data or transport details.
final class InvalidBlock implements Exception {
  /// Create a fixed error with no private fields.
  const InvalidBlock();
}

/// An opt-in store that distinguishes missing devices from storage failures.
abstract interface class DeviceStorage {
  /// Return the session in [slot] or null for absence. Throw on invalid or inaccessible data.
  Future<AccountSession?> resumeDevice(String slot);
}

/// Local persistence available through an opaque native device handle.
abstract interface class DeviceSession implements AccountSession {
  /// Save to [slot] after confirmation. Return false on conflict or unavailable storage.
  Future<bool> rememberDevice(String slot);

  /// Clear only the matching record from [slot]. Return false if the operation fails.
  Future<bool> forgetDevice(String slot);
}
