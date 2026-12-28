import 'dart:async';
import 'dart:convert';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'composer.dart';
import 'message_search.dart';
import 'live_archive.dart';
import 'invitation.dart';
import 'inbox.dart';
import 'verification.dart';
import 'groups.dart';
import 'network_activity.dart';
import 'peer_exchange.dart';
import 'outbox.dart';
import 'l10n/generated/strings.dart';

/// Return a short visual reference to [id]. Verification always uses the complete account ID.
String _short(String id) =>
    '${id.substring(0, 8)}…${id.substring(id.length - 6)}';

/// Render Unix [seconds] in local time using the English resources of [context].
String _when(BuildContext context, int seconds) {
  final local = DateTime.fromMillisecondsSinceEpoch(seconds * 1000);
  final labels = MaterialLocalizations.of(context);
  return '${labels.formatMediumDate(local)} • ${labels.formatTimeOfDay(TimeOfDay.fromDateTime(local))}';
}

/// Choose whether to show the full recovery list, recent threads or saved cards.
enum PeerView {
  /// Display both recovered threads and contacts without activity.
  all,

  /// Include readable history even when the sender has no saved card.
  chats,

  /// Include only explicitly saved public cards, regardless of activity.
  contacts,
}

/// Filter active conversations locally without fetching plaintext or changing read state.
enum ChatFilter {
  /// Include all correspondents with visible activity.
  all,

  /// Only include a confirmed positive unread count.
  unread,

  /// Show activity from accounts with no saved card.
  unsaved,
}

/// Display local peer activity independently from whether a card has been saved.
class ConversationsPage extends StatefulWidget {
  /// Load [view] through [session]. Call [onNewChat] to choose a saved contact.
  /// Use [scanInvitation] to override the native camera on supported hosts.
  /// Use [key] to scope transient search input to the current destination.
  /// Restore [previousQuery] without opening the keyboard. Report edits through [onQuery].
  /// Apply [filter] and report changes through [onFilter] in the chats view.
  const ConversationsPage({
    required this.session,
    this.view = PeerView.all,
    this.filter = ChatFilter.all,
    this.onFilter,
    this.onNewChat,
    this.scanInvitation,
    this.previousQuery,
    this.onQuery,
    super.key,
  });

  /// Null means search was closed in this destination.
  final String? previousQuery;

  /// Report edits or an explicit close to the owning tab.
  final ValueChanged<String?>? onQuery;

  /// Optional camera adapter for hosts that provide their own scanner.
  final ScanInvitation? scanInvitation;

  /// Current local selection owned by the account's home page.
  final ChatFilter filter;

  /// Save the selected filter while switching destinations.
  final ValueChanged<ChatFilter>? onFilter;

  /// Peer subset for this destination.
  final PeerView view;

  /// Switch to the address book when starting a chat.
  final VoidCallback? onNewChat;

  /// Live session owned by the saved-device screen.
  final MessagingSession session;

  /// Return state scoped to this route.
  @override
  State<ConversationsPage> createState() => _ConversationsState();
}

