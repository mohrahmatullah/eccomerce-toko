import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/core/theme/theme_controller.dart';
import 'package:buyer/features/profile/data/profile_api.dart';
import 'package:buyer/features/profile/presentation/help_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';
import 'profile_test.dart' show FakeProfileApi;

Finder byId(String id) => find.bySemanticsIdentifier(id);

class _Offline extends FakeProfileApi {
  @override
  Future<String> dpoContact() async => throw const ApiException(
    status: 0,
    code: 'NETWORK_ERROR',
    message: networkErrorMessage,
  );
}

Future<void> pumpHelp(WidgetTester t, ProfileApi api, MemStore store) async {
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        profileApiProvider.overrideWithValue(api),
        secureStoreProvider.overrideWithValue(store),
      ],
      child: const MaterialApp(home: HelpPage()),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('C09 kontak DPO dari konfigurasi tampil dan FAQ ada', (t) async {
    final store = MemStore();
    await pumpHelp(t, FakeProfileApi()..dpo = 'dpo@daridanke.id', store);
    expect(byId('help_dpo_contact'), findsOneWidget);
    expect(find.textContaining('dpo@daridanke.id'), findsOneWidget);
    expect(byId('help_faq_list'), findsOneWidget);
    expect(store.m[dpoCacheKey], 'dpo@daridanke.id');
  });

  testWidgets('kontak belum diisi: pesan kosong, bukan elemen kontak', (
    t,
  ) async {
    await pumpHelp(t, FakeProfileApi(), MemStore());
    expect(byId('help_dpo_contact'), findsNothing);
    expect(find.text('Kontak DPO belum tersedia.'), findsOneWidget);
  });

  testWidgets('offline: memakai kontak terakhir yang tersimpan', (t) async {
    final store = MemStore()..m[dpoCacheKey] = 'dpo@lama.id';
    await pumpHelp(t, _Offline(), store);
    expect(find.textContaining('dpo@lama.id'), findsOneWidget);
  });

  test(
    'E07 tema gelap disimpan lokal dan dibaca ulang saat app dibuka',
    () async {
      final store = MemStore();
      final a = ProviderContainer(
        overrides: [secureStoreProvider.overrideWithValue(store)],
      );
      expect(a.read(themeModeProvider), ThemeMode.system);
      await a.read(themeModeProvider.notifier).set(ThemeMode.dark);
      expect(store.m[themeModeKey], 'dark');
      a.dispose();
      // "buka ulang app": container baru dengan penyimpanan yang sama
      final b = ProviderContainer(
        overrides: [secureStoreProvider.overrideWithValue(store)],
      );
      addTearDown(b.dispose);
      b.read(themeModeProvider);
      await Future<void>.delayed(Duration.zero);
      expect(b.read(themeModeProvider), ThemeMode.dark);
      expect(parseThemeMode('light'), ThemeMode.light);
      expect(parseThemeMode('aneh'), ThemeMode.system);
    },
  );
}
