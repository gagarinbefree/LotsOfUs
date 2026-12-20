import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Control an archive's listener separately from contact cards and message identities.
class NetworkPage extends StatefulWidget {
  /// Use [session] for explicit network operations. Identify this page by [key].
  const NetworkPage({required this.session, super.key});

  /// Network controls attached to the active device.
  final NetworkSession session;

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
        _retry = false;
      });
    } on Object catch (error) {
      if (!mounted) return;
      final t = Strings.of(context);
      setState(() {
        _notice = error is ArchiveException && error.code == 'INVALID_ADDRESS'
            ? t.badAddress
            : t.netFailure;
      });
    } finally {
      if (mounted) setState(() => _busy = false);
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
                onPressed: _busy
                    ? null
                    : () => _run(action: widget.session.stopNetwork),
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
                    : (value) => setState(() => _external = value),
              ),
              FilledButton(
                onPressed: _busy
                    ? null
                    : () => _run(
                        action: () async {
                          await widget.session.startNetwork(
                            listen: _external ? '/ip4/0.0.0.0/tcp/0' : null,
                          );
                        },
                      ),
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
