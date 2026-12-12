import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:buyer/features/discovery/presentation/detail_pages.dart';
import 'package:buyer/features/discovery/presentation/discovery_widgets.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/discovery_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

const _spot = Spot(-6.2, 106.8166);

const _card = StoreCard(
  id: 's1',
  name: 'Toko Uji A',
  distanceM: 800,
  rating: 4.5,
  ratingCount: 3,
  isOpen: true,
  fee: 3000,
  minOrder: 10000,
);

const _product = ProductCard(
  id: 'p1',
  name: 'Tomat Segar',
  price: 18000,
  unit: 'kg',
  storeName: 'Toko Uji A',
  distanceM: 800,
  stockHint: 'Tersisa 3',
);

class StoreApiFake extends EmptyDiscoveryApi {
  StoreDetail detail = const StoreDetail(
    card: _card,
    description: 'Sayur segar dari kebun sendiri.',
    radiusM: 3000,
  );
  List<ProductCard> storeProductRows = const [_product];
  List<Review> reviewRows = const [Review(5, 'Segar sekali')];
  Object? storeError;
  Object? reviewError;
  var storeCalls = 0;

  @override
  Future<StoreDetail> store(Spot s, String id) async {
    storeCalls++;
    if (storeError != null) throw storeError!;
    return detail;
  }

  @override
  Future<List<ProductCard>> storeProducts(Spot s, String id) async =>
      storeProductRows;

  @override
  Future<List<Review>> reviews(String storeId) async {
    if (reviewError != null) throw reviewError!;
    return reviewRows;
  }

  @override
  Future<ProductDetail> product(Spot s, String id) async => const ProductDetail(
    id: 'p1',
    name: 'Tomat Segar',
    description: 'Merah dan manis.',
    price: 18000,
    unit: 'kg',
    isAvailable: true,
    stockHint: 'Tersisa 3',
    storeName: 'Toko Uji A',
  );
}

