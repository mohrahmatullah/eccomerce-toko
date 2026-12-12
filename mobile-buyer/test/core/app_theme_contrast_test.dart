import 'dart:ui' show Brightness, Color;

import 'package:buyer/core/theme/app_theme.dart';
import 'package:flutter_test/flutter_test.dart';

/// Kontras WCAG 2.x antara dua warna opak.
double contrast(Color a, Color b) {
  final la = a.computeLuminance();
  final lb = b.computeLuminance();
  final hi = la > lb ? la : lb;
  final lo = la > lb ? lb : la;
  return (hi + 0.05) / (lo + 0.05);
}

// Audit WCAG AA tema gelap (BUY-PRF, A74): teks >= 4.5:1, batas/ikon >= 3:1.
void main() {
  final scheme = buildAppTheme(brightness: Brightness.dark).colorScheme;
  final bg = buildAppTheme(brightness: Brightness.dark).scaffoldBackgroundColor;

  final textPairs = <String, (Color, Color)>{
    'onSurface di surface': (scheme.onSurface, scheme.surface),
    'onSurface di background': (scheme.onSurface, bg),
    'onSurfaceVariant di surface': (scheme.onSurfaceVariant, scheme.surface),
    'onSurfaceVariant di background': (scheme.onSurfaceVariant, bg),
    'onPrimary di primary (tombol)': (scheme.onPrimary, scheme.primary),
    'primary sebagai teks di surface': (scheme.primary, scheme.surface),
    'primary sebagai teks di background': (scheme.primary, bg),
    'onSecondary di secondary (aksi utama)': (
      scheme.onSecondary,
      scheme.secondary,
    ),
    'secondary sebagai teks di surface': (scheme.secondary, scheme.surface),
    'error sebagai teks di surface': (scheme.error, scheme.surface),
    'error sebagai teks di background': (scheme.error, bg),
    'onError di error': (scheme.onError, scheme.error),
  };

  for (final e in textPairs.entries) {
    test('tema gelap: ${e.key} >= 4.5:1', () {
      expect(contrast(e.value.$1, e.value.$2), greaterThanOrEqualTo(4.5));
    });
  }

  test('tema gelap: garis tepi (outline) >= 3:1 terhadap surface', () {
    expect(contrast(scheme.outline, scheme.surface), greaterThanOrEqualTo(3.0));
  });
}
