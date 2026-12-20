import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

import 'client_api.dart';
import 'src/rust/api.dart' as api;
import 'src/rust/frb_generated.dart';

/// Return the library next to [executable] on [windows] or the Android loader name.
String packagedLibraryPath({
  required String executable,
  required bool windows,
}) => windows
    ? File(executable).parent.uri.resolve('lotsofus_bridge.dll').toFilePath()
    : 'liblotsofus_bridge.so';

/// Load packaged code, or a specific [libraryPath] supplied by a host test.
///
/// Returns the validator on a matching bridge or null if initialization fails.
/// No details from the loader or the device filesystem reach the UI.
Future<ClientApi?> openNativeCore({String? libraryPath}) async {
  try {
    final path =
        libraryPath ??
        packagedLibraryPath(
          executable: Platform.resolvedExecutable,
          windows: Platform.isWindows,
        );
    await RustLib.init(externalLibrary: ExternalLibrary.open(path));
    const client = _RustCore();
    return client.version.startsWith('1.') ? client : null;
  } on Object {
    return null;
  }
}

/// Keep the generated DTO private to the infrastructure adapter.
final class _RustCore implements ClientApi {
  /// Create a stateless adapter for the already initialized library.
  const _RustCore();

  /// Return the contract version compiled into the loaded library.
  @override
  String get version => api.apiVersion();

  /// Resume [slot] without creating keys. Complete with null only when the slot is empty.
  /// A native access error propagates to the startup screen for a deliberate retry.
  @override
  Future<AccountSession?> resumeDevice(String slot) async {
    final session = await api.resumeDevice(slot: slot);
    return session == null ? null : _NativeSession(session);
  }

  /// Forward [records] and map rejected blocks to the public error type.
  @override
  Stream<String> verifiedNicknames(List<Uint8List> records) =>
      api.verifiedNicknames(records: records).handleError((Object error) {
        throw const InvalidBlock();
      });

  /// Pass [input] unchanged to Rust and return the two editor fields.
  @override
  NicknameResult check(String input) {
    final result = api.previewNickname(input: input);
    return (name: result.name, tooLong: result.tooLong);
  }

  /// Submit [name] on a native worker and return a handle or null on rejection.
  @override
  Future<Registration?> register(String name) async {
    final session = await api.enroll(name: name);
    return session == null ? null : _NativeSession(session);
  }

  /// Submit [words] to Rust and return the recovered session or null without creating a fallback account.
  @override
  Future<AccountSession?> restore(String words) async {
    final session = await api.restoreAccount(words: words);
    return session == null ? null : _NativeSession(session);
  }
}

/// Return lowercase, zero-padded hexadecimal for public identifier [bytes].
String _hex(List<int> bytes) =>
    bytes.map((byte) => byte.toRadixString(16).padLeft(2, '0')).join();

/// Keep generated types and public identifier formatting out of the widget tree.
final class _NativeSession implements Registration, DeviceSession {
  /// Take ownership of the native [_session] until this route is disposed.
  const _NativeSession(this._session);

  /// Sole owner of the opaque device handle.
  final api.Enrollment _session;

  /// Return the account identifier without revealing private material.
  @override
  String get accountId => _hex(_session.accountId());

  /// Return the independent public signing key of this device.
  @override
  String get journalId => _hex(_session.journalId());

  /// Return the pending phrase for immediate review or null after confirmation.
  @override
  String? reveal() => _session.reveal();

  /// Return the confirmed public key in lowercase hexadecimal once, then null.
  @override
  String? confirm() {
    final account = _session.confirm();
    return account == null ? null : _hex(account);
  }

  /// Save the live device under [slot] and return the native success flag.
  @override
  Future<bool> rememberDevice(String slot) =>
      _session.rememberDevice(slot: slot);

  /// Remove this device from [slot] and return whether the operation succeeded.
  @override
  Future<bool> forgetDevice(String slot) => _session.forgetDevice(slot: slot);

  /// Release the native device and any unconfirmed backup.
  @override
  void dispose() => _session.dispose();
}