/// Load local threads only while their account is active.
class _ConversationsState extends State<ConversationsPage>
    with LiveArchive<ConversationsPage> {
  /// Current asynchronous read, replaced after edits and retries.
  late Future<InboxSnapshot> _peers;
  String? _query;
  final _editor = TextEditingController();

  /// Store [query] for this tab, clearing it on an explicit search close.
  void _edit(String? query) {
    if (query == null) _editor.clear();
    widget.onQuery?.call(query);
    setState(() => _query = query);
  }

  /// Release the temporary search editor when leaving this tab.
  @override
  void dispose() {
    _editor.dispose();
    super.dispose();
  }

  /// Return whether [peer] belongs to this view and matches the local search.
  /// Match copies of public fields without changing stored names or cards.
  bool _matches(ChatPeer peer) {
    final included = switch (widget.view) {
      PeerView.all => true,
      PeerView.chats =>
        peer.timestamp != null &&
            switch (widget.filter) {
              ChatFilter.all => true,
              ChatFilter.unread => (peer.unread ?? 0) > 0,
              ChatFilter.unsaved => peer.card == null,
            },
      PeerView.contacts => peer.card != null,
    };
    final query = _query?.trim().toLowerCase() ?? '';
    return included &&
        (peer.accountId.contains(query) ||
            (peer.nickname?.toLowerCase().contains(query) ?? false));
  }

  /// Start the first authenticated read.
  @override
  void initState() {
    super.initState();
    _query = widget.previousQuery;
    _editor.text = _query ?? '';
    _peers = loadInbox(widget.session);
    watchArchive(widget.session, _updatePeers);
  }

  /// Replace the visible list after a successful read unless a newer action took over.
  /// Return false when the next timer tick should try again.
  Future<bool> _updatePeers() async {
    final previous = _peers;
    final rows = await loadInbox(widget.session);
    if (!archiveVisible || previous != _peers) return false;
    setState(() {
      _peers = Future.value(rows);
    });
    return true;
  }

  /// Request a fresh list after a successful change or manual retry.
  void _reload() => setState(() {
    _peers = loadInbox(widget.session);
  });

  /// Import one selected segment from [session] and refresh only on success.
  /// Complete silently on cancellation or show a fixed error on invalid data.
  Future<void> _import(PortableSession session) async {
    final t = Strings.of(context);
    String message;
    try {
      final count = await session.importLot();
      if (!mounted || count == null) return;
      _reload();
      message = t.importCount(count);
    } on Object {
      if (!mounted) return;
      message = t.importFailed;
    }
    final bar = SnackBar(content: Text(message));
    ScaffoldMessenger.of(context).showSnackBar(bar);
  }

  /// Show the public card and finish after an explicit copy or dismissal.
  Future<void> _share() async {
    final t = Strings.of(context);
    try {
      final card = await widget.session.contactCard();
      if (!mounted) return;
      final copy = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          scrollable: true,
          title: Text(t.myCard),
          content: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(t.cardInfo),
              const SizedBox(height: 16),
              SelectableText(
                card,
                style: const TextStyle(fontFamily: 'monospace', fontSize: 13),
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: Text(t.cancel),
            ),
            if (widget.session is InvitationSession)
              TextButton(
                onPressed: () => Navigator.pop(ctx, false),
                child: Text(t.createInvite),
              ),

            FilledButton.icon(
              onPressed: () => Navigator.pop(ctx, true),
              icon: const Icon(Icons.copy),
              label: Text(t.copyCard),
            ),
          ],
        ),
      );
      if (copy == false && mounted) {
        final done = await showDialog<bool>(
          context: context,
          builder: (_) =>
              InvitationComposer(widget.session as InvitationSession),
        );
        if (done == true && mounted) {
          ScaffoldMessenger.of(context)
              .showSnackBar(SnackBar(content: Text(t.inviteCopied)));
        }
        return;
      }

      if (copy != true) return;
      await Clipboard.setData(ClipboardData(text: card));
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(t.cardShared)));
      }
    } on Object {
      if (mounted) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(t.chatError)));
      }
    }
  }

  /// Present verification and refresh the list only after storage succeeds.
  Future<void> _add() async {
    final saved = await showDialog<bool>(
      context: context,
      builder: (_) =>
          _AddCard(widget.session, widget.scanInvitation ?? cameraScanner),
    );
    if (mounted && saved == true) _reload();
  }

  /// Show the thread for [peer] and refresh activity when the user returns.
  Future<void> _open(ChatPeer peer) async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(
        builder: (_) => _Thread(
          widget.session,
          peer,
          widget.scanInvitation ?? cameraScanner,
        ),
      ),
    );
    if (mounted) _reload();
  }

  /// Build a contact list with empty, loading and retry states in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    final contacts = widget.view == PeerView.contacts;
    final chats = widget.view == PeerView.chats;
    final searching = _query != null;
    return Scaffold(
      appBar: AppBar(
        automaticallyImplyLeading: widget.session is! PortableSession,
        title: searching
            ? TextField(
                controller: _editor,
                autofocus: widget.previousQuery == null,
                autocorrect: false,
                enableSuggestions: false,
                decoration: InputDecoration(
                  hintText: t.search,
                  border: InputBorder.none,
                ),
                onChanged: _edit,
              )
            : Text(
                contacts ? t.addressBook : t.conversations,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
        actions: [
          if (widget.view != PeerView.all)
            IconButton(
              tooltip: searching ? t.closeSearch : t.search,
              onPressed: () => _edit(searching ? null : ''),
              icon: Icon(searching ? Icons.close : Icons.search),
            ),
          if (!searching) ...[
            if (chats && widget.session is GroupSession)
              IconButton(
                tooltip: 'Groups',
                icon: const Icon(Icons.groups_outlined),
                onPressed: () => Navigator.of(context).push<void>(
                  MaterialPageRoute(
                    builder: (_) =>
                        GroupsPage(session: widget.session as GroupSession),
                  ),
                ),
              ),
            if (widget.session case final PortableSession session)
              IconButton(
                tooltip: t.importLot,
                onPressed: () => _import(session),
                icon: const Icon(Icons.file_open_outlined),
              )
            else
              IconButton(
                tooltip: t.refresh,
                onPressed: _reload,
                icon: const Icon(Icons.refresh),
              ),
            IconButton(
              tooltip: t.myCard,
              onPressed: _share,
              icon: const Icon(Icons.badge_outlined),
            ),
            const SizedBox(width: 8),
          ],
        ],
      ),
      floatingActionButton: searching
          ? null
          : FloatingActionButton.extended(
              onPressed: chats ? widget.onNewChat : _add,
              icon: Icon(chats ? Icons.edit_outlined : Icons.person_add_alt),
              label: Text(chats ? t.newChat : t.addContact),
            ),
      body: SafeArea(
        child: Align(
          alignment: Alignment.topCenter,
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 740),
            child: FutureBuilder<InboxSnapshot>(
              future: _peers,
              builder: (context, snapshot) {
                if (snapshot.hasError) return Center(child: _Retry(_reload));
                final peers = snapshot.data?.chats
                    .where(_matches)
                    .toList(growable: false);
                if (peers == null) {
                  return const Center(child: CircularProgressIndicator());
                }
                if (chats && widget.onFilter != null) {
                  final unread = snapshot.requireData.chats
                      .where((p) => p.timestamp != null && (p.unread ?? 0) > 0)
                      .length;
                  return Column(
                    children: [
                      SizedBox(
                        width: double.infinity,
                        child: SingleChildScrollView(
                          scrollDirection: Axis.horizontal,
                          padding: const EdgeInsets.symmetric(horizontal: 16),
                          child: Row(
                            spacing: 8,
                            children: [
                              if (widget.session case final InboxSession inbox)
                                ActionChip(
                                  avatar: const Icon(
                                    Icons.mark_email_unread_outlined,
                                  ),
                                  label: Text(
                                    'Requests (${snapshot.requireData.requests.length})',
                                  ),
                                  onPressed: () async {
                                    await Navigator.push<void>(
                                      context,
                                      MaterialPageRoute(
                                        builder: (_) =>
                                            RequestsPage(session: inbox),
                                      ),
                                    );
                                    if (mounted) _reload();
                                  },
                                ),
                              for (final value in ChatFilter.values)
                                ChoiceChip(
                                  label: Text(switch (value) {
                                    ChatFilter.all => t.filterAll,
                                    ChatFilter.unread => t.filterUnread(unread),
                                    ChatFilter.unsaved => t.filterUnsaved,
                                  }),
                                  selected: value == widget.filter,
                                  onSelected: (_) => widget.onFilter!(value),
                                ),
                            ],
                          ),
                        ),
                      ),
                      Expanded(child: _list(peers)),
                    ],
                  );
                }
                return _list(peers);
              },
            ),
          ),
        ),
      ),
    );
  }

  /// Render [peers] or the appropriate empty state without losing active filters.
  Widget _list(List<ChatPeer> peers) {
    final t = Strings.of(context);
    final theme = Theme.of(context);
    final contacts = widget.view == PeerView.contacts;
    final chats = widget.view == PeerView.chats;
    if (peers.isEmpty && (_query?.trim().isNotEmpty ?? false)) {
      return Center(child: Text(t.noMatches));
    }
    if (peers.isEmpty && chats && widget.filter != ChatFilter.all) {
      return Center(
        child: Text(
          widget.filter == ChatFilter.unread ? t.caughtUp : t.noUnsavedChats,
        ),
      );
    }
    if (peers.isEmpty) {
      return Center(
        child: SingleChildScrollView(
          padding: const EdgeInsets.fromLTRB(32, 32, 32, 100),
          child: Column(
            children: [
              Icon(
                contacts ? Icons.people_outline : Icons.forum_outlined,
                color: theme.colorScheme.primary,
                size: 64,
              ),
              const SizedBox(height: 20),
              Text(
                contacts ? t.noContacts : t.noChats,
                style: theme.textTheme.headlineSmall,
                textAlign: TextAlign.center,
              ),
              const SizedBox(height: 8),
              Text(
                widget.session is PortableSession
                    ? t.webChatHint
                    : chats
                    ? t.newChatHint
                    : t.noChatsBody,
                textAlign: TextAlign.center,
              ),
            ],
          ),
        ),
      );
    }
    return ListView.separated(
      key: PageStorageKey(widget.view),
      padding: const EdgeInsets.fromLTRB(8, 12, 8, 100),
      itemCount: peers.length,
      separatorBuilder: (_, _) => const Divider(indent: 76, height: 1),
      itemBuilder: (context, index) {
        final peer = peers[index];
        final name = peer.nickname;
        final stamp = peer.timestamp;
        final unread = chats && (peer.unread ?? 0) > 0;
        return ListTile(
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(20),
          ),
          tileColor: unread ? theme.colorScheme.secondaryContainer : null,
          titleTextStyle: theme.textTheme.titleMedium?.copyWith(
            fontWeight: unread ? FontWeight.bold : FontWeight.w500,
          ),
          onTap: () => _open(peer),
          leading: CircleAvatar(
            child: Text((name ?? peer.accountId).characters.first),
          ),
          title: Text(
            name ?? _short(peer.accountId),
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
          ),
          subtitle: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              if (name != null) Text(_short(peer.accountId)),
              if (stamp != null)
                Text(_when(context, stamp), style: theme.textTheme.bodySmall),
            ],
          ),
          trailing: (peer.unread ?? 0) > 0
              ? Badge.count(count: peer.unread!)
              : const Icon(Icons.chevron_right),
        );
      },
    );
  }
}

