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
Future<NicknameValidator?> openNativeCore({String? libraryPath}) async {
  try {
    final path =
        libraryPath ??
        packagedLibraryPath(
          executable: Platform.resolvedExecutable,
          windows: Platform.isWindows,
        );
    await RustLib.init(externalLibrary: ExternalLibrary.open(path));
    return const _RustValidator();
  } on Object {
    return null;
  }
}

/// Keep the generated DTO private to the infrastructure adapter.
final class _RustValidator implements NicknameValidator {
  /// Create a stateless adapter for the already initialized library.
  const _RustValidator();

  /// Pass [input] unchanged to Rust and return the two editor fields.
  @override
  NicknameResult check(String input) {
    final result = api.previewNickname(input: input);
    return (name: result.name, tooLong: result.tooLong);
  }
}
