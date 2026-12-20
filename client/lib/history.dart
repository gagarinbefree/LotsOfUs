import 'dart:async';

import 'package:material_ui/material_ui.dart';

import 'client_api.dart';
import 'l10n/generated/strings.dart';

/// Keep the saved local policy active for the lifetime of an attached archive.
class HistoryButton extends StatefulWidget {
  /// Use [session] for local maintenance. Await [onChanged] after cleanup or settings.
  /// Identify the archive control with [key].
  const HistoryButton({
    required this.session,
    required this.onChanged,
    super.key,
  });

  /// Archive-scoped policy operations.
  final HistorySession session;

  /// Reload counters after storage changes.
  final Future<void> Function() onChanged;

  /// Return isolated scheduling state for this attachment.
  @override
  State<HistoryButton> createState() => _HistoryButtonState();
}

/// Enforce calendar boundaries in Rust, without a second clock policy in Flutter.
class _HistoryButtonState extends State<HistoryButton> {
  /// Wake periodically while the archive remains attached.
  late final Timer _timer;

  /// Avoid queueing a second maintenance request on slow storage.
  bool _pending = false;

  /// Check the persisted window after attachment and once per minute thereafter.
  @override
  void initState() {
    super.initState();
    unawaited(_maintain());
    _timer = Timer.periodic(
      const Duration(minutes: 1),
      (_) => unawaited(_maintain()),
    );
  }

  /// Stop future maintenance when the account or archive is closed.
  @override
  void dispose() {
    _timer.cancel();
    super.dispose();
  }

  /// Enforce only an already saved choice and refresh counters if storage changed.
  /// Finish after notifying the parent, including when a failed pass detached storage.
  Future<void> _maintain() async {
    if (_pending) return;
    _pending = true;
    try {
      final report = await widget.session.maintainHistory();
      if (mounted && report.removed != '0') await widget.onChanged();
    } on ArchiveException {
      if (mounted) await widget.onChanged();
    } finally {
      _pending = false;
    }
  }

  /// Open local history settings and finish after refreshing the archive summary.
  Future<void> _open() async {
    await Navigator.of(context).push<void>(
      MaterialPageRoute(builder: (_) => HistoryPage(session: widget.session)),
    );
    if (mounted) await widget.onChanged();
  }

  /// Return the settings action localized for [context].
  @override
  Widget build(BuildContext context) => OutlinedButton.icon(
    onPressed: _open,
    icon: const Icon(Icons.history),
    label: Text(Strings.of(context).historyTitle),
  );
}

/// Local history selection with a separate confirmation before any finite window.
class HistoryPage extends StatefulWidget {
  /// Load and apply the preference through [session]. Identify the page with [key].
  const HistoryPage({required this.session, super.key});

  /// Policy controls for the same archive as the conversation list.
  final HistorySession session;

  /// Return an editor with its own uncommitted draft.
  @override
  State<HistoryPage> createState() => _HistoryPageState();
}

/// Keep draft changes separate from confirmed, durable history choices.
class _HistoryPageState extends State<HistoryPage> {
  /// Hold the user's draft without changing it after a failed validation.
  final _days = TextEditingController();

  /// Null until the saved preference has loaded.
  bool? _all;

  /// Prevent duplicate writes while native storage is busy.
  bool _busy = true;

  /// Show a fixed public error or cleanup result.
  String? _notice;

  /// Load the existing preference without applying a new policy.
  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  /// Release the numeric draft when leaving settings.
  @override
  void dispose() {
    _days.dispose();
    super.dispose();
  }

  /// Read the saved setting and finish after showing an editor or retry action.
  Future<void> _load() async {
    setState(() => _busy = true);
    try {
      final value = await widget.session.historyDays();
      if (!mounted) return;
      _all = value == 'all';
      _days.text = value == 'all' ? '30' : value;
    } on ArchiveException {
      _all = null;
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Confirm any finite selection and finish after reporting the local cleanup counts.
  Future<void> _apply() async {
    final t = Strings.of(context);
    final days = _all == true ? 'all' : _days.text;
    if (_all != true) {
      final accepted = await showDialog<bool>(
        context: context,
        builder: (ctx) => AlertDialog(
          scrollable: true,
          title: Text(t.limitHistory),
          content: Text(t.limitWarning(days)),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: Text(t.cancel),
            ),
            FilledButton(
              onPressed: () => Navigator.pop(ctx, true),
              child: Text(t.confirm),
            ),
          ],
        ),
      );
      if (!mounted || accepted != true) return;
    }
    setState(() => _busy = true);
    try {
      final report = await widget.session.setHistory(days);
      _notice = t.historyResult(report.removed, report.preserved);
    } on ArchiveException catch (error) {
      _notice = error.code == 'INVALID_PARAMS'
          ? t.historyInvalid
          : t.archiveUnavailable;
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  /// Return a scrollable settings form localized for [context].
  @override
  Widget build(BuildContext context) {
    final t = Strings.of(context);
    return Scaffold(
      appBar: AppBar(title: Text(t.historyTitle)),
      body: SafeArea(
        child: ListView(
          padding: const EdgeInsets.all(20),
          children: [
            Text(t.historyScope),
            if (_busy) const LinearProgressIndicator(),
            if (_all == null && !_busy)
              TextButton(onPressed: _load, child: Text(t.retry)),
            if (_all case final bool all) ...[
              SwitchListTile(
                contentPadding: EdgeInsets.zero,
                title: Text(t.keepAll),
                value: all,
                onChanged: _busy
                    ? null
                    : (value) => setState(() {
                        _all = value;
                        _notice = null;
                      }),
              ),
              if (!all)
                TextField(
                  controller: _days,
                  maxLength: 10,
                  keyboardType: TextInputType.number,
                  enabled: !_busy,
                  decoration: InputDecoration(
                    labelText: t.dayCount,
                    border: const OutlineInputBorder(),
                  ),
                ),
              FilledButton(
                onPressed: _busy ? null : _apply,
                child: Text(t.apply),
              ),
              if (_notice case final String notice)
                Semantics(liveRegion: true, child: Text(notice)),
            ],
          ],
        ),
      ),
    );
  }
}
