import 'package:material_ui/material_ui.dart';

import 'app_tokens.dart';

/// ThemeData dari token desain (`app_tokens.dart` dibangkitkan; jangan menulis hex di sini).
/// Orange (`accent`) hanya untuk satu aksi utama per layar.
ThemeData buildAppTheme() {
  final scheme = ColorScheme.light(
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
    scaffoldBackgroundColor: AppTokens.background,
    // TODO(font): Inter belum dibundel (assets/fonts); sementara jatuh ke font sistem.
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
