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
      if (!mounted) return;
      setState(() {
        _state = state;
        _notice = notice;
        _external = false;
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
        _notice = error is ArchiveException && error.code == 'RELAY_CONFLICT'
            ? t.relayConflict
            : error is ArchiveException && error.code == 'INVALID_ADDRESS'
            ? t.badAddress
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

  /// Request one listener using the current switches. Complete after the
  /// session accepts the request, or propagate its fixed error to the page.
  Future<void> _start() async {
    final session = widget.session;
    final listen = _external ? '/ip4/0.0.0.0/tcp/0' : null;
    final peers = _seeds.text
        .split('\n')
        .map((line) => line.trim())
        .where((line) => line.isNotEmpty)
        .toList();
    if (session is RelaySession && _relay.text.trim().isNotEmpty) {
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
              Text(t.networkHint),
              for (final address in state.addresses)
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 10),
                  child: SelectableText(address),
                ),
              TextField(
                controller: _address,
                enabled: !_busy,
                autocorrect: false,
                enableSuggestions: false,
                decoration: InputDecoration(
                  labelText: t.peerAddress,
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
                        action: () => _retry
                            ? (widget.session as ReconnectSession).connect(
                                _address.text.trim(),
                              )
                            : widget.session.dial(_address.text.trim()),
                        notice: _retry ? t.retryQueued : t.dialQueued,
                      ),
                child: Text(t.connectPeer),
              ),
              OutlinedButton(
                onPressed: _busy ? null : () => _run(action: _stop),
                child: Text(t.stopNetwork),
              ),
            ] else if (state != null) ...[
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(t.allowLan),
                subtitle: Text(t.localScope),
                value: _external,
                onChanged: _busy
                    ? null
                    : (value) => setState(() {
                        _external = value;
                        if (!value) _discover = false;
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
                const SizedBox(height: 12),
              ],
              if (widget.session is RelaySession) ...[
                TextField(
                  key: const ValueKey('relay'),
                  controller: _relay,
                  enabled: !_busy,
                  autocorrect: false,
                  enableSuggestions: false,
                  decoration: InputDecoration(
                    labelText: t.relayEndpoint,
                    helperText: t.relayNotice,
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
            if (_notice case final String notice)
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