Future<void> pumpFlow(
  WidgetTester t,
  StoreApiFake api, {
  Size size = const Size(360, 800),
  double textScale = 1.0,
}) async {
  t.view.devicePixelRatio = 1.0;
  t.view.physicalSize = size;
  t.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  final router = GoRouter(
    routes: [
      GoRoute(
        path: '/',
        builder: (context, _) => Scaffold(
          body: ListView(
            children: [
              StoreCardTile(
                store: _card,
                onTap: () => context.push('/stores/s1', extra: _spot),
              ),
            ],
          ),
        ),
      ),
      GoRoute(
        path: '/stores/:id',
        builder: (_, st) => StoreDetailPage(
          storeId: st.pathParameters['id']!,
          spot: st.extra as Spot,
        ),
      ),
      GoRoute(
        path: '/products/:id',
        builder: (_, st) => ProductDetailPage(
          productId: st.pathParameters['id']!,
          spot: st.extra as Spot,
        ),
      ),
    ],
  );
  await t.pumpWidget(
    ProviderScope(
      overrides: [discoveryApiProvider.overrideWithValue(api)],
      child: MaterialApp.router(routerConfig: router),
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

  testWidgets('C01: ketuk kartu toko membuka halaman toko dengan produknya', (
    t,
  ) async {
    await pumpFlow(t, StoreApiFake());
    await t.tap(byId('disc_store_card_s1'));
    await t.pumpAndSettle();
    expect(byId('store_detail'), findsOneWidget);
    expect(find.text('Toko Uji A'), findsWidgets);
    expect(find.text('Buka'), findsOneWidget);
    expect(find.textContaining('Ongkir Rp3.000'), findsOneWidget);
    expect(byId('store_product_list'), findsOneWidget);
    expect(find.text('Tomat Segar'), findsOneWidget);
    expect(find.text('Rp18.000 / kg'), findsOneWidget);
    expect(find.text('Tersisa 3'), findsOneWidget);
    expect(byId('store_closed_notice'), findsNothing);
  });

  testWidgets('C02: ketuk produk di halaman toko membuka detail produk', (
    t,
  ) async {
    await pumpFlow(t, StoreApiFake());
    await t.tap(byId('disc_store_card_s1'));
    await t.pumpAndSettle();
    await t.tap(byId('disc_product_card_p1'));
    await t.pumpAndSettle();
    expect(byId('product_detail'), findsOneWidget);
    expect(byId('product_add_to_cart'), findsOneWidget);
    // Back kembali ke halaman toko, lalu ke daftar.
    final NavigatorState nav = t.state(find.byType(Navigator).first);
    nav.pop();
    await t.pumpAndSettle();
    expect(byId('store_detail'), findsOneWidget);
  });

  testWidgets('N01: toko tanpa produk menampilkan keadaan kosong', (t) async {
    await pumpFlow(t, StoreApiFake()..storeProductRows = const []);
    await t.tap(byId('disc_store_card_s1'));
    await t.pumpAndSettle();
    expect(find.text('Toko ini belum punya produk'), findsOneWidget);
    expect(byId('disc_product_card_p1'), findsNothing);
  });

  testWidgets(
    'N02: toko tutup menampilkan pemberitahuan, produk tetap tampil',
    (t) async {
      final api = StoreApiFake()
        ..detail = const StoreDetail(
          card: StoreCard(
            id: 's1',
            name: 'Toko Uji A',
            distanceM: 800,
            rating: null,
            ratingCount: 0,
            isOpen: false,
            fee: 0,
            minOrder: 0,
          ),
          description: null,
          radiusM: 3000,
        );
      await pumpFlow(t, api);
      await t.tap(byId('disc_store_card_s1'));
      await t.pumpAndSettle();
      expect(byId('store_closed_notice'), findsOneWidget);
      expect(find.text('Tutup'), findsWidgets);
      expect(find.text('Tomat Segar'), findsOneWidget);
    },
  );

  testWidgets(
    'E01: galat memuat menampilkan pesan dan coba lagi memuat ulang',
    (t) async {
      final api = StoreApiFake()..storeError = StateError('putus');
      await pumpFlow(t, api);
      await t.tap(byId('disc_store_card_s1'));
      await t.pumpAndSettle();
      expect(byId('store_error'), findsOneWidget);
      expect(find.textContaining('Toko belum dapat dimuat'), findsOneWidget);
      api.storeError = null;
      await t.tap(find.text('Coba lagi'));
      await t.pumpAndSettle();
      expect(byId('store_detail'), findsOneWidget);
      expect(api.storeCalls, 2);
    },
  );

  testWidgets('E02: galat ulasan tidak menghalangi toko dan produk', (t) async {
    final api = StoreApiFake()..reviewError = StateError('putus');
    await pumpFlow(t, api);
    await t.tap(byId('disc_store_card_s1'));
    await t.pumpAndSettle();
    expect(byId('store_detail'), findsOneWidget);
    expect(find.text('Tomat Segar'), findsOneWidget);
    expect(find.text('Belum ada ulasan.'), findsOneWidget);
  });

  testWidgets('E03: pesan server ditampilkan apa adanya', (t) async {
    final api = StoreApiFake()
      ..storeError = const ApiException(
        status: 404,
        code: 'NOT_FOUND',
        message: 'Toko di luar jangkauan.',
      );
    await pumpFlow(t, api);
    await t.tap(byId('disc_store_card_s1'));
    await t.pumpAndSettle();
    expect(find.text('Toko di luar jangkauan.'), findsOneWidget);
  });

  for (final (name, size, scale) in [
    ('320x568 skala 1,3', const Size(320, 568), 1.3),
    ('tablet 800x1280', const Size(800, 1280), 1.0),
  ]) {
    testWidgets(
      'C03: halaman toko dan detail produk tanpa overflow pada $name',
      (t) async {
        await pumpFlow(t, StoreApiFake(), size: size, textScale: scale);
        await t.tap(byId('disc_store_card_s1'));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        await t.ensureVisible(byId('disc_product_card_p1'));
        await t.pump();
        await t.tap(byId('disc_product_card_p1'));
        await t.pumpAndSettle();
        expect(t.takeException(), isNull);
        expect(byId('product_add_to_cart'), findsOneWidget);
      },
    );
  }
}
