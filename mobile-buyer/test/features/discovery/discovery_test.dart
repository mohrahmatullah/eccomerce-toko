import 'package:buyer/app.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/location/location_service.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:buyer/features/discovery/presentation/detail_pages.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';
import '../../support/location_fakes.dart';
import '../../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeDiscoveryApi implements DiscoveryApi {
  List<StoreCard> storeRows = const [
    StoreCard(
      id: 'a',
      name: 'Toko A',
      distanceM: 800,
      rating: 4.5,
      ratingCount: 3,
      isOpen: true,
      fee: 0,
      minOrder: 0,
    ),
  ];
  final storeCalls = <(double, double, int, String?)>[];
  final productCalls = <DiscoveryFilter>[];
  ProductDetail detail = const ProductDetail(
    id: 'p',
    name: 'Tomat',
    description: null,
    price: 18000,
    unit: 'kg',
    isAvailable: true,
    stockHint: 'Tersisa 3',
    storeName: 'Toko A',
  );

  @override
  Future<List<StoreCard>> stores(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async {
    storeCalls.add((s.lat, s.lng, radiusM, q));
    return storeRows;
  }

  @override
  Future<List<ProductCard>> products(
    Spot s, {
    required int radiusM,
    String? q,
    DiscoveryFilter filter = const DiscoveryFilter(),
  }) async {
    productCalls.add(filter);
    return const [];
  }

  @override
  Future<StoreDetail> store(Spot s, String id) async =>
      throw UnimplementedError();
  @override
  Future<List<ProductCard>> storeProducts(Spot s, String id) async => const [];
  @override
  Future<ProductDetail> product(Spot s, String id) async => detail;
  @override
  Future<List<Review>> reviews(String storeId) async => const [];
  @override
  Future<List<CategoryOption>> categories() async => const [
    CategoryOption('c1', 'Sayur'),
  ];
}

Future<void> pumpHome(
  WidgetTester t,
  FakeDiscoveryApi api,
  FakeLocationService loc,
  MemStore store,
) async {
  final repo = FakeAuthRepository()..restored = buyerSession;
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(loc),
        authRepositoryProvider.overrideWithValue(repo),
        secureStoreProvider.overrideWithValue(store),
        discoveryApiProvider.overrideWithValue(api),
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  test('format jarak, haversine, dan validasi harga', () {
    expect(formatKm(800), '0,8 km');
    expect(formatKm(1010), '1,0 km');
    expect(formatRupiah(18000), 'Rp18.000');
    expect(
      movedEnough(-6.2, 106.8166, -6.2, 106.8143),
      isTrue,
    ); // sekitar 250 m
    expect(
      movedEnough(-6.2, 106.8166, -6.2, 106.8157),
      isFalse,
    ); // sekitar 100 m
    expect(validatePriceRange('9000', '100'), isNotNull);
    expect(validatePriceRange('100', '9000'), isNull);
    expect(validatePriceRange('', ''), isNull);
    expect(validatePriceRange('-1', ''), isNotNull);
  });

  testWidgets(
    'beranda menampilkan toko; chip radius dikirim ke server dan disimpan lokal',
    (t) async {
      final api = FakeDiscoveryApi();
      final store = MemStore();
      await pumpHome(t, api, FakeLocationService(), store);
      expect(byId('disc_home'), findsOneWidget);
      expect(find.text('Toko A'), findsOneWidget);
      expect(api.storeCalls.last.$3, 3000);
      await t.tap(byId('disc_radius_chip_1000'));
      await t.pumpAndSettle();
      expect(api.storeCalls.last.$3, 1000);
      expect(store.m['ddk_discovery_radius'], '1000');
    },
  );

  testWidgets('area kosong menampilkan disc_empty_state', (t) async {
    final api = FakeDiscoveryApi()..storeRows = const [];
    await pumpHome(t, api, FakeLocationService(), MemStore());
    expect(byId('disc_empty_state'), findsOneWidget);
  });

  testWidgets(
    'pindah 250 m: refresh sekali setelah 5 detik; pindah 100 m: tidak',
    (t) async {
      final api = FakeDiscoveryApi();
      final loc = FakeLocationService();
      await pumpHome(t, api, loc, MemStore());
      final n0 = api.storeCalls.length;
      loc.fix = const DeviceFix(
        lat: -6.2001,
        lng: 106.8157,
        accuracyM: 8,
        isMock: false,
      ); // ~100 m
      await t.pump(const Duration(seconds: 5));
      await t.pumpAndSettle();
      expect(api.storeCalls.length, n0);
      loc.fix = const DeviceFix(
        lat: -6.2001,
        lng: 106.8143,
        accuracyM: 8,
        isMock: false,
      ); // ~250 m dari awal
      await t.pump(const Duration(seconds: 5));
      await t.pumpAndSettle();
      expect(api.storeCalls.length, n0 + 1);
      await t.pump(const Duration(seconds: 5));
      await t.pumpAndSettle();
      expect(
        api.storeCalls.length,
        n0 + 1,
        reason: 'tanpa perpindahan lagi tidak refresh',
      );
    },
  );

  testWidgets(
    'lembar filter: harga min > maks ditolak inline, valid diterapkan',
    (t) async {
      final api = FakeDiscoveryApi();
      await pumpHome(t, api, FakeLocationService(), MemStore());
      await t.tap(byId('disc_filter_button'));
      await t.pumpAndSettle();
      await t.enterText(
        find.descendant(
          of: byId('disc_filter_price_min'),
          matching: find.byType(TextField),
        ),
        '9000',
      );
      await t.enterText(
        find.descendant(
          of: byId('disc_filter_price_max'),
          matching: find.byType(TextField),
        ),
        '100',
      );
      await t.tap(byId('disc_filter_apply'));
      await t.pumpAndSettle();
      expect(
        find.text('Harga minimum tidak boleh lebih besar dari maksimum.'),
        findsOneWidget,
      );
      await t.enterText(
        find.descendant(
          of: byId('disc_filter_price_max'),
          matching: find.byType(TextField),
        ),
        '20000',
      );
      await t.tap(byId('disc_filter_open_only'));
      await t.tap(byId('disc_filter_apply'));
      await t.pumpAndSettle();
      expect(api.productCalls.last.minPrice, 9000);
      expect(api.productCalls.last.maxPrice, 20000);
      expect(api.productCalls.last.openOnly, isTrue);
    },
  );

  testWidgets(
    'detail produk: "Tersisa 3" dan tombol tambah nonaktif bila tak tersedia',
    (t) async {
      final api = FakeDiscoveryApi();
      Future<void> open() async {
        await t.pumpWidget(
          ProviderScope(
            overrides: [discoveryApiProvider.overrideWithValue(api)],
            child: MaterialApp(
              home: ProductDetailPage(
                key: UniqueKey(),
                productId: 'p',
                spot: const Spot(-6.2, 106.8166),
              ),
            ),
          ),
        );
        await t.pumpAndSettle();
      }

      await open();
      expect(find.text('Tersisa 3'), findsOneWidget);
      expect(
        t.widget<FilledButton>(find.byType(FilledButton)).onPressed,
        isNotNull,
      );
      api.detail = const ProductDetail(
        id: 'p',
        name: 'Tomat',
        description: null,
        price: 18000,
        unit: 'kg',
        isAvailable: false,
        stockHint: null,
        storeName: 'Toko A',
      );
      await open();
      expect(
        t.widget<FilledButton>(find.byType(FilledButton)).onPressed,
        isNull,
      );
    },
  );
}
