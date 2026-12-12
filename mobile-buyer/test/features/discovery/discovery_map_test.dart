import 'dart:typed_data';

import 'package:buyer/core/map/map_config.dart';
import 'package:buyer/core/map/store_pin.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:flutter_map/flutter_map.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/auth_fakes.dart';
import '../../support/location_fakes.dart';
import 'discovery_test.dart' show FakeDiscoveryApi, pumpHome;

Finder byId(String id) => find.bySemanticsIdentifier(id);

const _a = StoreCard(
  id: 'a',
  name: 'Toko A',
  distanceM: 800,
  rating: 4.5,
  ratingCount: 3,
  isOpen: true,
  fee: 0,
  minOrder: 0,
  mapPoint: MapPoint(-6.1995, 106.8180),
);

/// Penyedia tile yang selalu gagal memuat gambar (data bukan gambar).
class _FailingTiles extends TileProvider {
  @override
  ImageProvider getImage(TileCoordinates c, TileLayer o) =>
      MemoryImage(Uint8List.fromList([1, 2, 3]));
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  test(
    'map_point dibaca dari kartu toko dan kartu produk; tanpa titik = null',
    () {
      final s = StoreCard.fromJson({
        'id': 's1',
        'name': 'T',
        'distance_m': 100,
        'map_point': {'lat': -6.2, 'lng': 106.8},
      });
      expect(s.mapPoint?.lat, -6.2);
      expect(StoreCard.fromJson(s.toJson()).mapPoint?.lng, 106.8);
      final p = ProductCard.fromJson({
        'id': 'p',
        'name': 'Tomat',
        'price': 100,
        'unit': 'kg',
        'distance_m': 5,
        'store': {
          'id': 's1',
          'name': 'T',
          'is_open': true,
          'map_point': {'lat': -6.2, 'lng': 106.8},
        },
      });
      expect(p.storeId, 's1');
      expect(p.storeMapPoint?.lat, -6.2);
      expect(
        StoreCard.fromJson({'id': 'x', 'name': 'x', 'distance_m': 1}).mapPoint,
        isNull,
      );
    },
  );

  test('pinsFor: toko lebih dulu, toko pemilik produk tanpa duplikat, tanpa titik dilewati', () {
    final products = [
      ProductCard.fromJson({
        'id': 'p1',
        'name': 'Tomat',
        'price': 1,
        'unit': 'kg',
        'distance_m': 1,
        'store': {
          'id': 'a',
          'name': 'Toko A',
          'is_open': true,
          'map_point': {'lat': -6.1995, 'lng': 106.818},
        },
      }),
      ProductCard.fromJson({
        'id': 'p2',
        'name': 'Bayam',
        'price': 1,
        'unit': 'ikat',
        'distance_m': 1,
        'store': {
          'id': 'b',
          'name': 'Toko B',
          'is_open': false,
          'map_point': {'lat': -6.2, 'lng': 106.82},
        },
      }),
      ProductCard.fromJson({
        'id': 'p3',
        'name': 'Cabai',
        'price': 1,
        'unit': 'kg',
        'distance_m': 1,
        'store': {'id': 'c', 'name': 'Toko C', 'is_open': true},
      }),
    ];
    final pins = pinsFor(const [_a], products);
    expect(pins.map((p) => p.id), ['a', 'b']);
    expect(pins.first.card, isNotNull);
    expect(pins.last.open, isFalse);
  });

  testWidgets(
    'C04 pin tidak hanya dibedakan warna: bentuk dan label Buka/Tutup',
    (t) async {
      await t.pumpWidget(
        const Directionality(
          textDirection: TextDirection.ltr,
          child: Row(
            children: [
              StorePin(id: '1', name: 'Bu Sri', open: true),
              StorePin(id: '2', name: 'Rina', open: false),
            ],
          ),
        ),
      );
      expect(find.text('Bu Sri · Buka'), findsOneWidget);
      expect(find.text('Rina · Tutup'), findsOneWidget);
      expect(find.byIcon(Icons.location_on), findsOneWidget);
      expect(find.byIcon(Icons.location_on_outlined), findsOneWidget);
    },
  );

  testWidgets(
    'C01 toggle Peta: titik pembeli, pin toko, kartu saat pin diketuk, kembali ke daftar',
    (t) async {
      t.view.physicalSize = const Size(800, 2600);
      t.view.devicePixelRatio = 1;
      addTearDown(t.view.reset);
      final api = FakeDiscoveryApi()..storeRows = const [_a];
      await pumpHome(t, api, FakeLocationService(), MemStore());
      expect(byId('discovery_map'), findsNothing);
      await t.tap(byId('discovery_view_toggle_map'));
      await t.pumpAndSettle();
      expect(byId('discovery_map'), findsOneWidget);
      expect(byId('map_user_dot'), findsOneWidget);
      expect(byId('map_store_pin_a'), findsOneWidget);
      expect(byId('map_attribution'), findsNothing);
      expect(find.textContaining('OpenStreetMap'), findsOneWidget);
      expect(byId('map_store_sheet'), findsNothing);
      await t.tap(byId('map_store_pin_a'));
      await t.pumpAndSettle();
      expect(byId('map_store_sheet'), findsOneWidget);
      // padanan teks: daftar toko tetap ada di bawah peta
      await t.dragUntilVisible(
        byId('discovery_list'),
        find.byType(ListView),
        const Offset(0, -300),
      );
      expect(byId('discovery_list'), findsOneWidget);
      await t.tap(byId('discovery_view_toggle_list'));
      await t.pumpAndSettle();
      expect(byId('discovery_map'), findsNothing);
    },
  );

  testWidgets(
    'C03 ganti radius pada mode peta: server dipanggil ulang dan peta tetap tampil',
    (t) async {
      final api = FakeDiscoveryApi()..storeRows = const [_a];
      await pumpHome(t, api, FakeLocationService(), MemStore());
      await t.tap(byId('discovery_view_toggle_map'));
      await t.pumpAndSettle();
      await t.tap(byId('disc_radius_chip_1000'));
      await t.pumpAndSettle();
      expect(api.storeCalls.last.$3, 1000);
      expect(byId('discovery_map'), findsOneWidget);
    },
  );

  testWidgets('E01 tanpa toko di radius: peta tetap tampil dengan pesan', (
    t,
  ) async {
    final api = FakeDiscoveryApi()..storeRows = const [];
    await pumpHome(t, api, FakeLocationService(), MemStore());
    await t.tap(byId('discovery_view_toggle_map'));
    await t.pumpAndSettle();
    expect(byId('discovery_map'), findsOneWidget);
    expect(find.text('Belum ada toko di radius ini'), findsOneWidget);
  });

  testWidgets(
    'E02 tile gagal: pesan dan tombol Lihat daftar, daftar tetap bekerja',
    (t) async {
      debugTileProvider = _FailingTiles();
      addTearDown(() => debugTileProvider = null);
      final api = FakeDiscoveryApi()..storeRows = const [_a];
      await pumpHome(t, api, FakeLocationService(), MemStore());
      await t.tap(byId('discovery_view_toggle_map'));
      await t.pumpAndSettle();
      await t.runAsync(
        () => Future<void>.delayed(const Duration(milliseconds: 100)),
      );
      await t.pumpAndSettle();
      expect(find.text('Peta tidak dapat dimuat.'), findsOneWidget);
      await t.tap(find.text('Lihat daftar'));
      await t.pumpAndSettle();
      expect(byId('discovery_map'), findsNothing);
      expect(find.text('Toko A'), findsOneWidget);
    },
  );
}
