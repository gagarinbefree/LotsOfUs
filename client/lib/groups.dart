import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'live_archive.dart';
import 'composer.dart';

/// Browse group identities reconstructed by the native public API.
class GroupsPage extends StatefulWidget {
  /// Use [session] for this account and [key] for navigation identity.
  const GroupsPage({required this.session, super.key});

  /// Archive and contact access remain with the API.
  final GroupSession session;

  /// Return the list state for this route.
  @override
  State<GroupsPage> createState() => _GroupsState();
}

/// Refresh group activity explicitly and after opening a conversation.
class _GroupsState extends State<GroupsPage> with LiveArchive<GroupsPage> {
  late Future<List<GroupActivity>> _rows = _groups();

  /// Return local activity or basic rosters when counters are unsupported.
  Future<List<GroupActivity>> _groups() async {
    if (widget.session case final GroupActivitySession active) {
      return active.groupActivity();
    }
    return [
      for (final group in await widget.session.groups())
        (group: group, localId: '', unread: null),
    ];
  }

  /// Replace the visible list after a successful archive change without hiding the old data.
  @override
  void initState() {
    super.initState();
    watchArchive(widget.session, () async {
      final previous = _rows;
      final rows = await _groups();
      if (!archiveVisible || previous != _rows) return false;
      setState(() {
        _rows = Future.value(rows);
      });
      return true;
    });
  }

  /// Refresh group identities without creating an account or dialing a peer.
  void _refresh() => setState(() {
    _rows = _groups();
  });

  /// Open [group] or use [localId] for an existing draft or request a new roster and refresh after the thread closes.
  Future<void> _open([ChatGroup? group, String? localId]) async {
    final session = widget.session;
    if (group == null) {
      try {
        final contacts = await session.conversations();
        if (!mounted) return;
        group = await Navigator.push<ChatGroup>(
          context,
          MaterialPageRoute(
            builder: (_) => _Choose(session.accountId, contacts),
          ),
        );
      } on Object {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(
            const SnackBar(content: Text('Could not load contacts.')),
          );
        }
        return;
      }
    }
    final selected = group;
    if (!mounted || selected == null) return;
    await Navigator.push<void>(
      context,
      MaterialPageRoute(builder: (_) => _Room(session, selected, localId)),
    );
    if (mounted) _refresh();
  }

  /// Build a scrollable identity list with roster previews for [context].
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: const Text('Groups'),
      actions: [
        IconButton(
          onPressed: _refresh,
          tooltip: 'Refresh',
          icon: const Icon(Icons.refresh),
        ),
      ],
    ),
    floatingActionButton: FloatingActionButton.extended(
      onPressed: _open,
      icon: const Icon(Icons.group_add_outlined),
      label: const Text('New group'),
    ),
    body: FutureBuilder(
      future: _rows,
      builder: (context, snapshot) {
        if (snapshot.hasError) {
          return const Center(
            child: Text('Could not load groups. Refresh to retry.'),
          );
        }
        if (!snapshot.hasData) {
          return const Center(child: CircularProgressIndicator());
        }
        final groups = snapshot.requireData;
        if (groups.isEmpty) {
          return const Center(child: Text('No group conversations yet'));
        }
        return ListView.builder(
          padding: const EdgeInsets.only(bottom: 100),
          itemCount: groups.length,
          itemBuilder: (context, index) {
            final activity = groups[index];
            final group = activity.group;
            return ListTile(
              leading: const CircleAvatar(child: Icon(Icons.groups)),
              title: Text(group.name),
              subtitle: Text(
                group.members.map((id) => id.substring(0, 8)).join(' • '),
              ),
              trailing: (activity.unread ?? 0) > 0
                  ? Text('${activity.unread} unread')
                  : null,
              onTap: () => _open(group, activity.localId),
            );
          },
        );
      },
    ),
  );
}

/// Collect an exact roster before allowing composition.
class _Choose extends StatefulWidget {
  /// Include [owner] and allow only saved entries in [contacts].
  const _Choose(this.owner, this.contacts);
  final String owner;
  final List<ChatPeer> contacts;

  /// Return the transient roster selection.
  @override
  State<_Choose> createState() => _ChooseState();
}

/// Keep selection private until an explicit send in the next view.
class _ChooseState extends State<_Choose> {
  final _selected = <String>{};
  String _name = '';

