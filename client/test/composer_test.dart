import 'dart:async';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:lotsofus/client_api.dart';
import 'package:lotsofus/composer.dart';

/// Hold the initial read and a write until a newer edit or send occurs.
final class _Store implements DraftSession {
  final load = Completer<String>();
  final write = Completer<void>();
  final values = <String>[];

  /// Return the delayed historical text for [account].
  @override
  Future<String> draft(String account) => load.future;

  /// Save [text] for [account] after the pending write or throw a local failure.
  @override
  Future<void> setDraft(String account, String text) async {
    if (text == 'failed') throw const ArchiveException('ARCHIVE_UNAVAILABLE');
    await write.future;
    values.add(text);
  }
}

/// Exercise late results and serialization using only transient local fixtures.
void main() {
  // Advance simulated time with tester and enforce last-edit wins after a successful send.
  testWidgets('Late reads and writes cannot restore a sent draft', (
    tester,
  ) async {
    final store = _Store();
    final errors = <bool>[];
    final writer = DraftWriter(store, 'account', errors.add);
    final field = TextEditingController(text: 'new');
    final pending = writer.restore(field);
    writer.changed('n');
    writer.changed('new');
    store.load.complete('old');
    await pending;
    expect(field.text, 'new');
    await tester.pump(const Duration(milliseconds: 500));
    final cleared = writer.clear();
    store.write.complete();
    await cleared;
    expect(store.values, ['new', '']);
    writer.changed('failed');
    await tester.pump(const Duration(milliseconds: 500));
    expect(errors.last, isTrue);
    writer.dispose();
    field.dispose();
  });
}
