import 'package:buyer/app.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/features/cart/data/cart_api.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:buyer/features/orders/data/orders_api.dart';
import 'package:buyer/features/profile/data/profile_api.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';
import '../../support/cart_fakes.dart';
import '../../support/discovery_fakes.dart';
import '../../support/gate_fakes.dart';
import '../../support/location_fakes.dart';
import '../../support/orders_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class _Stores extends EmptyDiscoveryApi {
  @override
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async => const [
    StoreCard(
      id: 's1',
      name: 'Warung Bu Sri Dengan Nama Yang Cukup Panjang Sekali Untuk Uji',
      distanceM: 400,
      rating: 4.8,
      ratingCount: 10,
      isOpen: true,
      fee: 3000,
      minOrder: 10000,
    ),
    StoreCard(
      id: 's2',
      name: 'Sayur Pak Joko',
      distanceM: 900,
      rating: null,
      ratingCount: 0,
      isOpen: false,
      fee: 0,
      minOrder: 0,
    ),
  ];
}

class _Profile implements ProfileApi {
  @override
  Future<Profile> get() async => const Profile(
    fullName: 'Budi Uji',
    phone: '+6281234567890',
    waNotify: false,
  );
  @override
  dynamic noSuchMethod(Invocation i) => super.noSuchMethod(i);
}

Future<void> pumpApp(
  WidgetTester t, {
  Size size = const Size(360, 800),
  double textScale = 1.0,
}) async {
  t.view.devicePixelRatio = 1.0;
  t.view.physicalSize = size;
  t.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(t.view.reset);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
        authRepositoryProvider.overrideWithValue(
          FakeAuthRepository()..restored = buyerSession,
        ),
        secureStoreProvider.overrideWithValue(MemStore()),
        discoveryApiProvider.overrideWithValue(_Stores()),
        ordersApiProvider.overrideWithValue(FakeOrdersApi()),
        cartApiProvider.overrideWithValue(FakeCartApi()),
        profileApiProvider.overrideWithValue(_Profile()),
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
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

  testWidgets('C02 beranda: pencarian, chip, kartu toko; tanpa tombol Keluar', (
    t,
  ) async {
    await pumpApp(t);
    expect(byId('disc_search_input'), findsOneWidget);
    expect(byId('disc_radius_chip_3000'), findsOneWidget);
    expect(byId('discovery_view_toggle_map'), findsOneWidget);
    expect(byId('disc_store_card_s1'), findsOneWidget);
    expect(find.text('Buka'), findsOneWidget);
    expect(find.text('Tutup'), findsOneWidget);
    expect(byId('auth_logout_button'), findsNothing);
    for (final id in [
      'buyer_nav_home',
      'home_orders_button',
      'home_cart_button',
      'home_profile_button',
    ]) {
      expect(byId(id), findsOneWidget, reason: id);
    }
  });

  testWidgets('C08 pindah tab lalu Kembali sistem ke Beranda', (t) async {
    await pumpApp(t);
    await t.tap(byId('home_orders_button'));
    await t.pumpAndSettle();
    expect(byId('home_buyer'), findsNothing);
    await t.tap(byId('home_profile_button'));
    await t.pumpAndSettle();
    expect(byId('profile_name_input'), findsOneWidget);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(byId('home_buyer'), findsOneWidget);
  });

  testWidgets('C09 layar 320x568 teks 1,3: tab utama tanpa overflow', (
    t,
  ) async {
    await pumpApp(t, size: const Size(320, 568), textScale: 1.3);
    expect(t.takeException(), isNull);
    for (final id in [
      'home_orders_button',
      'home_cart_button',
      'home_profile_button',
      'buyer_nav_home',
    ]) {
      await t.tap(byId(id));
      await t.pumpAndSettle();
      expect(t.takeException(), isNull, reason: id);
    }
  });

  testWidgets('C09 tablet 800x1280: konten beranda dibatasi lebar', (t) async {
    await pumpApp(t, size: const Size(800, 1280));
    final w = t.getSize(byId('disc_store_card_s1')).width;
    expect(w, lessThanOrEqualTo(640));
  });
}
