import 'dart:io';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

import 'nickname.dart';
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
Future<AccountCore?> openNativeCore({String? libraryPath}) async {
  try {
    final path =
        libraryPath ??
        packagedLibraryPath(
          executable: Platform.resolvedExecutable,
          windows: Platform.isWindows,
        );
    await RustLib.init(externalLibrary: ExternalLibrary.open(path));
    return const _RustCore();
  } on Object {
    return null;
  }
}

/// Keep the generated DTO private to the infrastructure adapter.
final class _RustCore implements AccountCore {
  /// Create a stateless adapter for the already initialized library.
  const _RustCore();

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
    return session == null ? null : _NativeRegistration(session);
  }
}

/// Keep generated types and public identifier formatting out of the widget tree.
final class _NativeRegistration implements Registration {
  /// Take ownership of the native [_session] until this route is disposed.
  const _NativeRegistration(this._session);

  /// Sole owner of the opaque device handle.
  final api.Enrollment _session;

  /// Return the pending phrase for immediate review or null after confirmation.
  @override
  String? reveal() => _session.reveal();

  /// Return the confirmed public key in lowercase hexadecimal once, then null.
  @override
  String? confirm() => _session
      .confirm()
      ?.map((byte) => byte.toRadixString(16).padLeft(2, '0'))
      .join();

  /// Release the native device and any unconfirmed backup.
  @override
  void dispose() => _session.dispose();
}