  /// Build the contact picker for [context] with full identifiers available.
  @override
  Widget build(BuildContext context) {
    final choices = widget.contacts
        .where((p) => p.card != null && p.accountId != widget.owner)
        .toList();
    return Scaffold(
      appBar: AppBar(title: const Text('New group')),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(16),
          children: [
            TextField(
              decoration: const InputDecoration(
                labelText: 'Group name',
                helperText: 'Up to 64 UTF-8 bytes',
              ),
              onChanged: (v) => setState(() => _name = v.trim()),
            ),
            const SizedBox(height: 16),
            const Text(
              'Choose 2 to 7 saved contacts. Everyone will see the full roster.',
            ),
            for (final peer in choices)
              CheckboxListTile(
                value: _selected.contains(peer.accountId),
                title: Text(peer.nickname ?? 'Saved contact'),
                subtitle: Text(peer.accountId),
                onChanged:
                    _selected.length >= 7 && !_selected.contains(peer.accountId)
                    ? null
                    : (chosen) => setState(() {
                        if (chosen == true) {
                          _selected.add(peer.accountId);
                        } else {
                          _selected.remove(peer.accountId);
                        }
                      }),
              ),
            FilledButton(
              onPressed: _name.isEmpty || _selected.length < 2
                  ? null
                  : () => Navigator.pop<ChatGroup>(context, (
                      name: _name,
                      members: [widget.owner, ..._selected]..sort(),
                    )),
              child: const Text('Review group'),
            ),
          ],
        ),
      ),
    );
  }
}

/// One group identified by its exact name and complete set of accounts.
class _Room extends StatefulWidget {
  /// Use [session] for [group] and restore drafts only for a verified [localId].
  const _Room(this.session, this.group, this.localId);
  final String? localId;
  final GroupSession session;
  final ChatGroup group;

  /// Return a separate draft and message list for the selected group.
  @override
  State<_Room> createState() => _RoomState();
}

/// Page through authenticated group messages. Never retry a failed write silently.
class _RoomState extends State<_Room> with LiveArchive<_Room> {
  final _scroll = ScrollController();
  DraftWriter? _writer;
  bool _draftFailed = false;

  /// Record only loaded incoming [rows] under their actual sender on a visible route.
  Future<void> _read(List<ChatMessage> rows) async {
    if (widget.session is! ReadingSession) return;
    final senders = <String, List<String>>{};
    for (final row in rows) {
      if (!row.outgoing) (senders[row.accountId] ??= []).add(row.cursor);
    }
    for (final entry in senders.entries) {
      if (!archiveVisible) return;
      try {
        await (widget.session as ReadingSession).markRead(
          entry.key,
          entry.value,
        );
      } on Object {
        _notice = 'Could not save reading progress.';
      }
    }
  }

  /// Update the newest page only at the latest position, preserving older pages and input.
  Future<bool> _update() async {
    if (_busy || _blocked || (_scroll.hasClients && _scroll.offset > 0)) {
      return false;
    }
    final previous = _rows.firstOrNull?.cursor;
    final rows = await widget.session.groupMessages(widget.group);
    if (!archiveVisible ||
        _busy ||
        _blocked ||
        previous != _rows.firstOrNull?.cursor ||
        (_scroll.hasClients && _scroll.offset > 0)) {
      return false;
    }
    final overlap = rows.indexWhere((m) => m.cursor == previous);
    setState(() {
      if (overlap < 0 || _rows.length <= 20) {
        _rows
          ..clear()
          ..addAll(rows);
        _more = rows.length == 20;
      } else {
        _rows.insertAll(0, rows.take(overlap));
      }
    });
    await _read(rows);
    return true;
  }

  final _text = TextEditingController();
  final _nickname = TextEditingController();
  final _rows = <ChatMessage>[];
  bool _busy = false;
  bool _blocked = false;
  bool _reviewed = false;
  bool _more = false;
  bool _needsName = false;
  String? _notice;

  /// Load the newest page once without requesting a connection.
  @override
  void initState() {
    super.initState();
    final id = widget.localId;
    if (id != null && id.isNotEmpty && widget.session is DraftSession) {
      final writer = DraftWriter(widget.session as DraftSession, id, (failed) {
        if (mounted && failed != _draftFailed) {
          setState(() => _draftFailed = failed);
        }
      });
      _writer = writer;
      unawaited(writer.restore(_text));
    }
    unawaited(_load());
    releasePages(_rows, _scroll, () => _busy, () {
      _more = true;
    });
    watchArchive(widget.session, _update);
  }

  /// Release the temporary group draft when leaving.
  @override
  void dispose() {
    _writer?.dispose();
    _scroll.dispose();
    _text.dispose();
    _nickname.dispose();
    super.dispose();
  }

