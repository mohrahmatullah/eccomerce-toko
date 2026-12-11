import 'package:material_ui/material_ui.dart';

import 'app_tokens.dart';

/// ThemeData dari token desain (`app_tokens.dart` dibangkitkan; jangan menulis hex di sini).
/// Orange (`accent`) hanya untuk satu aksi utama per layar.
ThemeData buildAppTheme({Brightness brightness = Brightness.light}) {
  final dark = brightness == Brightness.dark;
  // Tema gelap [DERIVED]: token desain hanya mendefinisikan palet terang; permukaan memakai bawaan
  // ColorScheme.dark, aksen tetap dari token (kontras tema gelap belum diaudit).
  final scheme = dark
      ? ColorScheme.dark(
          primary: AppTokens.brand,
          onPrimary: AppTokens.onPrimary,
          secondary: AppTokens.accent,
          onSecondary: AppTokens.onAccent,
          error: AppTokens.danger,
        )
      : ColorScheme.light(
          primary: AppTokens.primary,
          onPrimary: AppTokens.onPrimary,
          secondary: AppTokens.accent,
          onSecondary: AppTokens.onAccent,
          surface: AppTokens.surface,
          onSurface: AppTokens.foreground,
          error: AppTokens.danger,
          outline: AppTokens.border,
        );
  return ThemeData(
    colorScheme: scheme,
    scaffoldBackgroundColor: dark ? null : AppTokens.background,
    // Inter dibundel di assets/fonts (pubspec.yaml).
    fontFamily: 'Inter',
    visualDensity: VisualDensity.standard,
    materialTapTargetSize: MaterialTapTargetSize.padded,
    filledButtonTheme: FilledButtonThemeData(
      style: FilledButton.styleFrom(
        minimumSize: const Size(AppTokens.touchMin, AppTokens.touchMin),
      ),
    ),
  );
}
