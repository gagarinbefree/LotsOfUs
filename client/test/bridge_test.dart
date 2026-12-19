import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge.dart'
    show AnyhowException;
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/native_core.dart';
import 'package:lotsofus/src/rust/api.dart';
import 'package:material_ui/material_ui.dart';

/// Return bytes from the public interoperability vector or fail on invalid fixture data.
Uint8List _record() {
  final vectors = jsonDecode(
    File('../interop/vectors.json').readAsStringSync(),
  ) as Map<String, dynamic>;
  final hex = vectors['bobToAliceHex'] as String;
  return Uint8List.fromList([
    for (var i = 0; i < hex.length; i += 2)
      int.parse(hex.substring(i, i + 2), radix: 16),
  ]);
}

/// Register native data, error and cancellation checks with the Flutter test runner.
void main() {
  // Resolve only after loading a real host library. Never substitute a mock.
  setUpAll(() async {
    final path =
        Platform.environment['LOTSOFUS_TEST_LIBRARY'] ??
        File(
          'rust/target/debug/${Platform.isWindows ? "lotsofus_bridge.dll" : "liblotsofus_bridge.so"}',
        ).absolute.path;
    expect(await openNativeCore(libraryPath: path), isNotNull);
  });

  // Resolve library names for both targets and verify a missing file fails closed.
  test(
    'The loader selects a packaged library and rejects missing files',
    () async {
      final path = File('dist/lotsofus.exe').absolute.path;
      expect(
        packagedLibraryPath(executable: path, windows: true),
        File('dist/lotsofus_bridge.dll').absolute.uri.toFilePath(),
      );
      expect(
        packagedLibraryPath(executable: path, windows: false),
        'liblotsofus_bridge.so',
      );
      expect(
        await openNativeCore(
          libraryPath: File('missing-library').absolute.path,
        ),
        isNull,
      );
    },
  );

  // Pass binary records to Rust and finish after verifying both success and failure.
  test('Authenticates a public block and rejects modified bytes', () async {
    final record = _record();
    expect(await verifiedNicknames(records: [record]).toList(), ['Борис']);
    record[record.length - 1] ^= 1;
    await expectLater(
      verifiedNicknames(records: [record]),
      emitsInOrder([
        emitsError(
          isA<AnyhowException>().having(
            (error) => error.message,
            'message',
            'Invalid signed block',
          ),
        ),
        emitsDone,
      ]),
    );
  });

  // Use tester to dispose a subscribed screen and resolve once its stream has been canceled.
  testWidgets('Closing a screen cancels its native subscription', (
    tester,
  ) async {
    var canceled = false;
    final records = List.filled(12, _record());
    final stream = verifiedNicknames(records: records).asBroadcastStream(
      onCancel: (subscription) {
        canceled = true;
        unawaited(subscription.cancel());
      },
    );
    await tester.pumpWidget(
      StreamBuilder<String>(
        stream: stream,
        builder: (context, snapshot) => const SizedBox.shrink(),
      ),
    );
    expect(canceled, isFalse);
    await tester.pumpWidget(const SizedBox.shrink());
    expect(canceled, isTrue);
  });
}