/// Explicit two-step consent prevents saving a card before checking the ID.
class _AddCard extends StatefulWidget {
  /// Use [session] to check and store a public card with an optional [scanner].
  const _AddCard(this.session, this.scanner);

  /// Optional camera, never started without a user action.
  final ScanInvitation? scanner;

  /// Verification port for the active account.
  final MessagingSession session;

  /// Return fresh state with no previous verification.
  @override
  State<_AddCard> createState() => _AddCardState();
}

/// Keep the verified input immutable until confirmed or cancelled.
class _AddCardState extends State<_AddCard> {
  /// Public binding only, never a recovery phrase.
  final _card = TextEditingController();

  /// Only a route that the user selected for a single dial.
  String? _route;

  /// Validated invitation pending separate contact consent.
  Invitation? _preview;

  /// Complete verified account identifier, or null while editing.
  String? _id;

  /// Fixed, localized feedback for verification or storage errors.
  String? _error;

  /// Prevent overlapping calls.
  bool _busy = false;

  /// Release the public card controller.
  @override
  void dispose() {
    _card.dispose();
    super.dispose();
  }

  /// Ask [scan] for a candidate and await the same preview used by pasted text.
  /// Keep an unfinished input intact on cancellation or camera failure.
  Future<void> _scan(ScanInvitation scan) async {
    final candidate = await scan(context);
    if (!mounted || candidate == null || _busy) return;
    _card.text = candidate;
    await _accept();
  }

