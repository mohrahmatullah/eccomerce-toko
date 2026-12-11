import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

import '../providers.dart';

const themeModeKey = 'ddk_theme_mode';

ThemeMode parseThemeMode(String? v) => switch (v) {
  'light' => ThemeMode.light,
  'dark' => ThemeMode.dark,
  _ => ThemeMode.system,
};

/// Pilihan tema terang/gelap/sistem, disimpan lokal (Keystore store) dan dibaca saat app dibuka.
class ThemeController extends Notifier<ThemeMode> {
  @override
  ThemeMode build() {
    Future.microtask(_load);
    return ThemeMode.system;
  }

  var _chosen = false;

  Future<void> _load() async {
    final saved = await ref.read(secureStoreProvider).read(themeModeKey);
    // Pilihan pengguna yang datang lebih dulu tidak boleh ditimpa hasil baca yang terlambat.
    if (!ref.mounted || _chosen) return;
    state = parseThemeMode(saved);
  }

  Future<void> set(ThemeMode mode) async {
    _chosen = true;
    state = mode;
    await ref.read(secureStoreProvider).write(themeModeKey, mode.name);
  }
}

final themeModeProvider = NotifierProvider<ThemeController, ThemeMode>(
  ThemeController.new,
);
