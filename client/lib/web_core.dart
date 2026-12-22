import 'dart:convert';
import 'dart:js_interop';
import 'dart:typed_data';

import 'client_api.dart';

/// Return the API version compiled into the loaded WebAssembly module.
@JS('lots.api.version')
external String _version();

/// Return the public preview for [input] as a JSON object.
@JS('lots.api.preview')
external String _preview(String input);

/// Return the signed name in [bytes] or throw on invalid authentication.
@JS('lots.api.verified_nickname')
external String _verified(JSUint8Array bytes);

/// Return a new pending device for [name] or throw a fixed API error.
@JS('lots.api.BrowserSession.register')
external _Handle _register(String name);

/// Restore [words] into a fresh journal without persisting the phrase.
@JS('lots.api.BrowserSession.restore')
external _Handle _restore(String words);

/// Return selected LOT bytes, null on cancellation or a fixed size error.
@JS('lots.pick')
external JSPromise<JSUint8Array?> _pick();

/// Offer [bytes] under [name] without sending them to any server.
@JS('lots.download')
external void _download(JSUint8Array bytes, String name);

/// Typed binding to the public WebAssembly session without any engine fields.
extension type _Handle._(JSObject _) implements JSObject {
  /// Return the public identity shared by this account's journals.
  @JS('account_id')
  external String accountId();

  /// Return the signing key for the current temporary device.
  @JS('journal_id')
  external String journalId();

  /// Return the pending backup for an explicit, one-time confirmation flow.
  external String reveal();

  /// Discard the pending backup and return its public account ID.
  external String confirm();

  /// Return the signed public contact binding.
  external String card();

  /// Verify [card] and return its ID, keeping it in RAM only when [save].
  external String verify(String card, bool save);

  /// Send [text] to [card] at UTC [time] with optional [name]. Return JSON.
  external String send(String card, String text, String? name, int time);

  /// Return a JSON record at [journal] and [number], or JSON null.
  external String read(String journal, String number);

  /// Return JSON for [limit] messages with [account] older than [before].
  external String list(String account, String? before, int limit);

  /// Return a JSON list of participants and saved public cards.
  external String conversations();

  /// Verify [bytes] as a complete segment and return the new record count.
  @JS('import_lot')
  external int importLot(JSUint8Array bytes);

  /// Return a LOT file for the readable [journal] and [number] position.
  @JS('export_lot')
  external JSUint8Array exportLot(String journal, String number);

  /// Drop the opaque handle, its credentials and in-memory records.
  external void free();
}

/// Return the compatible client initialized by the application shell.
/// Complete with null when the browser engine failed to load.
Future<ClientApi?> openNativeCore() async {
  try {
    const client = _WebClient();
    return client.version.startsWith('1.') ? client : null;
  } on Object {
    return null;
  }
}

/// Parse public [json] as an API object or reject an unexpected result shape.
Map<String, Object?> _object(String json) =>
    jsonDecode(json) as Map<String, Object?>;

/// Map the [raw] response to a participant message without logging its fields.
ChatMessage _message(Object? raw) {
  final row = raw as Map<String, Object?>;
  return (
    accountId: row['accountId']! as String,
    journalId: row['journalId']! as String,
    number: row['number']! as String,
    nickname: row['nickname']! as String,
    timestamp: row['timestamp']! as int,
    outgoing: row['outgoing']! as bool,
    text: row['text']! as String,
    cursor: row['cursor']! as String,
  );
}

/// Map a verified [raw] contact or thread into a public chat summary.
ChatPeer _peer(Object? raw) {
  final row = raw as Map<String, Object?>;
  return (
    accountId: row['accountId']! as String,
    card: row['card'] as String?,
    nickname: row['nickname'] as String?,
    timestamp: row['timestamp'] as int?,
    unread: null,
  );
}

/// Translate a synchronous [operation] into its value or a public API error.
T _call<T>(T Function() operation) {
  try {
    return operation();
  } on Object catch (error) {
    const codes = {
      'INVALID_NICKNAME',
      'INVALID_CARD',
      'INVALID_TEXT',
      'INVALID_PARAMS',
      'CLOCK_ERROR',
      'INVALID_BLOCK',
      'BACKUP_PENDING',
      'BLOCK_CONFLICT',
    };
    final code = error.toString();
    throw ArchiveException(codes.contains(code) ? code : 'ARCHIVE_UNAVAILABLE');
  }
}

