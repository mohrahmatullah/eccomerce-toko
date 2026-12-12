import 'package:material_ui/material_ui.dart';

import 'app_tokens.dart';

/// ThemeData dari token desain (`app_tokens.dart` dibangkitkan; jangan menulis hex di sini).
/// Orange (`accent`) hanya untuk satu aksi utama per layar.
ThemeData buildAppTheme({Brightness brightness = Brightness.light}) {
  final dark = brightness == Brightness.dark;
  // Tema gelap [DERIVED]: token `dark-*` di tokens.json (kontras diaudit di test/core/theme/app_theme_contrast_test.dart).
  // Hijau `primary` terang dan oranye `accent` pastel dipakai karena versi terang gagal AA di latar gelap.
  final scheme = dark
      ? ColorScheme.dark(
          primary: AppTokens.darkPrimary,
          onPrimary: AppTokens.darkOnPrimary,
          secondary: AppTokens.darkAccent,
          onSecondary: AppTokens.darkOnAccent,
          surface: AppTokens.darkSurface,
          onSurface: AppTokens.darkForeground,
          onSurfaceVariant: AppTokens.darkMutedForeground,
          error: AppTokens.darkDanger,
          onError: AppTokens.darkOnDanger,
          outline: AppTokens.darkBorder,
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
    scaffoldBackgroundColor: dark
        ? AppTokens.darkBackground
        : AppTokens.background,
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
