import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/network/error_mapper.dart';
import 'package:seller/features/orders/data/orders_api.dart';
import 'package:seller/features/orders/domain/order_models.dart';
import 'package:seller/features/orders/presentation/handover_page.dart';
import 'package:seller/features/orders/presentation/order_detail_page.dart';
import 'package:seller/features/orders/presentation/orders_page.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

OrderRow row(String status, {String code = 'DDK-1', DateTime? expires}) =>
    OrderRow(
      id: 'o1',
      code: code,
      status: status,
      version: 3,
      total: 30000,
      itemsCount: 1,
      expiresAt: expires,
    );

OrderDetail sample(
  String status, {
  String phone = '0812****90',
  int? waited,
  HandoverState? handover,
  DateTime? expires,
  double? lat,
  double? lng,
}) => OrderDetail(
  row: row(status, expires: expires),
  recipientName: 'Budi',
  phone: phone,
  address: 'Sekitar 0.5 km dari toko',
  items: const [LineItem('Tomat', 'kg', 1.5)],
  waitedMinutes: waited,
  minWaitMinutes: 15,
  handover: handover,
  deliveryLat: lat,
  deliveryLng: lng,
);

class FakeApi implements OrdersApi {
  List<OrderRow> rows = [];
  OrderDetail value = sample('PENDING_SELLER');
  final calls = <String>[];
  ApiException? acceptError;
  ApiException? deliverError;

  @override
  Future<List<OrderRow>> list() async => rows;
  @override
  Future<OrderDetail> detail(String id) async => value;
  @override
  Future<void> accept(String id, int version) async {
    if (acceptError != null) throw acceptError!;
    calls.add('accept:$version');
  }

  @override
  Future<void> reject(String id, String r) async => calls.add('reject:$r');
  @override
  Future<void> cancel(String id, String r) async => calls.add('cancel:$r');
  @override
  Future<void> preparing(String id) async => calls.add('preparing');
  @override
  Future<void> dispatch(String id) async => calls.add('dispatch');
  @override
  Future<void> location(String id) async => calls.add('location');
  @override
  Future<void> deliver(String id, {String? pin, String? qrPayload}) async {
    if (deliverError != null) throw deliverError!;
    calls.add('deliver:${pin ?? qrPayload}');
  }

  @override
  Future<void> reissue(String id, String reason) async => calls.add('reissue');
  @override
  Future<void> deliveryFailed(
    String id, {
    required String note,
    required String photoMediaId,
    required int contactAttempts,
  }) async => calls.add('failed');
}

class Alarm implements AlarmPlayer {
  var rings = 0;
  @override
  Future<void> ring() async => rings++;
}

Future<void> pump(
  WidgetTester t,
  FakeApi api,
  String at, {
  Alarm? alarm,
  DateTime Function()? now,
}) async {
  final router = GoRouter(
    initialLocation: at,
    routes: [
      GoRoute(
        path: '/orders',
        builder: (_, _) => OrdersPage(
          pollEvery: const Duration(seconds: 5),
          ringEvery: const Duration(seconds: 2),
        ),
      ),
      GoRoute(
        path: '/orders/:id',
        builder: (_, st) =>
            OrderDetailPage(orderId: st.pathParameters['id']!, now: now),
      ),
      GoRoute(
        path: '/orders/:id/handover',
        builder: (_, st) => HandoverPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(
        path: '/products',
        builder: (_, _) => const Scaffold(body: Text('PRODUK')),
      ),
    ],
  );
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        ordersApiProvider.overrideWithValue(api),
        if (alarm != null) alarmPlayerProvider.overrideWithValue(alarm),
      ],
      child: MaterialApp.router(routerConfig: router),
    ),
  );
  await t.pump();
  await t.pump();
}

