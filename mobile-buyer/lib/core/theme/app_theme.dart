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
  return themeFor(
    scheme,
    dark ? AppTokens.darkBackground : AppTokens.background,
  );
}

/// Tema lengkap kedua app (kartu bayangan lembut tanpa garis, kolom terisi, tombol 48 px).
/// Salinan identik ada di app buyer; ubah di kedua file bersamaan.
ThemeData themeFor(ColorScheme scheme, Color background) => ThemeData(
  colorScheme: scheme,
  scaffoldBackgroundColor: background,
  // Inter dibundel di assets/fonts (pubspec.yaml).
  fontFamily: 'Inter',
  visualDensity: VisualDensity.standard,
  materialTapTargetSize: MaterialTapTargetSize.padded,
  appBarTheme: AppBarThemeData(
    backgroundColor: scheme.surface,
    foregroundColor: scheme.onSurface,
    elevation: 0,
    scrolledUnderElevation: 1,
    surfaceTintColor: const Color(0x00000000),
    centerTitle: false,
    titleTextStyle: TextStyle(
      fontFamily: 'Inter',
      fontSize: 18,
      fontWeight: FontWeight.w600,
      color: scheme.onSurface,
    ),
  ),
  cardTheme: CardThemeData(
    color: scheme.surface,
    elevation: 2,
    shadowColor: const Color(0x1F0F1F18),
    surfaceTintColor: const Color(0x00000000),
    margin: const EdgeInsets.symmetric(vertical: 6),
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
  ),
  inputDecorationTheme: InputDecorationThemeData(
    filled: true,
    fillColor: scheme.surface,
    contentPadding: const EdgeInsets.symmetric(horizontal: 14, vertical: 14),
    border: OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.outline),
    ),
    enabledBorder: OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.outline),
    ),
    focusedBorder: OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.primary, width: 2),
    ),
    errorBorder: OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.error),
    ),
    focusedErrorBorder: OutlineInputBorder(
      borderRadius: BorderRadius.circular(12),
      borderSide: BorderSide(color: scheme.error, width: 2),
    ),
  ),
  filledButtonTheme: FilledButtonThemeData(
    style: FilledButton.styleFrom(
      minimumSize: const Size(AppTokens.touchMin, 48),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      textStyle: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15),
    ),
  ),
  outlinedButtonTheme: OutlinedButtonThemeData(
    style: OutlinedButton.styleFrom(
      minimumSize: const Size(AppTokens.touchMin, 48),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      side: BorderSide(color: scheme.outline),
      textStyle: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15),
    ),
  ),
  textButtonTheme: TextButtonThemeData(
    style: TextButton.styleFrom(
      minimumSize: const Size(AppTokens.touchMin, AppTokens.touchMin),
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
      textStyle: const TextStyle(fontWeight: FontWeight.w600),
    ),
  ),
  chipTheme: ChipThemeData(
    shape: const StadiumBorder(),
    side: BorderSide.none,
    backgroundColor: scheme.surface,
    selectedColor: scheme.primary,
    labelStyle: TextStyle(
      fontWeight: FontWeight.w600,
      fontSize: 13,
      color: scheme.onSurface,
    ),
    secondaryLabelStyle: TextStyle(
      fontWeight: FontWeight.w600,
      fontSize: 13,
      color: scheme.onPrimary,
    ),
    checkmarkColor: scheme.onPrimary,
    elevation: 1,
    pressElevation: 0,
    padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 8),
  ),
  navigationBarTheme: NavigationBarThemeData(
    backgroundColor: scheme.surface,
    surfaceTintColor: const Color(0x00000000),
    elevation: 3,
    height: 68,
    indicatorColor: AppTokens.primarySoft,
    labelBehavior: NavigationDestinationLabelBehavior.alwaysShow,
    labelTextStyle: WidgetStateProperty.resolveWith(
      (s) => TextStyle(
        fontSize: 12,
        fontWeight: FontWeight.w600,
        color: s.contains(WidgetState.selected)
            ? scheme.primary
            : scheme.onSurfaceVariant,
      ),
    ),
    iconTheme: WidgetStateProperty.resolveWith(
      (s) => IconThemeData(
        size: 24,
        color: s.contains(WidgetState.selected)
            ? scheme.primary
            : scheme.onSurfaceVariant,
      ),
    ),
  ),
  listTileTheme: ListTileThemeData(
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
    minVerticalPadding: 8,
    contentPadding: const EdgeInsets.symmetric(horizontal: 16),
  ),
  snackBarTheme: SnackBarThemeData(
    behavior: SnackBarBehavior.floating,
    shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(12)),
  ),
  dividerTheme: DividerThemeData(color: scheme.outline, space: 1, thickness: 1),
  pageTransitionsTheme: const PageTransitionsTheme(
    builders: {TargetPlatform.android: FadeForwardsPageTransitionsBuilder()},
  ),
);
