import 'dart:typed_data';

import 'nickname.dart';

export 'nickname.dart';

/// Public operations available to Dart clients of LotsOfUs API v1.
abstract interface class ClientApi implements AccountCore {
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
