import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/profile/data/profile_api.dart';
import 'package:buyer/features/profile/presentation/profile_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeProfileApi implements ProfileApi {
  Profile profile = const Profile(
    fullName: 'Budi Uji',
    phone: '+6281234567890',
    waNotify: false,
  );
  final saved = <String>[];
  final waCalls = <bool>[];
  var exports = 0;
  ApiException? saveError;
  String dpo = '';

  @override
  Future<Profile> get() async => profile;

  @override
  Future<void> saveName(String fullName) async {
    if (saveError != null) throw saveError!;
    saved.add(fullName);
    profile = Profile(
      fullName: fullName,
      phone: profile.phone,
      waNotify: profile.waNotify,
    );
  }

  @override
  Future<void> setWaNotify(bool value) async => waCalls.add(value);

  @override
  Future<void> requestExport() async => exports++;

  @override
  Future<String> dpoContact() async => dpo;
}

Future<MemStore> pump(WidgetTester t, FakeProfileApi api) async {
  t.view.physicalSize = const Size(800, 3200);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  final store = MemStore();
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        profileApiProvider.overrideWithValue(api),
        secureStoreProvider.overrideWithValue(store),
      ],
      child: MaterialApp.router(
        routerConfig: GoRouter(
          routes: [
            GoRoute(path: '/', builder: (_, _) => const ProfilePage()),
            GoRoute(
              path: '/help',
              builder: (_, _) => const Scaffold(body: Text('halaman bantuan')),
            ),
          ],
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
  return store;
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  test('validasi nama sama dengan server', () {
    expect(validateName('A'), isNotNull);
    expect(validateName(' ${'x' * 61} '), isNotNull);
    expect(validateName('Bu\u0007di'), isNotNull);
    expect(validateName('  Budi  '), isNull);
  });

  testWidgets('C01 ubah nama: tersimpan dan nama baru tampil', (t) async {
    final api = FakeProfileApi();
    await pump(t, api);
    expect(find.text('Budi Uji'), findsOneWidget);
    await t.enterText(find.byType(TextField).first, 'Budi Santoso');
    await t.tap(byId('profile_save'));
    await t.pumpAndSettle();
    expect(api.saved, ['Budi Santoso']);
    expect(find.text('Profil tersimpan'), findsOneWidget);
    expect(find.text('Budi Santoso'), findsOneWidget);
  });

  testWidgets('nama 1 karakter: galat di kolom, tanpa request', (t) async {
    final api = FakeProfileApi();
    await pump(t, api);
    await t.enterText(find.byType(TextField).first, 'B');
    await t.tap(byId('profile_save'));
    await t.pumpAndSettle();
    expect(find.text('Nama harus 2-60 karakter.'), findsOneWidget);
    expect(api.saved, isEmpty);
  });

  testWidgets('galat server ditampilkan, bukan diam', (t) async {
    final api = FakeProfileApi()
      ..saveError = const ApiException(
        status: 400,
        code: 'VALIDATION_ERROR',
        message: 'Input tidak valid.',
      );
    await pump(t, api);
    await t.enterText(find.byType(TextField).first, 'Budi Baru');
    await t.tap(byId('profile_save'));
    await t.pumpAndSettle();
    expect(byId('profile_error'), findsOneWidget);
    expect(find.text('Input tidak valid.'), findsOneWidget);
  });

  testWidgets('C02 toggle WhatsApp memanggil API', (t) async {
    final api = FakeProfileApi();
    await pump(t, api);
    await t.tap(find.byType(Switch));
    await t.pumpAndSettle();
    expect(api.waCalls, [true]);
    expect(t.widget<Switch>(find.byType(Switch)).value, isTrue);
  });

  testWidgets('minta ekspor data dan buka bantuan; versi aplikasi tampil', (
    t,
  ) async {
    final api = FakeProfileApi();
    await pump(t, api);
    expect(find.textContaining('Versi aplikasi'), findsOneWidget);
    await t.ensureVisible(byId('profile_export_request'));
    await t.tap(byId('profile_export_request'));
    await t.pumpAndSettle();
    expect(api.exports, 1);
    await t.ensureVisible(byId('profile_help'));
    await t.tap(byId('profile_help'));
    await t.pumpAndSettle();
    expect(find.text('halaman bantuan'), findsOneWidget);
  });
}
