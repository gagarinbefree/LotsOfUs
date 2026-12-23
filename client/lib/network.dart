import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'background.dart';
import 'client_api.dart';
import 'network_activity.dart';
import 'l10n/generated/strings.dart';

/// Control an archive's listener separately from contact cards and message identities.
class NetworkPage extends StatefulWidget {
  /// Use [session] for explicit network operations. Use [background] for Android service control. Identify this page by [key].
  const NetworkPage({required this.session, this.background, super.key});

  /// Network controls attached to the active device.
  final NetworkSession session;

  /// Optional controller retained by the archive after this page closes.
  final BackgroundSync? background;

  /// Return isolated state for this route.
  @override
  State<NetworkPage> createState() => _NetworkPageState();
}

/// Serialize operations and report only public, localized outcomes.
class _NetworkPageState extends State<NetworkPage> {
  /// Unsaved remote address, discarded when the page closes.
  final _address = TextEditingController();

  /// Latest public snapshot, absent until the first successful read.
  NetworkSnapshot? _state;

  /// Require fresh consent for every non-loopback listener.
  bool _external = false;

  /// AutoNAT requires extra consent for each public listener.
  bool _probe = false;

  /// Require new public routing consent for each listener.
  bool _directory = false;

  /// Allow local discovery only for a single explicit start.
  bool _discover = false;

  /// Unsaved startup addresses, one per line.
  final _seeds = TextEditingController();

  /// Pinned relay endpoint for this launch only.
  final _relay = TextEditingController();

  /// Apply retry consent only to the next requested connection.
  bool _retry = false;

  /// Avoid overlapping lifecycle requests.
  bool _busy = false;

  /// Indicate current launch consent to allow revocation after stopping.
  bool _automatic = false;

  /// Public acknowledgement or failure.
  String? _notice;

  /// Read state on entry without starting any listeners.
  @override
  void initState() {
    super.initState();
    unawaited(_run());
  }

  /// Release the temporary address while leaving the session in control of the network.
  @override
  void dispose() {
    _relay.dispose();
    _seeds.dispose();
    _address.dispose();
    super.dispose();
  }

