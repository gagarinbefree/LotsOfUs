import 'dart:async';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter_rust_bridge/flutter_rust_bridge_for_generated.dart'
    show ExternalLibrary;

import 'client_api.dart';
import 'discovery.dart';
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
final class _NativeSession
    implements
        Registration,
        DeviceSession,
        ArchiveSession,
        GroupSession,
        GroupActivitySession,
        InboxSession,
        InvitationSession,
        PrivateInvitationSession,
        HistorySession,
        NetworkMonitor,
        DraftSession,
        SearchSession,
        ReadingSession,
        ReceiptSession,
        RouteSession,
        NetworkRefresh,
        StartupSession,
        DirectorySession,
        TraversalSession {
  /// Take ownership of the native [_session] until this route is disposed.
  _NativeSession(this._session);

  /// OS multicast capability tied to the lifetime of this native listener.
  final _discovery = Platform.isAndroid ? DiscoveryLease.android() : null;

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

  /// Await [operation] and return its value or a path-free public archive error.
  Future<T> _archive<T>(Future<T> operation) async {
    try {
      return await operation;
    } on Object catch (error) {
      const known = {
        'BACKUP_PENDING',
        'ARCHIVE_OPEN',
        'ARCHIVE_CLOSED',
        'ARCHIVE_BUSY',
        'INVALID_PARAMS',
        'INVALID_BLOCK',
        'BLOCK_EXPIRED',
        'BLOCK_CONFLICT',
        'INVALID_CARD',
        'INVALID_TEXT',
        'INVALID_NICKNAME',
        'UNSAFE_JOURNAL',
        'CLOCK_ERROR',
        'NETWORK_STOPPED',
        'NETWORK_RUNNING',
        'NETWORK_UNAVAILABLE',
        'INVALID_ADDRESS',
      };
      throw ArchiveException(
        error is String && known.contains(error)
            ? error
            : 'ARCHIVE_UNAVAILABLE',
      );
    }
  }

  /// Convert the generated [view] into a public snapshot without exposing bindings.
  ArchiveSnapshot _snapshot(api.ArchiveView view) => (
    indexed: view.indexed,
    rejected: view.rejected,
    incomplete: view.incomplete,
    duplicates: view.duplicates,
    conflicts: view.conflicts,
    chain: view.chain,
    tipNumber: view.tipNumber,
    tipTimestamp: view.tipTimestamp,
    tipHash: view.tipHash,
  );

  /// Return the verified summary for [root] after locking and scanning the directory.
  @override
  Future<ArchiveSnapshot> openArchive(String root) async =>
      _snapshot(await _archive(_session.openArchive(root: root)));

  /// Return the current counters and journal state or an access error.
  @override
  Future<ArchiveSnapshot> archiveStatus() async =>
      _snapshot(await _archive(_session.archiveStatus()));

  /// Return the native insertion outcome for [block] or a fixed validation error.
  @override
  Future<String> importBlock(Uint8List block) =>
      _archive(_session.importBlock(block: block));

  /// Return signed bytes from [journal] at [number] or null when absent or expired.
  @override
  Future<Uint8List?> readBlock(Uint8List journal, BigInt number) =>
      _archive(_session.readBlock(journal: journal, number: number.toString()));

  /// Finish after releasing the native archive lock or report an already closed archive.
  @override
  Future<void> closeArchive() async {
    await _archive(_session.closeArchive());
    await _discovery?.release();
  }

  /// Return the local choice without changing the saved preference.
  @override
  Future<String> historyDays() => _archive(_session.historyDays());

  /// Convert [view] into a public report with exact decimal counters.
  HistoryReport _history(api.HistoryView view) =>
      (days: view.days, removed: view.removed, preserved: view.preserved);

  /// Apply confirmed [days] and return the resulting local cleanup counts.
  @override
  Future<HistoryReport> setHistory(String days) async =>
      _history(await _archive(_session.setHistory(days: days)));

  /// Apply the saved policy and return this pass's cleanup counts.
  @override
  Future<HistoryReport> maintainHistory() async =>
      _history(await _archive(_session.maintainHistory()));

  /// Map public [view] into a network snapshot independent of the bindings.
  NetworkSnapshot _network(api.NetworkView view) =>
      (running: view.running, addresses: view.addresses, peers: view.peers);

  /// Start at optional [listen] and return the first endpoint snapshot.
  @override
  Future<NetworkSnapshot> startNetwork({String? listen}) async =>
      _network(await _archive(_session.startNetwork(listen: listen)));

  /// Bind [listen] and schedule [peers] with optional [discover] consent.
  /// Return the bound snapshot or a public listener error.
  @override
  Future<NetworkSnapshot> bootstrap({
    required String? listen,
    required bool discover,
    required List<String> peers,
  }) async {
    /// Return the listener state after the public network operation completes.
    Future<NetworkSnapshot> bind() async => _network(
      await _archive(
        _session.bootstrap(listen: listen, discover: discover, peers: peers),
      ),
    );
    final lease = _discovery;
    return discover && lease != null ? lease.start(bind) : bind();
  }

  /// Start discovery on [listen] with initial [peers]. Return the snapshot or a public network error.
  @override
  Future<NetworkSnapshot> discover({
    required String? listen,
    required List<String> peers,
  }) async =>
      _network(await _archive(_session.discover(listen: listen, peers: peers)));

  /// Start AutoNAT on [listen] with [peers]. Return the listener state or a public failure.
  @override
  Future<NetworkSnapshot> traverse({
    required String? listen,
    required List<String> peers,
  }) async =>
      _network(await _archive(_session.traverse(listen: listen, peers: peers)));

  /// Bind [listen] and request a reservation at [address]. Complete with
  /// local endpoints or propagate a public network error.
  @override
  Future<NetworkSnapshot> relay({
    required String? listen,
    required String address,
  }) async => _network(
    await _archive(_session.relay(listen: listen, address: address)),
  );

  /// Return the approved launch addresses without dialing.
  @override
  Future<List<String>> startupPeers() => _archive(_session.startupPeers());

  /// Persist consent to [peers] and return the validated grant or a fixed failure.
  @override
  Future<List<String>> setStartupPeers(List<String> peers) =>
      _archive(_session.setStartupPeers(peers: peers));

  /// Return the account's verified address list without enabling the network.
  @override
  Future<List<String>> savedPeers() => _archive(_session.savedPeers());

  /// Persist confirmed [peers] and return the validated list or a fixed failure.
  @override
  Future<List<String>> setSavedPeers(List<String> peers) =>
      _archive(_session.setSavedPeers(peers: peers));

  /// Return public listener counters and transport flags or propagate an archive error.
  @override
  Future<NetworkActivity> networkActivity() async {
    final v = await _archive(_session.networkActivity());
    return (
      running: v.running,
      connected: v.connected,
      waiting: v.waiting,
      active: v.active,
      lastSuccess: v.lastSuccess,
      lastError: v.lastError,
      receivedBlocks: v.receivedBlocks,
      sentBlocks: v.sentBlocks,
      receivedBytes: v.receivedBytes,
      sentBytes: v.sentBytes,
      retries: v.retries,
      peers: v.peers
          .map(
            (p) => (
              id: p.id,
              connected: p.connected,
              pinned: p.pinned,
              routes: p.routes,
            ),
          )
          .toList(),
    );
  }

  /// Complete when [peers] are pinned together or throw a fixed network error.
  @override
  Future<void> connectRoutes(List<String> peers) =>
      _archive(_session.connectRoutes(peers: peers));

  /// Return the saved draft for [account] or throw a fixed local error.
  @override
  Future<String> draft(String account) =>
      _archive(_session.draft(account: account));

  /// Store [text] for [account] and complete on persistence or throw a local error.
  @override
  Future<void> setDraft(String account, String text) =>
      _archive(_session.setDraft(account: account, text: text));

  /// Return up to [limit] retained matches for [query] with [account] before [before].
  @override
  Future<List<ChatMessage>> searchMessages(
    String account,
    String query, {
    String? before,
    int limit = 20,
  }) async => (await _archive(
    _session.searchMessages(
      account: account,
      query: query,
      before: before,
      limit: limit,
    ),
  )).map(_chat).toList();

  /// Return the acknowledged subset of [cursors] for [account] or an archive error.
  @override
  Future<List<String>> receipts(String account, List<String> cursors) =>
      _archive(_session.receipts(account: account, cursors: cursors));

  /// Submit an explicit confirmation for [cursor] with optional [nickname] and return whether created.
  @override
  Future<bool> acknowledge(String cursor, {String? nickname}) =>
      _archive(_session.acknowledge(cursor: cursor, nickname: nickname));

  /// Persist incoming [cursors] from [account] and complete or throw an archive error.
  @override
  Future<void> markRead(String account, List<String> cursors) =>
      _archive(_session.markRead(account: account, cursors: cursors));

  /// Complete after queuing a connectivity hint or throw a fixed network error.
  @override
  Future<void> refreshNetwork() async {
    await _archive(_session.refreshNetwork());
  }

  /// Return the latest listener and transport state.
  @override
  Future<NetworkSnapshot> networkStatus() async =>
      _network(await _archive(_session.networkStatus()));

  /// Finish after scheduling the supplied peer [address] or throw a fixed error.
  @override
  Future<void> dial(String address) =>
      _archive(_session.dial(address: address));

  /// Retain the pinned [address] until shutdown and complete after scheduling.
  @override
  Future<void> connect(String address) =>
      _archive(_session.connect(address: address));

  /// Wait for shutdown before the user can start a different listener.
  @override
  Future<void> stopNetwork() async {
    await _archive(_session.stopNetwork());
    await _discovery?.release();
  }

  /// Convert [row] into a public record without exposing generated types.
  ChatMessage _chat(api.ChatItem row) => (
    journalId: row.journalId,
    number: row.number,
    accountId: row.accountId,
    nickname: row.nickname,
    timestamp: row.timestamp,
    outgoing: row.outgoing,
    text: row.text,
    cursor: row.cursor,
  );

  /// Return the public binding of the active device for intentional sharing.
  @override
  Future<String> contactCard() => _archive(_session.contactCard());

  /// Return a fresh code for recipient [card] through the native API or a fixed failure.
  @override
  Future<PrivateCode> createPrivateInvitation(String card) async {
    final issued = await _archive(_session.createPrivateInvitation(card: card));
    return (text: issued.text, accountId: issued.accountId);
  }

  /// Return the sender ID after opening [text] for this device's account.
  @override
  Future<String> previewPrivateInvitation(String text) =>
      _archive(_session.previewPrivateInvitation(text: text));

  /// Submit reviewed [text] and [expectedId] to Core and return the saved account ID.
  @override
  Future<String> acceptPrivateInvitation(String text, String expectedId) =>
      _archive(
        _session.acceptPrivateInvitation(text: text, expectedId: expectedId),
      );

  /// Encode [peers] with the local contact and return the invitation or a fixed error.
  @override
  Future<String> createInvitation(List<String> peers) =>
      _archive(_session.createInvitation(peers: peers));

  /// Verify [text] offline and return a public preview without changing preferences.
  @override
  Future<Invitation> previewInvitation(String text) async {
    final view = await _archive(_session.previewInvitation(text: text));
    return (card: view.card, accountId: view.accountId, peers: view.peers);
  }

  /// Verify [card], persist only on [save], and return the authenticated ID.
  @override
  Future<String> verifyCard(String card, {bool save = false}) =>
      _archive(_session.verifyCard(card: card, save: save));

  /// Send [text] to [card] with optional [nickname] and return the signed local message.
  @override
  Future<ChatMessage> sendMessage(
    String card,
    String text, {
    String? nickname,
  }) async => _chat(
    await _archive(
      _session.sendMessage(card: card, text: text, nickname: nickname),
    ),
  );

  /// Return readable content in [journal] at [number] or null for an unavailable record.
  @override
  Future<ChatMessage?> readMessage(String journal, String number) async {
    final row = await _archive(
      _session.readMessage(journal: journal, number: number),
    );
    return row == null ? null : _chat(row);
  }

  /// Return at most [limit] messages with [account] older than [before].
  @override
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  }) async => (await _archive(
    _session.listMessages(account: account, before: before, limit: limit),
  )).map(_chat).toList();

  /// Return readable groups with their local draft keys and optional counters.
  @override
  Future<List<GroupActivity>> groupActivity() async => [
    for (final row in await _archive(_session.groupActivity()))
      (
        group: (name: row.name, members: row.members),
        localId: row.localId,
        unread: row.unread,
      ),
  ];

  /// Return authenticated group identities or a fixed archive failure.
  @override
  Future<List<ChatGroup>> groups() async => [
    for (final row in await _archive(_session.groups()))
      (name: row.name, members: row.members),
  ];

  /// Return up to [limit] bodies from [group] before [before] using the public API.
  @override
  Future<List<ChatMessage>> groupMessages(
    ChatGroup group, {
    String? before,
    int limit = 20,
  }) async => (await _archive(
    _session.groupMessages(
      name: group.name,
      members: group.members,
      before: before,
      limit: limit,
    ),
  )).map(_chat).toList();

  /// Commit [text] in [group] using optional [nickname] and return the copy count.
  @override
  Future<int> sendGroup(ChatGroup group, String text, {String? nickname}) =>
      _archive(
        _session.sendGroup(
          name: group.name,
          members: group.members,
          text: text,
          nickname: nickname,
        ),
      );

  /// Convert a public [peer] summary without applying additional filtering.
  ChatPeer _peer(api.ChatPeer peer) => (
    accountId: peer.accountId,
    card: peer.card,
    nickname: peer.nickname,
    timestamp: peer.timestamp,
    unread: peer.unread,
  );

  /// Return peer summaries mapped to the Dart client interface.
  @override
  Future<List<ChatPeer>> conversations() async =>
      (await _archive(_session.conversations())).map(_peer).toList();

  /// Return the native inbox and its device rules or a fixed archive failure.
  @override
  Future<InboxSnapshot> inbox() async {
    final result = await _archive(_session.inbox());
    return (
      chats: result.chats.map(_peer).toList(),
      requests: result.requests.map(_peer).toList(),
      actions: result.actions,
      rules: [
        for (final rule in result.rules) (kind: rule.kind, target: rule.target),
      ],
    );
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
  void dispose() {
    unawaited(_discovery?.release());
    _session.dispose();
  }
}
