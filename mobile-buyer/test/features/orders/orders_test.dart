import 'package:buyer/features/discovery/domain/discovery_models.dart'
    show MapPoint;
import 'package:buyer/features/orders/data/orders_api.dart';
import 'package:buyer/features/orders/presentation/handover_page.dart';
import 'package:buyer/features/orders/presentation/order_detail_page.dart';
import 'package:buyer/features/orders/domain/order_models.dart';
import 'package:buyer/features/orders/presentation/orders_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../../support/orders_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> pump(
  WidgetTester t,
  FakeOrdersApi api,
  String at, {
  RecordingSecureScreen? secure,
}) async {
  final router = GoRouter(
    initialLocation: at,
    routes: [
      GoRoute(path: '/orders', builder: (_, _) => const OrdersPage()),
      GoRoute(
        path: '/orders/:id',
        builder: (_, st) => OrderDetailPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(
        path: '/orders/:id/pin',
        builder: (_, st) => HandoverPage(orderId: st.pathParameters['id']!),
      ),
    ],
  );
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        ordersApiProvider.overrideWithValue(api),
        if (secure != null) secureScreenProvider.overrideWithValue(secure),
      ],
      child: MaterialApp.router(routerConfig: router),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('daftar: tab aktif dan riwayat memisahkan pesanan final', (
    t,
  ) async {
    final api = FakeOrdersApi()
      ..rows = [
        summary('PENDING_SELLER'),
        summary('COMPLETED', id: 'o2', code: 'DDK-2', isFinal: true),
      ];
    await pump(t, api, '/orders');
    expect(byId('order_card_DDK-1'), findsOneWidget);
    expect(byId('order_card_DDK-2'), findsNothing);
    await t.tap(byId('orders_tab_history'));
    await t.pumpAndSettle();
    expect(byId('order_card_DDK-2'), findsOneWidget);
  });

  testWidgets('detail PREPARING: linimasa tiga tahap dan tombol WhatsApp', (
    t,
  ) async {
    await pump(t, FakeOrdersApi(), '/orders/o1');
    expect(byId('order_timeline'), findsOneWidget);
    expect(find.textContaining('Disiapkan · 10:09 WIB'), findsOneWidget);
    expect(byId('order_whatsapp_btn'), findsOneWidget);
  });

  testWidgets('WhatsApp tersembunyi sebelum ACCEPTED', (t) async {
    final api = FakeOrdersApi()
      ..detailValue = sampleDetail('PENDING_SELLER', phone: null);
    await pump(t, api, '/orders/o1');
    expect(byId('order_whatsapp_btn'), findsNothing);
  });

  testWidgets(
    'dialog batal: dampak strike, konfirmasi menunggu alasan, tanpa request',
    (t) async {
      final api = FakeOrdersApi()
        ..detailValue = sampleDetail('ACCEPTED', impact: 'STRIKE');
      await pump(t, api, '/orders/o1');
      await t.tap(byId('order_cancel_btn'));
      await t.pumpAndSettle();
      expect(
        find.text('Pembatalan ini akan mendapat 1 strike'),
        findsOneWidget,
      );
      expect(find.text('Pilih alasan pembatalan'), findsOneWidget);
      final confirm = find.descendant(
        of: byId('cancel_confirm_btn'),
        matching: find.byType(FilledButton),
      );
      expect(t.widget<FilledButton>(confirm).onPressed, isNull);
      expect(api.cancelled, isEmpty);
      await t.tap(byId('cancel_reason_CHANGED_MIND'));
      await t.pumpAndSettle();
      await t.tap(byId('cancel_confirm_btn'));
      await t.pumpAndSettle();
      expect(api.cancelled, [('o1', 'CHANGED_MIND')]);
    },
  );

  testWidgets('konfirmasi diterima: status COMPLETED lalu ulasan terbuka', (
    t,
  ) async {
    final api = FakeOrdersApi()..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, api, '/orders/o1');
    await t.tap(byId('order_confirm_received_btn'));
    await t.pumpAndSettle();
    expect(api.confirmed, 1);
    expect(byId('review_prompt'), findsOneWidget);
  });

  testWidgets(
    'PIN: tampil dari server, QR, hitung mundur, FLAG_SECURE aktif lalu dilepas',
    (t) async {
      final secure = RecordingSecureScreen();
      final api = FakeOrdersApi();
      await pump(t, api, '/orders/o1/pin', secure: secure);
      expect(find.text('482913'), findsOneWidget);
      expect(byId('handover_qr'), findsOneWidget);
      expect(byId('handover_countdown'), findsOneWidget);
      expect(find.textContaining('Jangan berikan PIN'), findsOneWidget);
      expect(secure.calls, ['enable']);
      await t.pumpWidget(const SizedBox());
      expect(secure.calls, ['enable', 'disable']);
    },
  );

  testWidgets('PIN kedaluwarsa disembunyikan', (t) async {
    final api = FakeOrdersApi()
      ..handoverValue = Handover(
        expiresAt: DateTime(2020),
        expired: true,
        warning: 'w',
      );
    await pump(t, api, '/orders/o1/pin', secure: RecordingSecureScreen());
    expect(byId('handover_expired_text'), findsOneWidget);
    expect(byId('handover_pin_text'), findsNothing);
  });

  testWidgets(
    'C07 peta titik antar tampil saat pesanan berjalan dan tanpa PIN',
    (t) async {
      final api = FakeOrdersApi()
        ..detailValue = sampleDetail(
          'OUT_FOR_DELIVERY',
          point: const MapPoint(-6.2, 106.8166),
        );
      await pump(t, api, '/orders/o1');
      expect(byId('order_map'), findsOneWidget);
      expect(find.text('Titik antar'), findsOneWidget);
      expect(find.textContaining('482913'), findsNothing);
    },
  );

  testWidgets('peta titik antar tidak tampil pada pesanan selesai', (t) async {
    final api = FakeOrdersApi()
      ..detailValue = sampleDetail(
        'COMPLETED',
        point: const MapPoint(-6.2, 106.8166),
      );
    await pump(t, api, '/orders/o1');
    expect(byId('order_map'), findsNothing);
  });
}
