import 'dart:convert';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'design_system/theme.dart';
import 'l10n/generated/strings.dart';

/// Start the offline nickname preview.
void main() => runApp(const MainApp());

/// Application root for the localized Material interface.
class MainApp extends StatelessWidget {
  /// Create the application with its own provider scope.
  const MainApp({super.key});

  /// Configure both brightness modes and the supported locales.
  @override
  Widget build(BuildContext context) => ProviderScope(
    child: MaterialApp(
      title: 'LotsOfUs',
      debugShowCheckedModeBanner: false,
      localizationsDelegates: const [
        Strings.delegate,
        ...GlobalMaterialLocalizations.delegates,
      ],
      supportedLocales: Strings.supportedLocales,
      theme: appTheme(Brightness.light),
      darkTheme: appTheme(Brightness.dark),
      home: const _NicknamePage(),
    ),
  );
}

/// Hold the draft nickname only for the current application session.
final _nickname = NotifierProvider<_Nickname, String>(_Nickname.new);

/// Normalize input before the preview validates its encoded length.
class _Nickname extends Notifier<String> {
  /// Start each new session with an empty draft.
  @override
  String build() => '';

  /// Trim surrounding whitespace before publishing the draft.
  void update(String input) => state = input.trim();
}

/// Edit the public name and enforce its UTF-8 byte limit.
class _NicknamePage extends ConsumerWidget {
  /// Create the nickname entry screen.
  const _NicknamePage();

  /// Keep submission and validation in sync with the current draft.
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    final name = ref.watch(_nickname);
    final tooLong = utf8.encode(name).length > 255;
    final canPreview = name.isNotEmpty && !tooLong;
    // Open a snapshot of the validated name without creating an account.
    void preview() {
      if (!canPreview) return;
      Navigator.of(context).push<void>(
        MaterialPageRoute<void>(builder: (_) => _Preview(name: name)),
      );
    }

    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: SizedBox(
              width: 400,
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Row(
                    children: [
                      DecoratedBox(
                        decoration: BoxDecoration(
                          color: theme.colorScheme.primary,
                          borderRadius: BorderRadius.circular(14),
                        ),
                        child: Padding(
                          padding: const EdgeInsets.all(10),
                          child: Icon(
                            Icons.groups_rounded,
                            size: 28,
                            color: theme.colorScheme.onPrimary,
                          ),
                        ),
                      ),
                      const SizedBox(width: 12),
                      Flexible(
                        child: Text(
                          'LotsOfUs',
                          style: theme.textTheme.titleLarge,
                        ),
                      ),
                    ],
                  ),
                  const SizedBox(height: 40),
                  Text(text.title, style: theme.textTheme.headlineMedium),
                  const SizedBox(height: 10),
                  Text(text.subtitle, style: theme.textTheme.bodyLarge),
                  const SizedBox(height: 28),
                  TextField(
                    onChanged: ref.read(_nickname.notifier).update,
                    onSubmitted: (_) => preview(),
                    decoration: InputDecoration(
                      labelText: text.name,
                      errorText: tooLong ? text.limit : null,
                      errorMaxLines: 3,
                      border: const OutlineInputBorder(),
                    ),
                  ),
                  const SizedBox(height: 18),
                  FilledButton(
                    onPressed: canPreview ? preview : null,
                    child: Text(text.preview),
                  ),
                  const SizedBox(height: 14),
                  Text(
                    text.note,
                    textAlign: TextAlign.center,
                    style: theme.textTheme.bodySmall,
                  ),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Display the proposed name and its visibility warning.
class _Preview extends StatelessWidget {
  /// Capture the current name for this preview.
  const _Preview({required this.name});

  /// The trimmed name shown to the user.
  final String name;

  /// Allow large text to scroll on compact screens.
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    return Scaffold(
      appBar: AppBar(),
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: SizedBox(
              width: 400,
              child: Column(
                children: [
                  const CircleAvatar(
                    radius: 36,
                    child: Icon(Icons.person_outline, size: 38),
                  ),
                  const SizedBox(height: 16),
                  Text(
                    name,
                    textAlign: TextAlign.center,
                    style: theme.textTheme.headlineMedium,
                  ),
                  const SizedBox(height: 32),
                  Text(text.visibility, style: theme.textTheme.titleMedium),
                  const SizedBox(height: 8),
                  Text(text.visible, textAlign: TextAlign.center),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