  /// Submit [route] through [network] after contact storage. Report queue status only.
  Future<void> _connect(NetworkSession network, String route) async {
    final t = Strings.of(context);
    var message = t.savedDial;
    try {
      final status = await network.networkStatus();
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      if (!status.running) await network.startNetwork();
      if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
      await network.dial(route);
    } on Object {
      message = t.savedNoDial;
    }
    if (mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(message)));
    }
  }

  /// Verify input on the first press and finish saving only after explicit confirmation.
  Future<void> _accept() async {
    if (_busy) return;
    final t = Strings.of(context);
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final raw = _card.text.trim();
      final private = raw.startsWith('lots:2:');
      final session = widget.session;
      if (!private &&
          _id == null &&
          session is InvitationSession &&
          raw.startsWith('lots:')) {
        _preview = await (session as InvitationSession).previewInvitation(raw);
      }
      final String id;
      if (private) {
        if (session is! PrivateInvitationSession) {
          throw const ArchiveException('INVALID_ADDRESS');
        }
        final reader = session as PrivateInvitationSession;
        id = _id == null
            ? await reader.previewPrivateInvitation(_card.text)
            : await reader.acceptPrivateInvitation(_card.text, _id!);
      } else {
        id = _id == null && _preview != null
            ? _preview!.accountId
            : await widget.session.verifyCard(
                _preview?.card ?? raw,
                save: _id != null,
              );
      }
      if (!mounted) return;
      if (_id != null) {
        final route = _route;
        if (route != null && session is NetworkSession) {
          await _connect(session as NetworkSession, route);
          if (!mounted || ModalRoute.of(context)?.isCurrent != true) return;
        }
        Navigator.pop(context, true);
        return;
      }
      setState(() {
        _id = id;
        _busy = false;
      });
    } on Object catch (error) {
      if (mounted) {
        setState(() {
          _error = switch (error) {
            ArchiveException(code: 'INVALID_CARD')
                when _card.text.trim().startsWith('lots:2:') =>
              t.invalidInvite,
            ArchiveException(code: 'INVALID_CARD') => t.invalidCard,
            ArchiveException(code: 'INVALID_ADDRESS') => t.invalidInvite,
            _ => t.archiveUnavailable,
          };
          _busy = false;
        });
      }
    }
  }

  /// Return the paste editor or full verified public ID in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return AlertDialog(
      scrollable: true,
      title: Text(t.addContact),
      content: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (_id case final String id) ...[
            if (_card.text.startsWith('lots:2:')) ...[
              Text(
                'Private invitation',
                style: Theme.of(context).textTheme.titleMedium,
              ),
              const Text(
                'For this account, including restored devices. Saving adds a local contact only. No addresses are shared.',
              ),
            ] else if (_preview != null)
              const Text('Public invitation'),
            Text(
              widget.session is PortableSession ? t.webCheckPeer : t.checkPeer,
            ),
            const SizedBox(height: 16),
            SelectableText(id, style: const TextStyle(fontFamily: 'monospace')),
            if (_preview case (peers: final peers, card: _, accountId: _)
                when peers.isNotEmpty) ...[
              const SizedBox(height: 16),
              Text(t.routeWarning),
              for (final peer in peers) ...[
                SelectableText(peer),
                if (widget.session is NetworkSession)
                  CheckboxListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(t.connectOnce),
                    value: _route == peer,
                    onChanged: _busy
                        ? null
                        : (checked) => setState(
                            () => _route = checked == true ? peer : null,
                          ),
                  ),
              ],
              TextButton.icon(
                onPressed: () async {
                  await Clipboard.setData(
                    ClipboardData(text: peers.join('\n')),
                  );
                },
                icon: const Icon(Icons.copy),
                label: Text(t.copyRoutes),
              ),
            ],
          ] else
            TextField(
              controller: _card,
              enabled: !_busy,
              autocorrect: false,
              enableSuggestions: false,
              minLines: 3,
              maxLines: 5,
              decoration: InputDecoration(
                labelText: widget.session is InvitationSession
                    ? t.pasteInvite
                    : t.pasteCard,
                border: const OutlineInputBorder(),
              ),
            ),
          if (_error case final String error)
            Text(
              error,
              style: TextStyle(color: Theme.of(context).colorScheme.error),
            ),
        ],
      ),
      actions: [
        TextButton(
          onPressed: _busy ? null : () => Navigator.pop(context),
          child: Text(t.cancel),
        ),
        if (_id == null &&
            widget.session is InvitationSession &&
            widget.scanner != null)
          TextButton.icon(
            onPressed: _busy ? null : () => _scan(widget.scanner!),
            icon: const Icon(Icons.qr_code_scanner),
            label: Text(t.scanQr),
          ),

        FilledButton(
          onPressed: _busy ? null : _accept,
          child: Text(
            _id == null
                ? t.verify
                : _route == null
                ? t.saveContact
                : t.saveConnect,
          ),
        ),
      ],
    );
  }
}

