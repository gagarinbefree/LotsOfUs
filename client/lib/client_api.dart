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

/// Public snapshot of all verified LOT records and the current device checkpoint.
/// Counts and sequence numbers are decimal strings, preserving the unsigned 64-bit range.
typedef ArchiveSnapshot = ({
  String indexed,
  String rejected,
  String incomplete,
  String duplicates,
  String conflicts,
  String chain,
  String? tipNumber,
  int? tipTimestamp,
  Uint8List? tipHash,
});

/// Report a fixed archive failure without any private path or block data.
final class ArchiveException implements Exception {
  /// Retain the public API [code] for error handling.
  const ArchiveException(this.code);

  /// A fixed archive error classification.
  final String code;
}

/// Optional local LOT operations on an account session. Disposal releases the lock.
abstract interface class ArchiveSession implements AccountSession {
  /// Open absolute [root] and return the verified snapshot or throw [ArchiveException].
  Future<ArchiveSnapshot> openArchive(String root);

  /// Return the last scan plus subsequent imports or throw when closed.
  Future<ArchiveSnapshot> archiveStatus();

  /// Verify [block] and return stored or duplicate, throwing on conflict or invalid input.
  Future<String> importBlock(Uint8List block);

  /// Return signed bytes from [journal] at [number], null for absence or expiry, or an access error.
  Future<Uint8List?> readBlock(Uint8List journal, BigInt number);

  /// Release the directory lock without deleting data. Throw when already closed.
  Future<void> closeArchive();
}

/// One authenticated participant message. Keep the text out of diagnostics.
typedef ChatMessage = ({
  String journalId,
  String number,
  String accountId,
  String nickname,
  int timestamp,
  bool outgoing,
  String text,
  String cursor,
});

/// A stable local rule with its account, group or mode target.
typedef InboxRule = ({String kind, String target});

/// Summary of the device inbox and available local controls.
typedef InboxSnapshot = ({
  List<ChatPeer> chats,
  List<ChatPeer> requests,
  List<String> actions,
  List<InboxRule> rules,
});

/// Read-only access to the native inbox.
abstract interface class InboxSession {
  /// Return the current view without receipts or throw an archive failure.
  Future<InboxSnapshot> inbox();
}

/// Return the classified view of [session]. Legacy and portable sessions only
/// expose a conversation list. Never fall back after a native read error.
Future<InboxSnapshot> loadInbox(MessagingSession session) async {
  if (session case final InboxSession inbox) return inbox.inbox();
  return (
    chats: await session.conversations(),
    requests: <ChatPeer>[],
    actions: <String>[],
    rules: <InboxRule>[],
  );
}

/// Public account, optional local card and latest readable activity.
typedef ChatPeer = ({
  String accountId,
  String? card,
  String? nickname,
  int? timestamp,
  int? unread,
});

/// The verified public account and independent, untrusted route suggestions.
typedef Invitation = ({String card, String accountId, List<String> peers});

/// Optional private draft persistence for native devices.
abstract interface class DraftSession {
  /// Return the saved text for [account], empty if absent, or throw a local error.
  Future<String> draft(String account);

  /// Replace [text] for [account] or clear it if empty. Complete after persistence.
  Future<void> setDraft(String account, String text);
}

/// Optional retained-history search using the current local archive.
abstract interface class SearchSession {
  /// Return up to [limit] local matches for [query] with [account] older than [before].
  Future<List<ChatMessage>> searchMessages(
    String account,
    String query, {
    String? before,
    int limit = 20,
  });
}

/// Explicit encrypted direct confirmations independent of local reading progress.
abstract interface class ReceiptSession {
  /// Return the subset of [cursors] with retained acknowledgements for [account].
  Future<List<String>> receipts(String account, List<String> cursors);

  /// Confirm incoming [cursor] using optional [nickname] after recovery.
  /// Return false for a retained duplicate. Propagate public send failures.
  Future<bool> acknowledge(String cursor, {String? nickname});
}

/// Device-local acknowledgment of incoming pages without remote read receipts.
abstract interface class ReadingSession {
  /// Mark incoming [cursors] from [account] and complete on local persistence.
  Future<void> markRead(String account, List<String> cursors);
}

