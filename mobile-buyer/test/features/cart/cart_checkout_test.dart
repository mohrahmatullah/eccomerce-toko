import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/cart/data/cart_api.dart';
import 'package:buyer/features/cart/domain/cart_models.dart';
import 'package:buyer/features/cart/presentation/cart_page.dart';
import 'package:buyer/features/checkout/presentation/checkout_page.dart';
import 'package:buyer/features/checkout/presentation/order_status_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/cart_fakes.dart';
import '../../support/location_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> pump(
  WidgetTester t,
  FakeCartApi api, {
  String at = '/cart',
}) async {
  final router = GoRouter(
    initialLocation: at,
    routes: [
      GoRoute(
        path: '/',
        builder: (_, _) => const Scaffold(body: Text('BERANDA')),
      ),
      GoRoute(path: '/cart', builder: (_, _) => const CartPage()),
      GoRoute(path: '/checkout', builder: (_, _) => const CheckoutPage()),
      GoRoute(
        path: '/orders/pending',
        builder: (_, st) => OrderStatusPage(order: st.extra as PlacedOrder),
      ),
    ],
  );
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        cartApiProvider.overrideWithValue(api),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
      ],
      child: MaterialApp.router(routerConfig: router),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  test('format rupiah dan qty desimal', () {
    expect(rupiah(30000), 'Rp 30.000');
    expect(rupiah(1250000), 'Rp 1.250.000');
    expect(rupiah(0), 'Rp 0');
    expect(formatQty(1.5), '1,5');
    expect(formatQty(2), '2');
  });

  testWidgets(
    'keranjang: item, subtotal hasil server, qty plus memanggil server',
    (t) async {
      final api = FakeCartApi();
      await pump(t, api);
      expect(byId('cart_screen'), findsOneWidget);
      expect(byId('cart_item_p1'), findsOneWidget);
      expect(find.text('Subtotal Rp 27.000'), findsOneWidget);
      await t.tap(byId('cart_qty_plus_p1'));
      await t.pumpAndSettle();
      expect(api.putCalls.single, ('p1', 2.5, false));
      await t.tap(byId('cart_qty_minus_p1'));
      await t.pumpAndSettle();
      expect(api.putCalls.last, ('p1', 0.5, false));
    },
  );

  testWidgets('keranjang kosong dan item tak tersedia memblokir checkout', (
    t,
  ) async {
    final api = FakeCartApi()..cartValue = const Cart();
    await pump(t, api);
    expect(find.text('Keranjang masih kosong.'), findsOneWidget);
    expect(byId('cart_checkout'), findsNothing);

    final api2 = FakeCartApi()
      ..cartValue = const Cart(
        storeId: 's',
        storeName: 'T',
        lines: [
          CartLine(
            productId: 'x',
            name: 'Habis',
            unit: 'pcs',
            unitPrice: 1000,
            qty: 1,
            lineTotal: 1000,
            available: false,
          ),
        ],
        subtotal: 1000,
        allAvailable: false,
      );
    await pump(t, api2);
    expect(find.textContaining('Tidak tersedia'), findsOneWidget);
    final btn = t.widget<FilledButton>(
      find.descendant(
        of: byId('cart_checkout'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(btn.onPressed, isNull);
  });

  testWidgets('toko lain: dialog Ganti keranjang lalu replace_cart=true', (
    t,
  ) async {
    final api = FakeCartApi()..mismatchOnce = true;
    late WidgetRef captured;
    late BuildContext ctx;
    await t.pumpWidget(
      ProviderScope(
        overrides: [cartApiProvider.overrideWithValue(api)],
        child: MaterialApp(
          home: Consumer(
            builder: (c, ref, _) {
              captured = ref;
              ctx = c;
              return const Scaffold(body: SizedBox());
            },
          ),
        ),
      ),
    );
    final done = addToCart(ctx, captured, 'p2', 1);
    await t.pumpAndSettle();
    expect(byId('cart_replace_dialog'), findsOneWidget);
    expect(find.text('Ganti keranjang?'), findsOneWidget);
    await t.tap(byId('cart_replace_confirm'));
    await t.pumpAndSettle();
    expect(await done, isTrue);
    expect(api.putCalls, [('p2', 1.0, false), ('p2', 1.0, true)]);
  });

  testWidgets('checkout: rincian COD dan total dari quote server', (t) async {
    final api = FakeCartApi();
    await pump(t, api, at: '/checkout');
    expect(byId('chk_address_picker'), findsOneWidget);
    expect(find.textContaining('Total Rp 30.000'), findsOneWidget);
    expect(find.textContaining('Siapkan uang pas Rp 30.000'), findsOneWidget);
    expect(find.textContaining('PIN serah-terima'), findsOneWidget);
    expect(api.quoteCalls, ['a1']);
  });

  testWidgets('tidak layak: tombol Pesan nonaktif dan alasan tampil', (
    t,
  ) async {
    final api = FakeCartApi()
      ..quoteValue = const Quote(
        id: 'q',
        subtotal: 9000,
        deliveryFee: 3000,
        total: 12000,
        distanceM: 1000,
        codLimit: 150000,
        mismatch: false,
        eligible: false,
        reasons: ['BELOW_MIN_ORDER'],
      );
    await pump(t, api, at: '/checkout');
    expect(find.text('Pesanan di bawah minimum order toko.'), findsOneWidget);
    final btn = t.widget<FilledButton>(
      find.descendant(
        of: byId('chk_place_order'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(btn.onPressed, isNull);
  });

  testWidgets('selisih GPS-alamat: wajib konfirmasi titik sebelum Pesan', (
    t,
  ) async {
    final api = FakeCartApi()
      ..quoteValue = const Quote(
        id: 'q',
        subtotal: 27000,
        deliveryFee: 3000,
        total: 30000,
        distanceM: 1000,
        codLimit: 150000,
        mismatch: true,
        eligible: true,
        reasons: [],
      );
    await pump(t, api, at: '/checkout');
    FilledButton place() => t.widget<FilledButton>(
      find.descendant(
        of: byId('chk_place_order'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(place().onPressed, isNull);
    await t.tap(find.byType(CheckboxListTile));
    await t.pump();
    expect(place().onPressed, isNotNull);
  });

  testWidgets(
    'idempotency key: satu per percobaan, retry memakai kunci yang sama',
    (t) async {
      final api = FakeCartApi()
        ..placeErrors.add(
          const ApiException(
            status: 0,
            code: 'NETWORK_ERROR',
            message: networkErrorMessage,
          ),
        );
      await pump(t, api, at: '/checkout');
      await t.ensureVisible(byId('chk_place_order'));
      await t.tap(byId('chk_place_order'));
      await t.pumpAndSettle();
      expect(find.text(networkErrorMessage), findsOneWidget);
      await t.ensureVisible(byId('chk_place_order'));
      await t.tap(byId('chk_place_order'));
      await t.pumpAndSettle();
      expect(api.placeKeys.length, 2);
      expect(api.placeKeys[0], api.placeKeys[1], reason: 'retry = kunci sama');
      expect(api.placeQuotes, ['q1', 'q1']);
      // sukses: layar status menunggu penjual dengan hitung mundur
      expect(byId('order_status_pending'), findsOneWidget);
      expect(byId('order_countdown'), findsOneWidget);
      expect(find.text('DDK-20261206-A1B2'), findsOneWidget);
    },
  );

  testWidgets('harga berubah: hitung ulang quote dan pakai kunci baru', (
    t,
  ) async {
    final api = FakeCartApi()
      ..placeErrors.add(
        const ApiException(
          status: 409,
          code: 'PRICE_CHANGED',
          message: 'Harga berubah. Periksa kembali pesanan Anda.',
        ),
      );
    await pump(t, api, at: '/checkout');
    await t.ensureVisible(byId('chk_place_order'));
    await t.tap(byId('chk_place_order'));
    await t.pumpAndSettle();
    expect(api.quoteCalls.length, 2, reason: 'quote dihitung ulang');
    expect(
      find.text('Harga berubah. Periksa kembali pesanan Anda.'),
      findsOneWidget,
    );
    await t.ensureVisible(byId('chk_place_order'));
    await t.tap(byId('chk_place_order'));
    await t.pumpAndSettle();
    expect(api.placeKeys.length, 2);
    expect(
      api.placeKeys[0],
      isNot(api.placeKeys[1]),
      reason: 'quote baru = percobaan baru',
    );
  });

  testWidgets('belum ada alamat: form alamat lalu quote', (t) async {
    final api = FakeCartApi()..addressRows = const [];
    await pump(t, api, at: '/checkout');
    expect(byId('chk_addr_save'), findsOneWidget);
    expect(
      byId('address_map_picker'),
      findsOneWidget,
    ); // mobile-maps C06: pin alamat
    await t.enterText(find.byType(TextField).at(0), 'Budi');
    await t.enterText(find.byType(TextField).at(1), '+628123456789');
    await t.enterText(find.byType(TextField).at(2), 'Jl. Melati 12');
    await t.ensureVisible(byId('chk_addr_save'));
    await t.pumpAndSettle();
    await t.tap(byId('chk_addr_save'));
    await t.pumpAndSettle();
    expect(api.quoteCalls, ['new']);
    expect(find.textContaining('Total Rp 30.000'), findsOneWidget);
  });

  testWidgets('status menunggu: hitung mundur dan kedaluwarsa', (t) async {
    var now = DateTime(2026, 12, 6, 10, 0, 0);
    final order = PlacedOrder(
      id: 'o',
      code: 'DDK-X',
      total: 30000,
      expiresAt: DateTime(2026, 12, 6, 10, 10, 0),
    );
    await t.pumpWidget(
      MaterialApp(
        home: OrderStatusPage(order: order, now: () => now),
      ),
    );
    expect(find.text('Sisa waktu 10:00'), findsOneWidget);
    expect(find.text('Siapkan uang pas Rp 30.000'), findsOneWidget);
    now = DateTime(2026, 12, 6, 10, 9, 30);
    await t.pump(const Duration(seconds: 1));
    expect(find.text('Sisa waktu 00:30'), findsOneWidget);
    now = DateTime(2026, 12, 6, 10, 11, 0);
    await t.pump(const Duration(seconds: 1));
    expect(find.text('Waktu respons habis'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });
}