  /// Perform optional [action], refresh state and finish after displaying the result.
  /// Show [notice] only for an acknowledged operation.
  Future<void> _run({Future<void> Function()? action, String? notice}) async {
    setState(() {
      _busy = true;
      _notice = null;
    });
    try {
      await action?.call();
      final state = await widget.session.networkStatus();
      final session = widget.session;
      if (!state.running && session is StartupSession) {
        try {
          _automatic =
              (await (session as StartupSession).startupPeers()).isNotEmpty;
        } on Object {
          // A damaged grant can still be explicitly revoked.
          _automatic = true;
        }
      }
      if (!mounted) return;
      setState(() {
        _state = state;
        _notice = notice;
        _external = false;
        _probe = false;
        _directory = false;
        _discover = false;
        if (state.running) {
          _seeds.clear();
          _relay.clear();
        }
        _retry = false;
      });
    } on Object catch (error) {
      if (!mounted) return;
      final t = Strings.of(context);
      setState(() {
        _notice =
            error is ArchiveException && error.code == 'DIRECTORY_CONFLICT'
            ? t.directoryConflict
            : error is ArchiveException && error.code == 'RELAY_CONFLICT'
            ? t.relayConflict
            : error is ArchiveException && error.code == 'INVALID_ADDRESS'
            ? t.badAddress
            : error is ArchiveException && error.code == 'MULTICAST_DENIED'
            ? t.noMulticast
            : t.netFailure;
      });
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Toggle [sync] according to [value] and finish after displaying any denial.
  Future<void> _toggle(BackgroundSync sync, bool value) async {
    setState(() {
      _busy = true;
      _notice = null;
    });
    if (!value) await sync.stop();
    final denied = value && !await sync.start();
    if (mounted) {
      setState(() {
        _busy = false;
        if (denied) _notice = Strings.of(context).backgroundDenied;
      });
    }
  }

  /// End [widget]'s optional foreground service and complete after network shutdown.
  Future<void> _stop() async {
    await widget.background?.stop();
    await widget.session.stopNetwork();
  }

  /// Return the nonblank lines of the current form in the user's order.
  List<String> _entries() => _seeds.text
      .split('\n')
      .map((line) => line.trim())
      .where((line) => line.isNotEmpty)
      .toList();

  /// Read [book] into the draft without dialing. Complete after the field updates.
  Future<void> _load(TrustedPeerSession book) async {
    final peers = await book.savedPeers();
    if (mounted) _seeds.text = peers.join('\n');
  }

  /// Ask for permission for exactly the saved routes in [book] or revoke immediately.
  /// Complete after updating the preference without starting a listener.
  Future<void> _startup(StartupSession book) async {
    try {
      if (_automatic) {
        await book.setStartupPeers([]);
        if (mounted) await _run();
        return;
      }
      final peers = await book.savedPeers();
      if (!mounted) return;
      if (peers.isEmpty) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text(Strings.of(context).noSavedPeers)),
        );
        return;
      }
      final allow = await showDialog<bool>(
        context: context,
        builder: (context) => AlertDialog(
          title: const Text('Connect on every launch?'),
          content: SingleChildScrollView(
            child: Text(
              'These peers can see when you open this device. Stop ends the current session. Replacing the list disables automatic startup.\n\n${peers.join('\n\n')}',
            ),
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(context, false),
              child: const Text('Cancel'),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(context, true),
              child: const Text('Allow'),
            ),
          ],
        ),
      );
      if (mounted && allow == true) {
        await book.setStartupPeers(peers);
        if (mounted) await _run();
      }
    } on Object {
      if (mounted) setState(() => _notice = Strings.of(context).netFailure);
    }
  }

  /// Ask before replacing [book]. Complete after cancellation or reporting the write.
  Future<void> _save(TrustedPeerSession book) async {
    final peers = _entries();
    final confirmed = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(
          peers.isEmpty ? 'Clear saved peers?' : 'Replace saved peers?',
        ),
        content: const Text(
          'Only save addresses you have verified. This replaces the local list for this account. Addresses are stored in plain text and never shared by sync. Saving disables automatic startup. No connection will start.',
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context, false),
            child: const Text('Cancel'),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(context, true),
            child: Text(peers.isEmpty ? 'Clear' : 'Save'),
          ),
        ],
      ),
    );
    if (confirmed == true && mounted) {
      await _run(
        action: () async {
          await book.setSavedPeers(peers);
        },
        notice: peers.isEmpty ? 'Saved peers cleared.' : 'Peers saved.',
      );
    }
  }

  /// Show [book] as an independent snapshot and start [session] with only checked routes.
  /// Resolve without changing the saved list or dialing if the user cancels.
  Future<void> _review(
    TrustedPeerSession book,
    BootstrapSession session,
  ) async {
    final t = Strings.of(context);
    setState(() => _busy = true);
    try {
      final saved = await book.savedPeers();
      if (!mounted) return;
      if (saved.isEmpty) {
        ScaffoldMessenger.of(context)
            .showSnackBar(SnackBar(content: Text(t.noSavedPeers)));
        return;
      }
      setState(() => _busy = false);
      final selected = saved.toSet();
      final peers = await showDialog<List<String>>(
        context: context,
        builder: (ctx) => StatefulBuilder(
          builder: (ctx, update) => AlertDialog(
            scrollable: true,
            title: Text(t.reviewPeers),
            content: SizedBox(
              width: 420,
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Text(t.reviewHint),
                  for (final address in saved)
                    CheckboxListTile(
                      value: selected.contains(address),
                      contentPadding: EdgeInsets.zero,
                      title: Text(address),
                      onChanged: (checked) => update(() {
                        if (checked == true) {
                          selected.add(address);
                        } else {
                          selected.remove(address);
                        }
                      }),
                    ),
                ],
              ),
            ),
            actions: [
              TextButton(
                onPressed: () => Navigator.pop(ctx),
                child: Text(t.cancel),
              ),
              FilledButton(
                onPressed: selected.isEmpty
                    ? null
                    : () => Navigator.pop(
                        ctx,
                        saved.where(selected.contains).toList(),
                      ),
                child: Text(t.startSelected),
              ),
            ],
          ),
        ),
      );
      if (!mounted || peers == null) return;
      await _run(
        action: () async {
          await session.bootstrap(listen: null, discover: false, peers: peers);
        },
      );
    } on Object {
      if (mounted) setState(() => _notice = t.netFailure);
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Confirm LAN exposure and start [session] without remote seeds or automatic relays.
  /// Resolve after start or cancellation, leaving manual dialing available.
  Future<void> _nearby(BootstrapSession session) async {
    final t = Strings.of(context);
    final ok = await showDialog<bool>(
      context: context,
      builder: (ctx) => AlertDialog(
        scrollable: true,
        title: Text(t.nearby),
        content: Text(t.nearbyConsent),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx, false),
            child: Text(t.cancel),
          ),
          FilledButton(
            onPressed: () => Navigator.pop(ctx, true),
            child: Text(t.nearbyStart),
          ),
        ],
      ),
    );
    if (ok != true || !mounted) return;
    await _run(
      action: () async {
        await session.bootstrap(
          listen: '/ip4/0.0.0.0/tcp/0',
          discover: true,
          peers: const [],
        );
      },
      notice: t.nearbyHint,
    );
  }

  /// Request one listener using the current switches. Complete after the
  /// session accepts the request, or propagate its fixed error to the page.
  Future<void> _start() async {
    final session = widget.session;
    final listen = _external ? '/ip4/0.0.0.0/tcp/0' : null;
    final peers = _entries();
    if (_external && _directory && session is DirectorySession) {
      if (_discover ||
          _probe ||
          _relay.text.trim().isNotEmpty ||
          peers.isEmpty) {
        throw const ArchiveException('DIRECTORY_CONFLICT');
      }
      await session.discover(listen: listen, peers: peers);
    } else if (_external && _probe && session is TraversalSession) {
      if (_discover || peers.isNotEmpty || _relay.text.trim().isEmpty) {
        throw const ArchiveException('RELAY_CONFLICT');
      }
      await session.traverse(
        listen: listen,
        peers: _relay.text
            .split('\n')
            .map((line) => line.trim())
            .where((line) => line.isNotEmpty)
            .toList(),
      );
    } else if (session is RelaySession && _relay.text.trim().isNotEmpty) {
      if (_discover || peers.isNotEmpty) {
        throw const ArchiveException('RELAY_CONFLICT');
      }
      await session.relay(listen: listen, address: _relay.text.trim());
    } else if (session is BootstrapSession && (_discover || peers.isNotEmpty)) {
      await session.bootstrap(
        listen: listen,
        discover: _external && _discover,
        peers: peers,
      );
    } else {
      await session.startNetwork(listen: listen);
    }
  }

  /// Submit only the current field and retry choice. Complete after validation and scheduling.
  Future<void> _connect() {
    final session = widget.session;
    final address = _address.text.trim();
    if (!_retry) return session.dial(address);
    final peers = address.split('\n').map((line) => line.trim()).toList();
    if (peers.length > 1 && session is RouteSession) {
      return (session as RouteSession).connectRoutes(peers);
    }
    return (session as ReconnectSession).connect(address);
  }

  /// Render explicit connection controls and selectable endpoints in [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    final state = _state;
    return Scaffold(
      appBar: AppBar(title: Text(t.network)),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(t.networkScope),
            const SizedBox(height: 16),
            if (state != null && state.running) ...[
              Text(
                t.peerCount(state.peers),
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 12),
              if (widget.background case final sync?)
                ListenableBuilder(
                  listenable: sync,
                  builder: (context, _) => SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(t.backgroundSync),
                    subtitle: Text(t.backgroundNotice),
                    value: sync.enabled,
                    onChanged: _busy ? null : (value) => _toggle(sync, value),
                  ),
                ),
              if (widget.session case final NetworkMonitor monitor)
                NetworkActivityPanel(monitor: monitor),
              if (_notice == t.nearbyHint) Text(t.nearbyHint),
              Text(t.networkHint),
              for (final address in state.addresses)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 10),
                  child: SelectableText(address),
                ),
              TextField(
                controller: _address,
                maxLines: _retry && widget.session is RouteSession ? 3 : 1,
                enabled: !_busy,
                autocorrect: false,
                enableSuggestions: false,
                decoration: InputDecoration(
                  labelText: t.peerAddress,
                  helperMaxLines: 3,
                  helperText: _retry && widget.session is RouteSession
                      ? t.retryRoutes
                      : null,
                  border: const OutlineInputBorder(),
                ),
              ),
              if (widget.session is ReconnectSession)
                CheckboxListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.reconnect),
                  value: _retry,
                  onChanged: _busy
                      ? null
                      : (value) => setState(() => _retry = value ?? false),
                ),
              FilledButton(
                onPressed: _busy
                    ? null
                    : () => _run(
                        action: _connect,
                        notice: _retry ? t.retryQueued : t.dialQueued,
                      ),
                child: Text(t.connectPeer),
              ),
              OutlinedButton(
                onPressed: _busy ? null : () => _run(action: _stop),
                child: Text(t.stopNetwork),
              ),
            ] else if (state != null) ...[
              Wrap(
                spacing: 12,
                runSpacing: 8,
                children: [
                  if (widget.session is BootstrapSession &&
                      widget.session is TrustedPeerSession)
                    FilledButton.icon(
                      onPressed: _busy
                          ? null
                          : () => _review(
                              widget.session as TrustedPeerSession,
                              widget.session as BootstrapSession,
                            ),
                      icon: const Icon(Icons.checklist),
                      label: Text(t.reviewPeers),
                    ),

                  if (widget.session case final BootstrapSession session)
                    OutlinedButton.icon(
                      onPressed: _busy ? null : () => _nearby(session),
                      icon: const Icon(Icons.wifi),
                      label: Text(t.nearby),
                    ),
                ],
              ),
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(t.allowLan),
                subtitle: Text(t.localScope),
                value: _external,
                onChanged: _busy
                    ? null
                    : (value) => setState(() {
                        _external = value;
                        if (!value) {
                          _discover = false;
                          _probe = false;
                          _directory = false;
                        }
                      }),
              ),
              if (widget.session is BootstrapSession) ...[
                if (_external)
                  SwitchListTile(
                    contentPadding: EdgeInsets.zero,
                    title: Text(t.discoverPeers),
                    subtitle: Text(t.discoverNotice),
                    value: _discover,
                    onChanged: _busy
                        ? null
                        : (value) => setState(() => _discover = value),
                  ),
                TextField(
                  key: const ValueKey('bootstrap'),
                  controller: _seeds,
                  enabled: !_busy,
                  autocorrect: false,
                  enableSuggestions: false,
                  minLines: 1,
                  maxLines: 3,
                  decoration: InputDecoration(
                    labelText: t.bootstrapPeers,
                    helperText: t.bootstrapHint,
                    helperMaxLines: 3,
                    border: const OutlineInputBorder(),
                  ),
                ),
                if (widget.session case final TrustedPeerSession book)
                  Wrap(
                    children: [
                      TextButton(
                        onPressed: _busy
                            ? null
                            : () => _run(action: () => _load(book)),
                        child: const Text('Load saved peers'),
                      ),
                      TextButton(
                        onPressed: _busy ? null : () => _save(book),
                        child: const Text('Save startup list'),
                      ),
                      if (widget.session case final StartupSession book)
                        TextButton.icon(
                          onPressed: _busy ? null : () => _startup(book),
                          icon: Icon(
                            _automatic
                                ? Icons.toggle_on
                                : Icons.toggle_off_outlined,
                          ),
                          label: Text(
                            _automatic
                                ? 'Disable automatic startup'
                                : 'Connect on launch',
                          ),
                        ),
                    ],
                  ),
                const SizedBox(height: 12),
              ],
              if (_external && widget.session is DirectorySession)
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.directoryTitle),
                  subtitle: Text(t.directoryNotice),
                  value: _directory,
                  onChanged: _busy
                      ? null
                      : (v) => setState(() => _directory = v),
                ),
              if (_external && widget.session is TraversalSession)
                SwitchListTile(
                  contentPadding: EdgeInsets.zero,
                  title: Text(t.probeTitle),
                  subtitle: Text(t.probeNotice),
                  value: _probe,
                  onChanged: _busy ? null : (v) => setState(() => _probe = v),
                ),
              if (widget.session is RelaySession) ...[
                TextField(
                  key: const ValueKey('relay'),
                  controller: _relay,
                  maxLines: _probe ? 3 : 1,
                  enabled: !_busy,
                  autocorrect: false,
                  enableSuggestions: false,
                  decoration: InputDecoration(
                    labelText: t.relayEndpoint,
                    helperText: _probe ? t.relayPool : t.relayNotice,
                    helperMaxLines: 7,
                    border: const OutlineInputBorder(),
                  ),
                ),
                const SizedBox(height: 12),
              ],
              FilledButton(
                onPressed: _busy ? null : () => _run(action: _start),
                child: Text(t.startNetwork),
              ),
            ],
            if (_notice case final String notice when notice != t.nearbyHint)
              Semantics(liveRegion: true, child: Text(notice)),
            if (_busy) const LinearProgressIndicator(),
            TextButton.icon(
              onPressed: _busy ? null : () => _run(),
              icon: const Icon(Icons.refresh),
              label: Text(t.refresh),
            ),
          ],
        ),
      ),
    );
  }
}