/// Private code and verified recipient for a separate sharing decision.
typedef PrivateCode = ({String text, String accountId});

/// Optional native capability for recipient-bound contact codes.
abstract interface class PrivateInvitationSession {
  /// Return a fresh private invitation for [card] or throw on invalid input.
  Future<PrivateCode> createPrivateInvitation(String card);

  /// Return the verified issuer in [text] without saving or throw on rejection.
  Future<String> previewPrivateInvitation(String text);

  /// Save the verified [text] for [expectedId] only and return the saved account ID.
  Future<String> acceptPrivateInvitation(String text, String expectedId);
}

/// Native invitation operations with no storage or connection side effects.
abstract interface class InvitationSession {
  /// Return the local contact invitation for optional [peers] or throw on invalid addresses.
  Future<String> createInvitation(List<String> peers);

  /// Verify [text] and return its public preview or throw a fixed archive error.
  Future<Invitation> previewInvitation(String text);
}

/// Full group identity, including this device's account in the canonical roster.
typedef ChatGroup = ({String name, List<String> members});

/// Local progress for an authenticated roster and its private draft key.
typedef GroupActivity = ({ChatGroup group, String localId, int? unread});

/// Optional device-local group activity without remote read receipts.
abstract interface class GroupActivitySession {
  /// Return verified groups with local counters in activity order or an archive error.
  Future<List<GroupActivity>> groupActivity();
}

/// Native group operations. A failed send may already have written some copies.
abstract interface class GroupSession
    implements MessagingSession, AccountSession {
  /// Return distinct group identities in latest activity order or throw an archive error.
  Future<List<ChatGroup>> groups();

  /// Return up to [limit] messages for [group] before [before], newest first.
  Future<List<ChatMessage>> groupMessages(
    ChatGroup group, {
    String? before,
    int limit = 20,
  });

  /// Commit [text] to [group] with optional [nickname] and return the copy count.
  /// Never retry an uncertain archive failure without reviewing local history.
  Future<int> sendGroup(ChatGroup group, String text, {String? nickname});
}

/// Local participant operations through Client API 1.3. All failures are [ArchiveException].
abstract interface class MessagingSession {
  /// Return this device's public contact card for intentional sharing.
  Future<String> contactCard();

  /// Authenticate [card] and return the account ID. Persist only with explicit [save].
  Future<String> verifyCard(String card, {bool save = false});

  /// Commit [text] to [card] using an optional [nickname] and return the saved record.
  Future<ChatMessage> sendMessage(String card, String text, {String? nickname});

  /// Return participant text for [journal] at [number], or null if unavailable.
  Future<ChatMessage?> readMessage(String journal, String number);

  /// Return up to [limit] messages with [account] strictly older than [before].
  Future<List<ChatMessage>> listMessages(
    String account, {
    String? before,
    int limit = 20,
  });

  /// Return local contacts and conversations, most recent first.
  Future<List<ChatPeer>> conversations();
}

/// Temporary messaging through user-selected LOT files without platform storage.
abstract interface class PortableSession
    implements AccountSession, MessagingSession {
  /// Pick and verify one complete segment. Return its new record count, null on
  /// cancellation or throw [ArchiveException] without exposing file contents.
  Future<int?> importLot();

  /// Offer the readable record at [journal] and [number] as a LOT file.
  /// Throw [ArchiveException] if access or download preparation fails.
  void downloadLot(String journal, String number);
}

/// Public listener state and currently authenticated transport connections.
typedef NetworkSnapshot = ({bool running, List<String> addresses, int peers});

/// Opt-in network controls on an open archive. Errors use [ArchiveException].
abstract interface class NetworkSession {
  /// Bind [listen] or ephemeral loopback and return the active listener state.
  Future<NetworkSnapshot> startNetwork({String? listen});

  /// Return bound addresses and the number of connected peers.
  Future<NetworkSnapshot> networkStatus();

  /// Finish when a dial to [address] is queued. Connection success is asynchronous.
  Future<void> dial(String address);

  /// Finish when the listener and connections have closed, keeping local history open.
  Future<void> stopNetwork();
}