void main() {
  testWidgets('inbox: pesanan baru di atas, alarm berbunyi lalu berhenti', (
    t,
  ) async {
    final api = FakeApi()
      ..rows = [row('PENDING_SELLER'), row('PREPARING', code: 'DDK-2')];
    final alarm = Alarm();
    await pump(t, api, '/orders', alarm: alarm);
    expect(byId('orders_new_header'), findsOneWidget);
    expect(alarm.rings, 1);
    await t.pump(const Duration(seconds: 2));
    expect(alarm.rings, greaterThan(1));
    api.rows = [row('ACCEPTED')];
    await t.pump(const Duration(seconds: 5));
    await t.pump();
    final stopped = alarm.rings;
    await t.pump(const Duration(seconds: 4));
    expect(alarm.rings, stopped);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets(
    'pesanan baru: hitung mundur dari expires_at, nomor masked, terima kirim versi',
    (t) async {
      final api = FakeApi()
        ..value = sample(
          'PENDING_SELLER',
          expires: DateTime(2026, 12, 6, 10, 10),
        );
      await pump(
        t,
        api,
        '/orders/o1',
        now: () => DateTime(2026, 12, 6, 10, 7, 30),
      );
      expect(find.text('Sisa waktu 02:30'), findsOneWidget);
      expect(find.text('0812****90'), findsOneWidget);
      await t.tap(byId('new_order_accept_btn'));
      await t.pump();
      expect(api.calls, ['accept:3']);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets(
    'terima gagal stok: dialog menawarkan sesuaikan stok atau tolak',
    (t) async {
      final api = FakeApi()
        ..acceptError = const ApiException(
          status: 409,
          code: 'INSUFFICIENT_STOCK',
          message: 'Stok tidak mencukupi.',
        );
      await pump(t, api, '/orders/o1');
      await t.tap(byId('new_order_accept_btn'));
      await t.pumpAndSettle();
      expect(byId('stock_conflict_dialog'), findsOneWidget);
      expect(find.text('Sesuaikan stok'), findsOneWidget);
      await t.tap(find.text('Tolak pesanan'));
      await t.pumpAndSettle();
      expect(api.calls, ['reject:OUT_OF_STOCK']);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('tolak: konfirmasi nonaktif sampai alasan dipilih', (t) async {
    final api = FakeApi();
    await pump(t, api, '/orders/o1');
    await t.tap(byId('new_order_reject_btn'));
    await t.pumpAndSettle();
    FilledButton confirm() => t.widget<FilledButton>(
      find.descendant(
        of: byId('reason_confirm_btn'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(confirm().onPressed, isNull);
    await t.tap(byId('reject_reason_TOO_FAR'));
    await t.pumpAndSettle();
    await t.tap(byId('reason_confirm_btn'));
    await t.pumpAndSettle();
    expect(api.calls, ['reject:TOO_FAR']);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets(
    'PREPARING: mulai antar dan peringatan strike pada dialog batal',
    (t) async {
      final api = FakeApi()..value = sample('PREPARING', phone: '+62812345');
      await pump(t, api, '/orders/o1');
      await t.tap(byId('seller_dispatch_btn'));
      await t.pump();
      expect(api.calls, ['dispatch']);
      await t.tap(byId('seller_cancel_btn'));
      await t.pumpAndSettle();
      expect(find.text('Pembatalan dapat menambah strike'), findsOneWidget);
      await t.tap(byId('cancel_reason_OUT_OF_STOCK'));
      await t.pumpAndSettle();
      await t.tap(byId('reason_confirm_btn'));
      await t.pumpAndSettle();
      expect(api.calls, ['dispatch', 'cancel:OUT_OF_STOCK']);
      await t.pumpWidget(const SizedBox());
    },
  );

  testWidgets('gagal antar: tombol nonaktif dengan alasan menunggu', (t) async {
    final api = FakeApi()
      ..value = sample(
        'OUT_FOR_DELIVERY',
        waited: 5,
        handover: HandoverState(attemptsLeft: 5, expiresAt: DateTime(2099)),
      );
    await pump(t, api, '/orders/o1');
    expect(find.text('Tunggu 10 menit lagi'), findsOneWidget);
    final btn = t.widget<OutlinedButton>(
      find.descendant(
        of: byId('seller_failed_btn'),
        matching: find.byType(OutlinedButton),
      ),
    );
    expect(btn.onPressed, isNull);
    expect(find.text('PIN dikirim ke pembeli'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('serah-terima: PIN 6 digit, kirim, tunai, tombol pindai QR', (
    t,
  ) async {
    final api = FakeApi()
      ..value = sample(
        'OUT_FOR_DELIVERY',
        handover: HandoverState(attemptsLeft: 4, expiresAt: DateTime(2099)),
      );
    await pump(t, api, '/orders/o1/handover');
    expect(find.text('Terima tunai Rp 30.000'), findsOneWidget);
    expect(byId('deliver_scan_qr_btn'), findsOneWidget);
    FilledButton submit() => t.widget<FilledButton>(
      find.descendant(
        of: byId('deliver_submit_btn'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(submit().onPressed, isNull);
    await t.enterText(find.byType(TextField), '12ab');
    await t.pump();
    expect(submit().onPressed, isNull);
    await t.enterText(find.byType(TextField), '123456');
    await t.pump();
    await t.tap(byId('deliver_submit_btn'));
    await t.pumpAndSettle();
    expect(api.calls, ['deliver:123456']);
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });

  testWidgets('serah-terima terkunci: input nonaktif dan teks 30 menit', (
    t,
  ) async {
    final api = FakeApi()
      ..value = sample(
        'OUT_FOR_DELIVERY',
        handover: HandoverState(
          attemptsLeft: 0,
          expiresAt: DateTime(2099),
          lockedUntil: DateTime(2099),
        ),
      );
    await pump(t, api, '/orders/o1/handover');
    expect(
      find.text('Terlalu banyak percobaan. Coba lagi 30 menit.'),
      findsOneWidget,
    );
    expect(t.widget<TextField>(find.byType(TextField)).enabled, isFalse);
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });

  testWidgets('PIN salah: pesan server tampil, tetap di layar', (t) async {
    final api = FakeApi()
      ..value = sample(
        'OUT_FOR_DELIVERY',
        handover: HandoverState(attemptsLeft: 4, expiresAt: DateTime(2099)),
      )
      ..deliverError = const ApiException(
        status: 422,
        code: 'PIN_INVALID',
        message: 'PIN tidak valid.',
      );
    await pump(t, api, '/orders/o1/handover');
    await t.enterText(find.byType(TextField), '000000');
    await t.pump();
    await t.tap(byId('deliver_submit_btn'));
    await t.pumpAndSettle();
    expect(find.text('PIN tidak valid.'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
    await t.pumpAndSettle();
  });

  testWidgets(
    'C10 sebelum ACCEPTED hanya teks jarak, tanpa peta; sesudahnya ada pin titik antar',
    (t) async {
      final api = FakeApi()..value = sample('PENDING_SELLER');
      await pump(t, api, '/orders/o1');
      expect(byId('order_buyer_map'), findsNothing);
      api.value = sample('ACCEPTED', lat: -6.2, lng: 106.8166);
      await pump(t, api, '/orders/o1');
      expect(byId('order_buyer_map'), findsOneWidget);
      expect(find.text('Titik antar'), findsOneWidget);
    },
  );
}
