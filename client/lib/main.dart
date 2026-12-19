import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import 'design_system/theme.dart';
import 'l10n/generated/strings.dart';
import 'native_core.dart';
import 'nickname.dart';

/// Start without arguments and complete once the native status has reached Flutter.
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final validator = await openNativeCore();
  runApp(MainApp(validator: validator));
}

/// Application root for the localized Material interface.
class MainApp extends StatelessWidget {
  /// Create an isolated application with [validator] or a startup error if null.
  /// The optional [key] identifies this root across widget rebuilds.
  const MainApp({required this.validator, super.key});

  /// The shared native validator, absent when the bridge could not load.
  final NicknameValidator? validator;

  /// Use [context] to return the English application with the requested brightness.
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
      home: switch (validator) {
        final NicknameValidator core => _NicknamePage(validator: core),
        null => const _StartupError(),
      },
    ),
  );
}

/// Report initialization failure without exposing library paths or device data.
class _StartupError extends StatelessWidget {
  /// Create a static, read-only error page with no input.
  const _StartupError();

  /// Resolve text from [context] and return a scrollable failure message.
  @override
  Widget build(BuildContext context) {
    final text = Strings.of(context);
    return Scaffold(
      body: SafeArea(
        child: Center(
          child: SingleChildScrollView(
            padding: const EdgeInsets.all(24),
            child: Column(
              children: [
                Text(
                  text.unavailableTitle,
                  style: Theme.of(context).textTheme.titleLarge,
                ),
                const SizedBox(height: 12),
                Text(text.unavailableBody, textAlign: TextAlign.center),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Share the last validation result for the lifetime of the app.
final _nickname = NotifierProvider<_Nickname, NicknameResult>(_Nickname.new);

/// Hold the bridge result without duplicating protocol checks in Dart.
class _Nickname extends Notifier<NicknameResult> {
  /// Return an empty, unsubmitted draft for each new provider scope.
  @override
  NicknameResult build() => (name: '', tooLong: false);

  /// Check [input] through [validator] and publish its result without returning a value.
  void update(String input, NicknameValidator validator) =>
      state = validator.check(input);
}

/// Edit the public name with the same validation used for registration.
class _NicknamePage extends ConsumerWidget {
  /// Bind this editor to [validator] for the current session.
  const _NicknamePage({required this.validator});

  /// The validation port used on every input change.
  final NicknameValidator validator;

  /// Use [context] for presentation and [ref] for state. Return the editor page.
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final text = Strings.of(context);
    final theme = Theme.of(context);
    final (name: name, tooLong: tooLong) = ref.watch(_nickname);
    final canPreview = name.isNotEmpty;
    // Take no arguments and open the current valid name without returning route data.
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
                    onChanged: (input) =>
                        ref.read(_nickname.notifier).update(input, validator),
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
  /// Create a read-only preview of the validated [name].
  const _Preview({required this.name});

  /// The trimmed name shown to the user.
  final String name;

  /// Resolve theme and copy from [context] and return a scrollable name preview.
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