/// Keep failed reads visible without exposing native exceptions.
class _Retry extends StatelessWidget {
  /// Invoke [retry] only on a deliberate retry.
  const _Retry(this.retry);

  /// Request a new read of the failed page.
  final VoidCallback retry;

  /// Build an accessible error and retry action in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        Text(t.chatError),
        TextButton(onPressed: retry, child: Text(t.retry)),
      ],
    );
  }
}

/// One local conversation with an exclusive cursor for earlier messages.
class _Thread extends StatefulWidget {
  /// Request readable history for [peer] through [session].
  /// Use optional [scanner] only for deliberate contact comparison.
  const _Thread(this.session, this.peer, this.scanner);

  /// Local QR reader for account matching.
  final ScanInvitation? scanner;

  /// Active client port without raw storage access.
  final MessagingSession session;

  /// Verified peer ID and optional saved card.
  final ChatPeer peer;

  /// Return an independent draft and paging state for this route.
  @override
  State<_Thread> createState() => _ThreadState();
}

/// Keep newest items at index zero and display them at the bottom of the viewport.
class _ThreadState extends State<_Thread> with LiveArchive<_Thread> {
  /// Decrypted text only for the open conversation.
  final _rows = <ChatMessage>[];

  /// Move to the newest record after a successful local write.
  final _scroll = ScrollController();

  /// Preserve unsent text on error.
  final _draft = TextEditingController();

  /// Optional private storage, scoped to this recipient.
  DraftWriter? _writer;
  bool _draftFailed = false;

  /// A restored account needs a display name for the new journal.
  final _name = TextEditingController();

  /// Whether more pages may exist.
  bool _more = true;

  /// Serialize local reads and writes.
  bool _busy = false;

  /// Allow retry only for a failed read.
  bool _readFailed = false;

  /// Offer the nickname field after a missing or invalid name.
  bool _needsName = false;

  /// Fixed failure string for the composer.
  String? _error;

  /// Stop repeated submission following an uncertain append.
  bool _blocked = false;

  /// Request the newest page once the route exists.
  @override
  void initState() {
    super.initState();
    final session = widget.session;
    if (session is DraftSession && widget.peer.card != null) {
      final writer = DraftWriter(
        session as DraftSession,
        widget.peer.accountId,
        (failed) {
          if (mounted && _draftFailed != failed) {
            setState(() => _draftFailed = failed);
          }
        },
      );
      _writer = writer;
      unawaited(writer.restore(_draft));
    }
    unawaited(_older());
    releasePages(_rows, _scroll, () => _busy, () {
      _more = true;
      _confirmed.retainAll(_rows.map((r) => r.cursor).toSet());
    });
    watchArchive(widget.session, _updateThread);
  }

  /// Cursors with reverse-direction acknowledgements on the loaded pages.
  final _confirmed = <String>{};

  /// Check one retained page of [items] without modifying delivery state on a lookup error.
  Future<void> _receipts(List<ChatMessage> items) async {
    final session = widget.session;
    if (items.isEmpty || session is! ReceiptSession) return;
    final keys = [for (final item in items) item.cursor];
    try {
      final confirmed = await (session as ReceiptSession).receipts(
        widget.peer.accountId,
        keys,
      );
      if (!mounted) return;
      setState(() {
        _confirmed.removeAll(keys);
        _confirmed.addAll(confirmed);
        _confirmed.retainAll(_rows.map((r) => r.cursor).toSet());
      });
    } on Object {
      // A receipt lookup must never block local history.
    }
  }

