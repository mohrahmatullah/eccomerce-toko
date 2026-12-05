import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/network/error_mapper.dart';
import 'package:seller/features/onboarding/data/store_api.dart';
import 'package:seller/features/onboarding/presentation/onboarding_page.dart';
import 'package:seller/features/store/presentation/store_page.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);
Finder input(String id) =>
    find.descendant(of: byId(id), matching: find.byType(TextField));

class FakeStoreApi implements StoreApi {
  MyStore? store;
  OnboardingDraft? draftValue;
  final saved = <(int, Map<String, dynamic>)>[];
  final uploads = <String>[];
  Map<String, dynamic>? submitted;
  Object? submitError;

  @override
  Future<MyStore?> myStore() async => store;
  @override
  Future<OnboardingDraft?> draft() async => draftValue;
  @override
  Future<void> saveDraft(int step, Map<String, dynamic> data) async =>
      saved.add((step, data));
  @override
  Future<String> upload(KycFile file, String purpose) async {
    uploads.add(purpose);
    return 'media-$purpose';
  }

  @override
  Future<void> submit(Map<String, dynamic> payload) async {
    if (submitError != null) throw submitError!;
    submitted = payload;
  }
}

class FakePicker implements FilePicker {
  @override
  Future<KycFile?> pick() async => KycFile(
    name: 'a.jpg',
    mime: 'image/jpeg',
    bytes: Uint8List.fromList([1, 2, 3]),
  );
}

MyStore storeWith(String status, {String? reason}) => MyStore(
  id: 's1',
  name: 'Warung Bu Sri',
  status: status,
  statusReason: reason,
  radiusM: 1500,
  openManual: false,
  openEffective: false,
  offline: false,
  locationPending: false,
);

Future<void> pump(WidgetTester t, Widget page, FakeStoreApi api) async {
  await t.pumpWidget(
    ProviderScope(
      key: UniqueKey(),
      overrides: [
        storeApiProvider.overrideWithValue(api),
        filePickerProvider.overrideWithValue(FakePicker()),
      ],
      child: MaterialApp.router(
        routerConfig: GoRouter(
          routes: [
            GoRoute(path: '/', builder: (_, _) => page),
            GoRoute(path: '/store', builder: (_, _) => const Text('toko')),
            GoRoute(
              path: '/onboarding',
              builder: (_, _) => const Text('daftar'),
            ),
          ],
        ),
      ),
    ),
  );
  await t.pumpAndSettle();
}

Future<void> tapId(WidgetTester t, String id) async {
  await t.ensureVisible(byId(id));
  await t.tap(byId(id));
  await t.pumpAndSettle();
}

Future<void> typeId(WidgetTester t, String id, String text) async {
  await t.enterText(input(id), text);
  await t.pump();
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('nama pendek ditahan; draft tidak disimpan', (t) async {
    final api = FakeStoreApi();
    await pump(t, const OnboardingPage(), api);
    await typeId(t, 'reg_name_input', 'ab');
    await typeId(t, 'reg_address_input', 'Jl. Mawar 5');
    await tapId(t, 'reg_next_button');
    expect(find.text('Nama toko 3 sampai 60 karakter.'), findsOneWidget);
    expect(api.saved, isEmpty);
  });

  testWidgets('langkah 1 valid menyimpan draft tanpa NIK dan maju', (t) async {
    final api = FakeStoreApi();
    await pump(t, const OnboardingPage(), api);
    await typeId(t, 'reg_name_input', 'Warung Bu Sri');
    await typeId(t, 'reg_address_input', 'Jl. Mawar 5');
    await tapId(t, 'reg_next_button');
    expect(api.saved.single.$1, 2);
    expect(api.saved.single.$2.keys, isNot(contains('ktp_nik')));
    expect(find.text('Langkah 2 dari 4'), findsWidgets);
  });

  testWidgets('melanjutkan dari draft tersimpan', (t) async {
    final api = FakeStoreApi()
      ..draftValue = const OnboardingDraft(
        step: 3,
        data: {'name': 'Warung Lama', 'address_text': 'Jl. X'},
      );
    await pump(t, const OnboardingPage(), api);
    expect(find.text('Langkah 3 dari 4'), findsWidgets);
  });

  testWidgets('tanpa dokumen: "Lengkapi semua dokumen KYC."', (t) async {
    final api = FakeStoreApi()
      ..draftValue = const OnboardingDraft(step: 3, data: {});
    await pump(t, const OnboardingPage(), api);
    await typeId(t, 'reg_nik_input', '3173014107900001');
    await tapId(t, 'reg_next_button');
    expect(find.text('Lengkapi semua dokumen KYC.'), findsOneWidget);
  });

  testWidgets('alur penuh mengunggah 3 dokumen dan mengirim', (t) async {
    final api = FakeStoreApi()
      ..draftValue = const OnboardingDraft(
        step: 3,
        data: {
          'name': 'Warung Bu Sri',
          'address_text': 'Jl. Mawar 5',
          'lat': '-6.1865',
          'lng': '106.8341',
          'radius': '1500',
        },
      );
    await pump(t, const OnboardingPage(), api);
    await typeId(t, 'reg_nik_input', '3173014107900001');
    await tapId(t, 'reg_ktp_button');
    await tapId(t, 'reg_selfie_button');
    await tapId(t, 'reg_front_button');
    await tapId(t, 'reg_next_button'); // ke langkah 4
    await tapId(t, 'reg_accept_checkbox');
    await tapId(t, 'reg_next_button'); // kirim
    expect(api.uploads, ['KTP', 'SELFIE', 'STORE']);
    expect(api.submitted!['ktp_nik'], '3173014107900001');
    expect(api.submitted!['radius_m'], 1500);
    expect((api.submitted!['media'] as Map)['selfie_ktp'], 'media-SELFIE');
  });

  testWidgets('galat server ditampilkan apa adanya', (t) async {
    final api = FakeStoreApi()
      ..submitError = const ApiException(
        status: 409,
        code: 'ALREADY_EXISTS',
        message: 'KTP sudah terdaftar.',
      )
      ..draftValue = const OnboardingDraft(
        step: 3,
        data: {
          'name': 'Warung Bu Sri',
          'address_text': 'Jl. Mawar 5',
          'lat': '-6.1865',
          'lng': '106.8341',
        },
      );
    await pump(t, const OnboardingPage(), api);
    await typeId(t, 'reg_nik_input', '3173014107900001');
    for (final id in [
      'reg_ktp_button',
      'reg_selfie_button',
      'reg_front_button',
    ]) {
      await tapId(t, id);
    }
    await tapId(t, 'reg_next_button');
    await tapId(t, 'reg_accept_checkbox');
    await tapId(t, 'reg_next_button');
    expect(find.text('KTP sudah terdaftar.'), findsOneWidget);
  });

  testWidgets('status toko: menunggu, ditolak dengan alasan', (t) async {
    final api = FakeStoreApi()..store = storeWith('PENDING_REVIEW');
    await pump(t, const StorePage(), api);
    expect(byId('review_status_pending'), findsOneWidget);

    final rejected = FakeStoreApi()
      ..store = storeWith('REJECTED', reason: 'Foto KTP buram');
    await pump(t, const StorePage(), rejected);
    expect(byId('review_status_rejected'), findsOneWidget);
    expect(find.text('Alasan: Foto KTP buram'), findsOneWidget);
  });
}