/// Public transport identity and session flags without remote addresses.
typedef PeerState = ({
  String id,
  bool connected,
  bool pinned,
  List<String> routes,
});

/// Session counters as decimal strings and live counts as integers.
typedef NetworkActivity = ({
  bool running,
  int connected,
  int waiting,
  int active,
  String? lastSuccess,
  String? lastError,
  String receivedBlocks,
  String sentBlocks,
  String sentBytes,
  String receivedBytes,
  String retries,
  List<PeerState> peers,
});

/// Optional Client API 1.10 offline address book for a single account and archive.
abstract interface class TrustedPeerSession {
  /// Return saved direct endpoints without starting a connection.
  Future<List<String>> savedPeers();

  /// Replace all trusted [peers] while stopped. Return the list or throw [ArchiveException].
  Future<List<String>> setSavedPeers(List<String> peers);
}

/// Device-local launch consent, independent of saving the address book.
abstract interface class StartupSession implements TrustedPeerSession {
  /// Return the exact approved list, empty if disabled, or throw an archive error.
  Future<List<String>> startupPeers();

  /// Approve the reviewed [peers] or revoke with an empty list. Return the grant.
  Future<List<String>> setStartupPeers(List<String> peers);
}

/// Optional Client API 1.9 diagnostics.
abstract interface class NetworkMonitor {
  /// Return listener activity or throw an archive or worker error.
  Future<NetworkActivity> networkActivity();
}

/// Optional native support for multiple pinned routes to one destination.
abstract interface class RouteSession {
  /// Replace one destination's routes with [peers] and complete on acceptance.
  Future<void> connectRoutes(List<String> peers);
}

/// Optional early retry for an existing network session.
abstract interface class NetworkRefresh {
  /// Complete when the listener accepts the hint or throw a fixed network error.
  Future<void> refreshNetwork();
}

/// Optional Client API 1.5 capability for explicit session-scoped retries.
abstract interface class ReconnectSession implements NetworkSession {
  /// Schedule [address] and retry this transport ID until the listener stops.
  /// Complete on acceptance or throw a fixed [ArchiveException].
  Future<void> connect(String address);
}

/// Optional API 1.6 startup controls for explicitly selected discovery and peers.
abstract interface class BootstrapSession implements ReconnectSession {
  /// Start on [listen] with [discover] controlling local announcements. Retry
  /// [peers] until stopped. Return the bound snapshot or throw [ArchiveException].
  Future<NetworkSnapshot> bootstrap({
    required String? listen,
    required bool discover,
    required List<String> peers,
  });
}

/// Optional API 1.21 peer discovery without account lookups.
abstract interface class DirectorySession implements NetworkSession {
  /// Start [listen] with [peers] as seeds and return the snapshot or a public error.
  Future<NetworkSnapshot> discover({
    required String? listen,
    required List<String> peers,
  });
}

/// Explicit, session-only public reachability probing through approved relays.
abstract interface class TraversalSession implements RelaySession {
  /// Start [listen] using [peers] for AutoNAT and circuits. Return local status or a public error.
  Future<NetworkSnapshot> traverse({
    required String? listen,
    required List<String> peers,
  });
}

/// Optional API 1.7 transport using a single approved Circuit Relay v2 endpoint.
abstract interface class RelaySession implements BootstrapSession {
  /// Start at [listen] and request a reservation from [address]. Return the
  /// local snapshot. Poll status for a circuit address after the relay accepts.
  Future<NetworkSnapshot> relay({
    required String? listen,
    required String address,
  });
}

/// Public retention choice and counts for one local cleanup pass.
typedef HistoryReport = ({String days, String removed, String preserved});

/// Optional Client API 1.5 controls for the local archive lifetime.
abstract interface class HistorySession {
  /// Return the current canonical day count or all without deleting files.
  Future<String> historyDays();

  /// Apply confirmed [days] and return cleanup counts or throw [ArchiveException].
  Future<HistoryReport> setHistory(String days);

  /// Enforce the persisted policy and return counts for this pass or throw [ArchiveException].
  Future<HistoryReport> maintainHistory();
}