/// Browser capabilities expose only a disposable account, never OS storage.
final class _WebClient implements ClientApi {
  /// Attach to the initialized public module without opening any account.
  const _WebClient();

  /// Return the loaded Client API version.
  @override
  String get version => _version();

  /// Return null for every [slot]. The web client has no device store.
  @override
  Future<AccountSession?> resumeDevice(String slot) async => null;

  /// Return the Rust-validated editor preview for [input].
  @override
  NicknameResult check(String input) {
    final row = _object(_preview(input));
    return (name: row['name']! as String, tooLong: row['tooLong']! as bool);
  }

  /// Verify [records] in order and stop at the first invalid block.
  @override
  Stream<String> verifiedNicknames(List<Uint8List> records) async* {
    for (final record in records) {
      try {
        yield _verified(record.toJS);
      } on Object {
        throw const InvalidBlock();
      }
    }
  }

  /// Register [name], returning its pending backup handle or null on error.
  @override
  Future<Registration?> register(String name) async {
    try {
      return _WebSession(_register(name));
    } on Object {
      return null;
    }
  }

  /// Recover [words], returning a new journal or null on rejection.
  @override
  Future<AccountSession?> restore(String words) async {
    try {
      return _WebSession(_restore(words));
    } on Object {
      return null;
    }
  }
}

/// Own a single Rust device until the user leaves the temporary session.
final class _WebSession implements Registration, PortableSession {
  /// Take ownership of [_handle] without copying key material into Dart.
  _WebSession(this._handle);

  /// Private reference to the WebAssembly session.
  final _Handle _handle;

  /// Reject a file result delivered after the account was released.
  bool _closed = false;

  /// Return this account's public ID.
  @override
  String get accountId => _handle.accountId();

  /// Return the public ID of this tab's journal.
  @override
  String get journalId => _handle.journalId();

  /// Return the pending phrase for immediate display or null after backup.
  @override
  String? reveal() {
    try {
      return _handle.reveal();
    } on Object {
      return null;
    }
  }

  /// Discard the pending backup and return the account ID once.
  @override
  String? confirm() {
    try {
      return _handle.confirm();
    } on Object {
      return null;
    }
  }

  /// Return the public card for explicit sharing.
  @override
  Future<String> contactCard() async => _call(() => _handle.card());

  /// Verify [card] and return its ID, storing it in this tab only on [save].
  @override
  Future<String> verifyCard(String card, {bool save = false}) async =>
      _call(() => _handle.verify(card, save));

  /// Send [text] to [card] using optional [nickname] and return its local row.
  @override
  Future<ChatMessage> sendMessage(
    String card,
    String text, {
    String? nickname,
  }) async {
    final now = DateTime.now().millisecondsSinceEpoch ~/ 1000;
    final row = _call(() => _handle.send(card, text, nickname, now));
    return _message(_object(row));
  }

  /// Return participant text for [journal] and [number], or null if absent.
  @override
  Future<ChatMessage?> readMessage(String journal, String number) async {
    final Object? row = jsonDecode(_call(() => _handle.read(journal, number)));
    return row == null ? null : _message(row);
  }

  /// Return at most [limit] rows with [account] before cursor [before].
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async {
    final json = _call(() => _handle.list(account, before, limit));
    return (jsonDecode(json) as List<Object?>).map(_message).toList();
  }

  /// Return the visible contacts and readable threads in activity order.
  @override
  Future<List<ChatPeer>> conversations() async {
    final json = _call(() => _handle.conversations());
    return (jsonDecode(json) as List<Object?>).map(_peer).toList();
  }

  /// Verify one selected file and return the new count or null on cancellation.
  @override
  Future<int?> importLot() async {
    try {
      final bytes = await _pick().toDart;
      if (_closed || bytes == null) return null;
      return _handle.importLot(bytes);
    } on Object {
      throw const ArchiveException('INVALID_BLOCK');
    }
  }

  /// Download the signed message at [journal] and [number] with a public name.
  @override
  void downloadLot(String journal, String number) {
    final bytes = _call(() => _handle.exportLot(journal, number));
    _download(bytes, 'LotsOfUs-${journal.substring(0, 12)}-$number.lot');
  }

  /// Drop keys and volatile data exactly once when leaving the account.
  @override
  void dispose() {
    if (_closed) return;
    _closed = true;
    _handle.free();
  }
}
