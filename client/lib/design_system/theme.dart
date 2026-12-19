import 'package:material_ui/material_ui.dart';

/// Build a shared color scheme and touch target size for the requested brightness.
ThemeData appTheme(Brightness brightness) {
  final colors = ColorScheme.fromSeed(
    seedColor: const Color(0xff5146be),
    brightness: brightness,
  );
  return ThemeData(
    colorScheme: colors,
    filledButtonTheme: const FilledButtonThemeData(
      style: ButtonStyle(minimumSize: WidgetStatePropertyAll(Size(64, 52))),
    ),
  );
}