  /// Load the newest page or append [older] rows and preserve any unsent draft.
  /// A failed read leaves the last successful page intact.
  Future<void> _load({bool older = false}) async {
    setState(() => _busy = true);
    try {
      final rows = await widget.session.groupMessages(
        widget.group,
        before: older ? _rows.last.cursor : null,
      );
      if (!mounted) return;
      if (!older) _rows.clear();
      _rows.addAll(rows);
      _more = rows.length == 20;
      if (!_blocked) _notice = null;
      await _read(rows);
    } on Object {
      _notice = 'Could not load messages. Refresh to retry.';
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Send once after the user reviews membership. Complete after refreshing
  /// history on success. Block retries if even one copy may have committed.
  Future<void> _send() async {
    if (_busy || _blocked || !_reviewed) return;
    setState(() => _busy = true);
    try {
      final count = await widget.session.sendGroup(
        widget.group,
        _text.text,
        nickname: _needsName ? _nickname.text : null,
      );
      if (!mounted) return;
      _text.clear();
      await _writer?.clear();
      if (!mounted) return;
      _needsName = false;
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(content: Text('Saved $count encrypted copies locally.')),
      );
      await _load();
    } on Object catch (error) {
      if (!mounted) return;
      final code = error is ArchiveException ? error.code : '';
      setState(() {
        _busy = false;
        if (code == 'INVALID_NICKNAME') _needsName = true;
        _blocked = !const {
          'INVALID_PARAMS',
          'INVALID_CARD',
          'INVALID_TEXT',
          'INVALID_NICKNAME',
        }.contains(code);
        _notice = switch (code) {
          'INVALID_CARD' =>
            'Save a verified card for every member before sending.',
          'INVALID_TEXT' => 'Enter a shorter, nonempty message.',
          'INVALID_NICKNAME' => 'Enter your public nickname.',
          'INVALID_PARAMS' => 'Check the group name and membership.',
          _ => 'Some copies may already be saved. Reopen the archive and check history before retrying.',
        };
      });
    }
  }

  /// Show the exact account list and explain what a signed message establishes.
  Future<void> _members() async {
    final approved = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        scrollable: true,
        title: const Text('Members'),
        content: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const Text(
              'Compare all IDs before sending. A sender can name another account without its consent.',
            ),
            for (final id in widget.group.members)
              Padding(padding: const EdgeInsets.only(top: 12), child: Text(id)),
          ],
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Close'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: const Text('Confirm recipients'),
          ),
        ],
      ),
    );
    if (mounted && approved == true) setState(() => _reviewed = true);
  }

  /// Render the roster, newest-first messages and explicit local send in [context].
  @override
  Widget build(BuildContext context) => Scaffold(
    appBar: AppBar(
      title: Text(widget.group.name),
      actions: [
        IconButton(
          onPressed: _busy ? null : _load,
          tooltip: 'Refresh',
          icon: const Icon(Icons.refresh),
        ),
      ],
    ),
    body: SafeArea(
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 720),
          child: Column(
            children: [
              TextButton.icon(
                onPressed: _members,
                icon: const Icon(Icons.groups_outlined),
                label: Text('Members (${widget.group.members.length})'),
              ),
              if (_busy) const LinearProgressIndicator(),
              Expanded(
                child: ListView.builder(
                  controller: _scroll,
                  reverse: true,
                  itemCount: _rows.length + 1,
                  itemBuilder: (context, index) {
                    if (index == _rows.length) {
                      return _more
                          ? TextButton(
                              onPressed: _busy
                                  ? null
                                  : () => _load(older: true),
                              child: const Text('Older messages'),
                            )
                          : const SizedBox.shrink();
                    }
                    final row = _rows[index];
                    return ListTile(
                      title: Text(
                        row.outgoing
                            ? 'You'
                            : '${row.nickname} • ${row.accountId.substring(0, 8)}',
                      ),
                      subtitle: Text(row.text),
                    );
                  },
                ),
              ),
              Flexible(
                fit: FlexFit.loose,
                child: SingleChildScrollView(
                  padding: const EdgeInsets.all(12),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      if (!_reviewed)
                        const Text(
                          'Open Members to confirm recipients before sending.',
                        ),
                      if (_notice != null) Text(_notice!),
                      if (_draftFailed)
                        const Text('Draft storage unavailable.'),
                      if (_needsName)
                        TextField(
                          controller: _nickname,
                          decoration: const InputDecoration(
                            labelText: 'Your nickname',
                          ),
                        ),
                      Row(
                        children: [
                          Expanded(
                            child: TextField(
                              controller: _text,
                              onChanged: _writer?.changed,
                              readOnly: _busy || _blocked,
                              autocorrect: false,
                              enableSuggestions: false,
                              enableIMEPersonalizedLearning: false,
                              maxLines: 3,
                              minLines: 1,
                              decoration: const InputDecoration(
                                hintText: 'Message group',
                              ),
                            ),
                          ),
                          FilledButton(
                            onPressed: _busy || _blocked || !_reviewed
                                ? null
                                : _send,
                            child: const Text('Send'),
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
