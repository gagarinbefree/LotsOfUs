import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'device.dart';
import 'l10n/generated/strings.dart';
import 'client_api.dart';
import 'portable_home.dart';
import 'session.dart';

/// Review a public name, back up a new local account and keep its session alive.
class RegistrationPage extends StatefulWidget {
  /// Start with the checked [name] and native [core]. The optional [key] identifies the route content.
  /// Offer storage after confirmation when [target] is available.
  const RegistrationPage({
    required this.name,
    required this.core,
    this.target,
    super.key,
  });

  /// Optional local persistence destination.
  final SaveTarget? target;

  /// Public spelling accepted by Rust.
  final String name;

  /// Creates an independent account only on explicit request.
  final AccountCore core;

  /// Return isolated state for this registration attempt.
  @override
  State<RegistrationPage> createState() => _RegistrationState();
}

/// Keep sensitive display data local to the visible route, outside provider observers.
class _RegistrationState extends State<RegistrationPage>
    with WidgetsBindingObserver {
  /// Own the device until the user leaves this route.
  Registration? _session;

  /// Public account ID available after the backup is discarded.
  String? _id;

  /// Transient words held only while the list is visible.
  List<String>? _words;

  /// Remember whether the user checked the backup acknowledgement.
  bool _saved = false;

  /// Prevent duplicate registration while Rust generates the device.
  bool _busy = false;

  /// Display only a fixed message on failure.
  bool _failed = false;

  /// Subscribe to visibility changes when the page is mounted.
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
  }

  /// Remove the observer and release all native state when the route goes away.
  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _words = null;
    _session?.dispose();
    super.dispose();
  }

  /// Hide the words when [state] leaves the foreground. Never reveal on resume.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state != AppLifecycleState.resumed && _words != null) _hide();
  }

  /// Clear both the display copy and consent on every interruption.
  void _hide() => setState(() {
    _words = null;
    _saved = false;
  });

  /// Request one fresh device and complete after adopting or releasing its handle.
  Future<void> _create() async {
    if (_busy || _session != null) return;
    setState(() {
      _busy = true;
      _failed = false;
    });
    Registration? created;
    try {
      created = await widget.core.register(widget.name);
    } on Object {
      // Do not expose native diagnostics through Flutter error reports.
      created = null;
    }
    if (!mounted) {
      created?.dispose();
      return;
    }
    setState(() {
      _session = created;
      _failed = created == null;
      _busy = false;
    });
  }

  /// Reveal the pending backup on demand, or fail closed on a malformed result.
  void _show() {
    if (WidgetsBinding.instance.lifecycleState != AppLifecycleState.resumed) {
      return;
    }
    try {
      final words = _session?.reveal()?.split(' ');
      if (words != null && words.length == 24 && !words.contains('')) {
        setState(() => _words = words);
        return;
      }
    } on Object {
      // A broken handle must never produce a partial backup.
    }
    setState(() => _failed = true);
  }

  /// Confirm exactly once after acknowledgement and keep only the public ID in Dart.
  void _finish() {
    if (!_saved || _words == null || _id != null) return;
    _hide();
    try {
      _id = _session?.confirm();
    } on Object {
      // The backup may have been consumed. Do not retry with a different device.
    }
    setState(() => _failed = _id == null);
  }

  /// Hide the backup before asking to discard this device. Complete after the decision.
  Future<void> _leave() async {
    _hide();
    await requestSessionExit(context);
  }

  /// Use [context] to return the current step in a scrollable Material layout.
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    final title = theme.textTheme.headlineSmall;
    final id = _id;
    final words = _words;
    if (_session case final PortableSession active when id != null) {
      return PortableHome(session: active);
    }
    return PopScope<void>(
      canPop: _session == null,
      onPopInvokedWithResult: (popped, _) {
        if (!popped && _session != null) unawaited(_leave());
      },
      child: Scaffold(
        appBar: AppBar(
          title: Text(
            _session == null
                ? '1 of 3 • Review'
                : id == null
                ? '2 of 3 • Back up'
                : '3 of 3 • Ready',
            style: theme.textTheme.titleMedium,
          ),
          bottom: PreferredSize(
            preferredSize: const Size.fromHeight(4),
            child: LinearProgressIndicator(
              value: _session == null
                  ? 1 / 3
                  : id == null
                  ? 2 / 3
                  : 1,
            ),
          ),
        ),
        body: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              key: ValueKey(
                id != null
                    ? 'ready'
                    : _session != null
                    ? 'backup'
                    : 'preview',
              ),
              padding: const EdgeInsets.fromLTRB(24, 8, 24, 28),
              child: SizedBox(
                width: 480,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (_session == null) ...[
                      const Center(
                        child: CircleAvatar(
                          radius: 32,
                          child: Icon(Icons.person_outline, size: 36),
                        ),
                      ),
                      const SizedBox(height: 12),
                      Text(
                        widget.name,
                        textAlign: TextAlign.center,
                        style: title,
                      ),
                      TextButton.icon(
                        onPressed: _busy ? null : () => Navigator.pop(context),
                        icon: const Icon(Icons.edit_outlined),
                        label: const Text('Edit nickname'),
                      ),
                      const SizedBox(height: 12),
                      Text(text.visibility, style: theme.textTheme.titleMedium),
                      const SizedBox(height: 6),
                      Text(text.visible),
                      const SizedBox(height: 16),
                      DecoratedBox(
                        decoration: BoxDecoration(
                          color: theme.colorScheme.secondaryContainer,
                          borderRadius: BorderRadius.circular(16),
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(16),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: [
                              Text(
                                text.warningTitle,
                                style: theme.textTheme.titleMedium,
                              ),
                              const SizedBox(height: 8),
                              Text(text.warning),
                            ],
                          ),
                        ),
                      ),
                      const SizedBox(height: 16),
                      Text(text.temporary),
                      if (_failed)
                        Text(
                          text.createFailed,
                          style: TextStyle(color: theme.colorScheme.error),
                        ),
                      const SizedBox(height: 20),
                      FilledButton(
                        onPressed: _busy ? null : _create,
                        child: _busy
                            ? const SizedBox.square(
                                dimension: 22,
                                child: CircularProgressIndicator(
                                  strokeWidth: 2,
                                ),
                              )
                            : Text(text.create),
                      ),
                    ] else if (id != null) ...[
                      Icon(
                        Icons.check_circle_outline,
                        size: 52,
                        color: theme.colorScheme.primary,
                      ),
                      const SizedBox(height: 16),
                      Text(
                        text.ready,
                        style: title,
                        textAlign: TextAlign.center,
                      ),
                      const SizedBox(height: 8),
                      Text(
                        widget.name,
                        style: theme.textTheme.titleLarge,
                        textAlign: TextAlign.center,
                      ),
                      const SizedBox(height: 24),
                      Text(text.done),
                      const SizedBox(height: 12),
                      RememberDevice(device: _session!, target: widget.target),
                      const SizedBox(height: 20),
                      PublicIdentifiers(
                        accountId: id,
                        journalId: _session!.journalId,
                      ),
                    ] else ...[
                      Text(text.backupTitle, style: title),
                      const SizedBox(height: 10),
                      Text(text.backupHint),
                      const SizedBox(height: 16),
                      if (_failed)
                        Text(
                          text.backupError,
                          style: TextStyle(color: theme.colorScheme.error),
                        )
                      else if (words == null)
                        FilledButton.icon(
                          onPressed: _show,
                          icon: const Icon(Icons.visibility_outlined),
                          label: Text(text.show),
                        )
                      else ...[
                        OutlinedButton.icon(
                          onPressed: _hide,
                          icon: const Icon(Icons.visibility_off_outlined),
                          label: Text(text.hide),
                        ),
                        const SizedBox(height: 16),
                        _WordList(words),
                        CheckboxListTile(
                          contentPadding: EdgeInsets.zero,
                          controlAffinity: ListTileControlAffinity.leading,
                          value: _saved,
                          title: Text(text.saved),
                          onChanged: (value) =>
                              setState(() => _saved = value ?? false),
                        ),
                        FilledButton(
                          onPressed: _saved ? _finish : null,
                          child: Text(text.finish),
                        ),
                      ],
                    ],
                    if (_session != null) ...[
                      const SizedBox(height: 12),
                      TextButton(onPressed: _leave, child: Text(text.exit)),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Number the backup in reading order without using an editable or selectable field.
class _WordList extends StatelessWidget {
  /// Display [words] only for this visible review step.
  const _WordList(this.words);

  /// Temporary display copy, never written to storage or a restoration bucket.
  final List<String> words;

  /// Use [context] to fit one to three columns to the available width and text scale.
  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final width = MediaQuery.textScalerOf(context).scale(16) * 9;
    return LayoutBuilder(
      builder: (context, constraints) {
        final columns = (constraints.maxWidth / width).floor().clamp(1, 3);
        return Wrap(
          runSpacing: 8,
          spacing: 8,
          children: [
            for (var i = 0; i < words.length; i++)
              Container(
                width: (constraints.maxWidth - 8 * (columns - 1)) / columns,
                padding: const EdgeInsets.symmetric(
                  horizontal: 10,
                  vertical: 12,
                ),
                decoration: BoxDecoration(
                  color: theme.colorScheme.surfaceContainerHigh,
                  borderRadius: BorderRadius.circular(12),
                ),
                child: Row(
                  children: [
                    Text('${i + 1}.', style: theme.textTheme.labelMedium),
                    const SizedBox(width: 8),
                    Flexible(
                      child: Text(
                        words[i],
                        key: ValueKey('backup-$i'),
                        style: theme.textTheme.titleMedium,
                      ),
                    ),
                  ],
                ),
              ),
          ],
        );
      },
    );
  }
}