  /// Request deliberate confirmation of [item] and report only local persistence.
  Future<void> _acknowledge(ChatMessage item) async {
    if (_busy || _blocked || item.outgoing) return;
    final approved = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Confirm receipt?'),
        content: const Text(
          'This sends a signed encrypted confirmation. It creates a permanent entry with a public timestamp and nickname.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Send confirmation'),
          ),
        ],
      ),
    );
    if (!mounted || approved != true || _busy || _blocked) return;
    setState(() => _busy = true);
    try {
      await (widget.session as ReceiptSession).acknowledge(
        item.cursor,
        nickname: _needsName ? _name.text : null,
      );
      if (mounted) setState(() => _confirmed.add(item.cursor));
    } on Object catch (error) {
      if (!mounted) return;
      final nickname =
          error is ArchiveException && error.code == 'INVALID_NICKNAME';
      if (nickname) _needsName = true;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            nickname
                ? 'Enter your nickname before confirming.'
                : 'Confirmation unavailable. Check the contact and archive.',
          ),
        ),
      );
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Persist only incoming [items] from a page that reached the foreground.
  /// Ignore pages covered or disposed before the first frame.
  void _opened(List<ChatMessage> items) {
    unawaited(_receipts(items));
    final session = widget.session;
    if (session is! ReadingSession) return;
    final cursors = [
      for (final item in items)
        if (!item.outgoing) item.cursor,
    ];
    if (cursors.isEmpty) return;
    WidgetsBinding.instance.addPostFrameCallback((_) async {
      if (!archiveVisible) return;
      try {
        await (session as ReadingSession).markRead(
          widget.peer.accountId,
          cursors,
        );
      } on Object {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            SnackBar(content: Text(Strings.of(context).readProgressFailed)),
          );
        }
      }
    });
  }

  /// Defer changes while paging, sending or reading above the newest message.
  bool get _following =>
      archiveVisible && !_busy && (!_scroll.hasClients || _scroll.offset <= 0);

  /// Read the newest page silently. Return false on navigation or overlapping
  /// activity so the next tick retries without moving the reader or changing drafts.
  Future<bool> _updateThread() async {
    if (!_following) return false;
    final before = _rows.firstOrNull?.cursor;
    final items = await widget.session.listMessages(widget.peer.accountId);
    if (!_following || _rows.firstOrNull?.cursor != before) return false;
    setState(() {
      _rows
        ..clear()
        ..addAll(items);
      _more = items.length == 20;
      _readFailed = false;
    });
    _opened(items);
    return true;
  }

  /// Release draft, nickname and scroll controllers with this route.
  @override
  void dispose() {
    _writer?.dispose();
    _draft.dispose();
    _name.dispose();
    _scroll.dispose();
    super.dispose();
  }

  /// Load the next page or the newest on [refresh]. Preserve drafts and show retry on failure.
  Future<void> _older({bool refresh = false}) async {
    if (_busy) return;
    setState(() {
      _busy = true;
      _readFailed = false;
    });
    try {
      final items = await widget.session.listMessages(
        widget.peer.accountId,
        before: refresh ? null : _rows.lastOrNull?.cursor,
      );
      if (mounted) {
        setState(() {
          if (refresh) _rows.clear();
          _rows.addAll(items);
          _more = items.length == 20;
          _busy = false;
        });
        _opened(items);
      }
    } on Object {
      if (mounted) {
        setState(() {
          _busy = false;
          _readFailed = true;
        });
      }
    }
  }

  /// Send the current draft to [card] once. Clear only a confirmed commit and leave
  /// uncertain outcomes for a manual history check after reopening the archive.
  Future<void> _send(String card) async {
    if (_busy || _blocked) return;
    final t = Strings.of(context);
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final item = await widget.session.sendMessage(
        card,
        _draft.text,
        nickname: _needsName ? _name.text : null,
      );
      await _writer?.clear();
      if (!mounted) return;
      _draft.clear();
      setState(() {
        _rows.insert(0, item);
        _busy = false;
        _needsName = false;
      });
      if (_scroll.hasClients) _scroll.jumpTo(0);
    } on Object catch (error) {
      if (!mounted) return;
      final code = error is ArchiveException ? error.code : '';
      setState(() {
        _busy = false;
        _needsName = _needsName || code == 'INVALID_NICKNAME';
        _error = switch (code) {
          'INVALID_TEXT' => t.invalidText,
          'INVALID_NICKNAME' => t.nameNeeded,
          'UNSAFE_JOURNAL' => t.sendBlocked,
          'CLOCK_ERROR' => t.sendClock,
          _ => t.uncertain,
        };
        _blocked = _error == t.uncertain || _error == t.sendBlocked;
      });
    }
  }

  /// Insert a reviewed route invitation from [book] using [session] into an empty
  /// draft. Complete without sending or overwriting any draft restored during review.
  Future<void> _shareRoutes(
    TrustedPeerSession book,
    InvitationSession session,
  ) async {
    if (_draft.text.isNotEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(
          content: Text('Finish your draft before inserting an invitation.'),
        ),
      );
      return;
    }
    final text = await composeRoutes(context, book, session);
    if (!mounted ||
        text == null ||
        _draft.text.isNotEmpty ||
        _busy ||
        _blocked) {
      return;
    }
    _draft.text = text;
    _writer?.changed(text);
  }

  /// Prepend an editable plain-text quote from [item] to the existing draft.
  /// Keep whole graphemes and use the same encrypted draft writer as keyboard input.
  void _reply(ChatMessage item) {
    if (_busy || _blocked) return;
    final excerpt = item.text.replaceAll(RegExp(r'\s+'), ' ').trim().characters;
    final author = item.nickname.replaceAll(RegExp(r'\s+'), ' ');
    final prefix =
        '> $author: ${excerpt.take(160)}${excerpt.length > 160 ? '…' : ''}\n\n';
    final text = prefix + _draft.text;
    if (utf8.encode(text).length > 1024) {
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(SnackBar(content: Text(Strings.of(context).quoteTooLong)));
      return;
    }
    _draft.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: text.length),
    );
    _writer?.changed(text);
  }

  /// Build a reversed list, delivery status and keyboard-aware composer in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    final theme = Theme.of(context);
    final peer = widget.peer;
    final card = peer.card;
    return Scaffold(
      appBar: AppBar(
        title: widget.session is InvitationSession
            ? Tooltip(
                message: 'Verify contact',
                child: InkWell(
                  onTap: () => showDialog<void>(
                    context: context,
                    builder: (_) => Verification(
                      session: widget.session as InvitationSession,
                      expected: peer.accountId,
                      scanner: widget.scanner,
                    ),
                  ),
                  child: Row(
                    children: [
                      Flexible(
                        child: Text(
                          peer.nickname ?? _short(peer.accountId),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                        ),
                      ),
                      const Icon(Icons.shield_outlined, size: 18),
                    ],
                  ),
                ),
              )
            : Text(peer.nickname ?? _short(peer.accountId)),
        actions: [
          if (widget.session is ReceiptSession)
            IconButton(
              tooltip: 'Outbox',
              icon: const Icon(Icons.outbox_outlined),
              onPressed: () => Navigator.of(context).push<void>(
                MaterialPageRoute(
                  builder: (_) =>
                      Outbox(session: widget.session, account: peer.accountId),
                ),
              ),
            ),
          if (card != null &&
              widget.session is TrustedPeerSession &&
              widget.session is InvitationSession)
            IconButton(
              tooltip: 'Share peer addresses',
              onPressed: _busy || _blocked
                  ? null
                  : () => _shareRoutes(
                      widget.session as TrustedPeerSession,
                      widget.session as InvitationSession,
                    ),
              icon: const Icon(Icons.share_outlined),
            ),
          if (widget.session case final SearchSession search)
            IconButton(
              tooltip: t.searchMessages,
              icon: const Icon(Icons.search),
              onPressed: () => Navigator.of(context).push<void>(
                MaterialPageRoute(
                  builder: (_) =>
                      MessageSearch(session: search, account: peer.accountId),
                ),
              ),
            ),
          IconButton(
            tooltip: t.refresh,
            onPressed: _busy ? null : () => _older(refresh: true),
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
      body: SafeArea(
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 820),
            child: Column(
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 16,
                    vertical: 6,
                  ),
                  child: widget.session is NetworkMonitor
                      ? NetworkActivityPanel(
                          monitor: widget.session as NetworkMonitor,
                          thread: true,
                        )
                      : Text(
                          widget.session is PortableSession
                              ? t.webLocalOnly
                              : t.localOnly,
                          textAlign: TextAlign.center,
                          style: theme.textTheme.bodySmall,
                        ),
                ),
                if (_busy) const LinearProgressIndicator(),
                Expanded(
                  flex: 3,
                  child: _rows.isEmpty && !_busy && !_readFailed
                      ? Center(child: Text(t.emptyThread))
                      : ListView.builder(
                          controller: _scroll,
                          reverse: true,
                          padding: const EdgeInsets.symmetric(horizontal: 16),
                          itemCount: _rows.length + 1,
                          itemBuilder: (context, index) {
                            if (index < _rows.length) {
                              return _Bubble(
                                _rows[index],
                                widget.session,
                                card == null || _blocked || _busy
                                    ? null
                                    : _reply,
                                confirmed: _confirmed.contains(
                                  _rows[index].cursor,
                                ),
                                acknowledge:
                                    widget.session is ReceiptSession &&
                                        card != null &&
                                        !_busy &&
                                        !_blocked
                                    ? _acknowledge
                                    : null,
                              );
                            }
                            if (_readFailed) return _Retry(_older);
                            if (!_more || _busy) return const SizedBox.shrink();
                            return Center(
                              child: TextButton(
                                onPressed: _older,
                                child: Text(t.older),
                              ),
                            );
                          },
                        ),
                ),
                ConstrainedBox(
                  constraints: BoxConstraints(
                    maxHeight: MediaQuery.sizeOf(context).height * 0.28,
                  ),
                  child: SingleChildScrollView(
                    padding: const EdgeInsets.all(12),
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      children: [
                        if (_draftFailed)
                          Text(
                            t.draftWarning,
                            style: TextStyle(color: theme.colorScheme.error),
                          ),
                        if (_error case final String error)
                          Text(
                            error,
                            style: TextStyle(color: theme.colorScheme.error),
                          ),
                        if (_needsName)
                          TextField(
                            controller: _name,
                            enabled: !_busy,
                            decoration: InputDecoration(labelText: t.name),
                          ),
                        if (card == null)
                          Text(t.addToReply)
                        else
                          Row(
                            crossAxisAlignment: CrossAxisAlignment.end,
                            children: [
                              Expanded(
                                child: TextField(
                                  controller: _draft,
                                  onChanged: _writer?.changed,
                                  enableIMEPersonalizedLearning: false,
                                  readOnly: _busy || _blocked,
                                  minLines: 1,
                                  maxLines: 4,
                                  autocorrect: false,
                                  enableSuggestions: false,
                                  decoration: InputDecoration(
                                    hintText: t.message,
                                    filled: true,
                                    border: OutlineInputBorder(
                                      borderRadius: BorderRadius.circular(26),
                                      borderSide: BorderSide.none,
                                    ),
                                  ),
                                ),
                              ),
                              const SizedBox(width: 8),
                              IconButton.filled(
                                tooltip: t.send,
                                onPressed: _busy || _blocked || _readFailed
                                    ? null
                                    : () => _send(card),
                                icon: const Icon(Icons.send_rounded),
                              ),
                            ],
                          ),
                      ],
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// A signed message with distinct alignment and colors for the two participants.
class _Bubble extends StatelessWidget {
  /// Display [item] and expose downloads only for a portable [session].
  /// Offer [reply] only when the composer accepts input for this peer.
  /// Reflect [confirmed] status and expose [acknowledge] only when local sending is permitted.
  const _Bubble(
    this.item,
    this.session,
    this.reply, {
    required this.confirmed,
    required this.acknowledge,
  });
  final bool confirmed;
  final ValueChanged<ChatMessage>? acknowledge;

  /// Local draft insertion callback. Null for read-only conversations.
  final ValueChanged<ChatMessage>? reply;

  /// Present explicit actions in [context]. Copy only after consent and report platform failures.
  Future<void> _actions(BuildContext context) async {
    final t = Strings.of(context);
    final copy = await showModalBottomSheet<String>(
      context: context,
      builder: (ctx) => SafeArea(
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (acknowledge != null && !confirmed && !item.outgoing)
                ListTile(
                  leading: const Icon(Icons.done_all),
                  title: const Text('Confirm receipt'),
                  onTap: () => Navigator.pop(ctx, 'ack'),
                ),
              if (reply != null)
                ListTile(
                  leading: const Icon(Icons.reply),
                  title: Text(t.replyMessage),
                  onTap: () => Navigator.pop(ctx, 'reply'),
                ),
              ListTile(
                leading: const Icon(Icons.copy),
                title: Text(t.copyMessage),
                subtitle: Text(t.clipboardWarning),
                onTap: () => Navigator.pop(ctx, 'copy'),
              ),
            ],
          ),
        ),
      ),
    );
    if (copy == null || !context.mounted) return;
    if (copy == 'ack') {
      acknowledge?.call(item);
      return;
    }
    if (copy == 'reply') {
      reply?.call(item);
      return;
    }
    String result;
    try {
      await Clipboard.setData(ClipboardData(text: item.text));
      result = t.messageCopied;
    } on Object {
      result = t.copyTextError;
    }
    if (context.mounted) {
      ScaffoldMessenger.of(context)
          .showSnackBar(SnackBar(content: Text(result)));
    }
  }

  /// Client API capability owning this readable message.
  final MessagingSession session;

  /// Authenticated text and signed sender metadata.
  final ChatMessage item;

  /// Offer this record through [session] and use [context] for a fixed error.
  void _download(BuildContext context, PortableSession session) {
    try {
      session.downloadLot(item.journalId, item.number);
    } on Object {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text(Strings.of(context).downloadFailed)),
      );
    }
  }

  /// Lay out the signed nickname, text and local time within the width of [context].
  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final c = theme.colorScheme;
    final out = item.outgoing;
    final ink = out ? c.onPrimaryContainer : c.onSurface;
    return Align(
      alignment: out ? Alignment.centerRight : Alignment.centerLeft,
      child: InkWell(
        borderRadius: BorderRadius.circular(18),
        onTap: () => _actions(context),
        onLongPress: () => _actions(context),
        child: Container(
          margin: const EdgeInsets.symmetric(vertical: 5),
          constraints: BoxConstraints(
            maxWidth: MediaQuery.sizeOf(context).width.clamp(0, 800) * 0.74,
          ),
          decoration: BoxDecoration(
            color: out ? c.primaryContainer : c.surfaceContainerHighest,
            borderRadius: BorderRadius.circular(18).copyWith(
              bottomRight: Radius.circular(out ? 4 : 18),
              bottomLeft: Radius.circular(out ? 18 : 4),
            ),
          ),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text(
                item.nickname,
                style: theme.textTheme.labelLarge?.copyWith(color: ink),
              ),
              const SizedBox(height: 3),
              Text(
                item.text,
                style: theme.textTheme.bodyLarge?.copyWith(color: ink),
              ),
              const SizedBox(height: 6),
              Text(
                confirmed
                    ? '${_when(context, item.timestamp)} • ${out ? 'Recipient acknowledged' : 'Confirmation saved'}'
                    : out && session is NetworkMonitor
                    ? '${_when(context, item.timestamp)} • ${Strings.of(context).savedLocally}'
                    : _when(context, item.timestamp),
                style: theme.textTheme.labelSmall?.copyWith(color: ink),
              ),
              if (!out &&
                  item.text.startsWith('lots:1:') &&
                  session is InvitationSession &&
                  session is TrustedPeerSession)
                TextButton(
                  onPressed: () => reviewRoutes(
                    context,
                    item,
                    session as TrustedPeerSession,
                    session as InvitationSession,
                  ),
                  child: const Text('Review addresses'),
                ),
              if (session case final PortableSession active)
                TextButton.icon(
                  onPressed: () => _download(context, active),
                  icon: const Icon(Icons.download_outlined),
                  label: Text(Strings.of(context).downloadLot),
                ),
            ],
          ),
        ),
      ),
    );
  }
}
