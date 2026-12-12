import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/disputes/data/disputes_api.dart';
import 'package:buyer/features/disputes/domain/dispute_models.dart';
import 'package:buyer/features/disputes/presentation/dispute_detail_page.dart';
import 'package:buyer/features/disputes/presentation/dispute_form_page.dart';
import 'package:buyer/features/disputes/presentation/disputes_page.dart';
import 'package:buyer/features/orders/data/orders_api.dart';
import 'package:buyer/features/orders/domain/order_models.dart';
import 'package:buyer/features/orders/presentation/order_detail_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';

import '../support/orders_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakePicker implements EvidencePicker {
  @override
  Future<EvidenceFile?> pick() async => const EvidenceFile(
    name: 'bukti.jpg',
    mime: 'image/jpeg',
    bytes: [1, 2, 3],
  );
}

class FakeDisputesApi implements DisputesApi {
  final opened = <Map<String, Object?>>[];
  final messages = <String>[];
  final confirms = <bool>[];
  var uploadCalls = 0;
  var failUploadsBeforeSuccess = 0;
  Dispute detailValue = dispute();
  var listEmpty = false;

  @override
  Future<List<Dispute>> list() async => listEmpty ? const [] : [detailValue];

  @override
  Future<Dispute> detail(String id) async => detailValue;

  @override
  Future<String> uploadEvidence(EvidenceFile file) async {
    uploadCalls++;
    if (uploadCalls <= failUploadsBeforeSuccess) {
      throw const ApiException(
        status: 0,
        code: 'NETWORK_ERROR',
        message: networkErrorMessage,
      );
    }
    return 'media-$uploadCalls';
  }

  @override
  Future<void> open(
    String orderId, {
    required String reason,
    required String description,
    required int requestedAmount,
    required List<String> mediaIds,
    required String key,
  }) async => opened.add({
    'order': orderId,
    'reason': reason,
    'description': description,
    'amount': requestedAmount,
    'media': mediaIds,
    'key': key,
  });

  @override
  Future<void> message(String id, String body) async => messages.add(body);

  @override
  Future<void> confirmRefund(String id, {required bool received}) async =>
      confirms.add(received);
}

Dispute dispute({String status = 'OPEN', RefundInfo? refund}) => Dispute(
  id: 'd1',
  orderId: 'o1',
  orderCode: 'DDK-1',
  reason: 'DAMAGED',
  description: 'Telur pecah empat butir',
  requestedAmount: 12000,
  status: status,
  createdAt: DateTime(2026, 12, 6, 10, 0),
  refund: refund,
  messages: const [
    DisputeMessage(id: 1, role: 'SELLER', body: 'Kami cek dulu', mine: false),
  ],
);

Future<void> pump(
  WidgetTester t,
  String at, {
  FakeDisputesApi? disputes,
  FakeOrdersApi? orders,
}) async {
  t.view.physicalSize = const Size(800, 3200);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  final router = GoRouter(
    initialLocation: at,
    routes: [
      GoRoute(
        path: '/orders/:id',
        builder: (_, st) => OrderDetailPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(
        path: '/orders/:id/dispute',
        builder: (_, st) => DisputeFormPage(orderId: st.pathParameters['id']!),
      ),
      GoRoute(path: '/disputes', builder: (_, _) => const DisputesPage()),
      GoRoute(
        path: '/disputes/:id',
        builder: (_, st) =>
            DisputeDetailPage(disputeId: st.pathParameters['id']!),
      ),
    ],
  );
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        disputesApiProvider.overrideWithValue(disputes ?? FakeDisputesApi()),
        ordersApiProvider.overrideWithValue(orders ?? FakeOrdersApi()),
        evidencePickerProvider.overrideWithValue(FakePicker()),
        idempotencyKeyProvider.overrideWithValue(() => 'key-1'),
        uploadRetryDelayProvider.overrideWithValue(Duration.zero),
      ],
      child: MaterialApp.router(routerConfig: router),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('N06 deskripsi pendek: error di kolom, tanpa request', (t) async {
    final api = FakeDisputesApi();
    final orders = FakeOrdersApi()
      ..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, '/orders/o1/dispute', disputes: api, orders: orders);
    await t.tap(byId('dispute_reason_NOT_RECEIVED'));
    await t.enterText(find.byType(TextField).first, 'pendek');
    await t.tap(byId('dispute_submit_btn'));
    await t.pumpAndSettle();
    expect(byId('dispute_error_description'), findsOneWidget);
    expect(find.text('Deskripsi minimal 10 karakter.'), findsWidgets);
    expect(api.opened, isEmpty);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('kirim valid: foto wajib untuk DAMAGED, lalu request terkirim', (
    t,
  ) async {
    final api = FakeDisputesApi();
    final orders = FakeOrdersApi()
      ..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, '/orders/o1/dispute', disputes: api, orders: orders);
    await t.tap(byId('dispute_reason_DAMAGED'));
    await t.enterText(find.byType(TextField).first, 'Telur pecah empat butir');
    await t.tap(byId('dispute_submit_btn'));
    await t.pumpAndSettle();
    expect(byId('dispute_error_photo'), findsOneWidget);
    expect(api.opened, isEmpty);

    await t.tap(byId('dispute_add_photo'));
    await t.pumpAndSettle();
    expect(find.textContaining('Terunggah'), findsOneWidget);
    await t.tap(byId('dispute_submit_btn'));
    await t.pumpAndSettle();
    expect(api.opened, hasLength(1));
    expect(api.opened.single['media'], ['media-1']);
    expect(api.opened.single['key'], 'key-1');
    expect(api.opened.single['amount'], 30000);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('E07 unggah putus jaringan: Mengunggah ulang lalu selesai', (
    t,
  ) async {
    final api = FakeDisputesApi()..failUploadsBeforeSuccess = 2;
    final orders = FakeOrdersApi()
      ..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, '/orders/o1/dispute', disputes: api, orders: orders);
    await t.tap(byId('dispute_add_photo'));
    await t.pump();
    await t.pump();
    expect(find.textContaining('Mengunggah ulang'), findsOneWidget);
    await t.pumpAndSettle();
    expect(find.textContaining('Terunggah'), findsOneWidget);
    expect(api.uploadCalls, 3);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('unggah gagal terus: tombol coba lagi tersedia', (t) async {
    final api = FakeDisputesApi()..failUploadsBeforeSuccess = 3;
    final orders = FakeOrdersApi()
      ..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, '/orders/o1/dispute', disputes: api, orders: orders);
    await t.tap(byId('dispute_add_photo'));
    await t.pumpAndSettle();
    expect(byId('dispute_upload_retry'), findsOneWidget);
    await t.tap(byId('dispute_upload_retry'));
    await t.pumpAndSettle();
    expect(find.textContaining('Terunggah'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('pesanan terkirim: tombol komplain; jendela habis: teks', (
    t,
  ) async {
    final orders = FakeOrdersApi()
      ..detailValue = sampleDetail('DELIVERED_PAID');
    await pump(t, '/orders/o1', orders: orders);
    expect(byId('order_dispute_btn'), findsOneWidget);
    expect(byId('dispute_window_closed_text'), findsNothing);

    final closed = OrderDetail(
      summary: orders.detailValue.summary,
      timeline: orders.detailValue.timeline,
      items: orders.detailValue.items,
      cancelImpact: 'NONE',
      sellerPhone: null,
      complaintDeadline: DateTime(2020),
    );
    final orders2 = FakeOrdersApi()..detailValue = closed;
    await pump(t, '/orders/o1', orders: orders2);
    expect(byId('order_dispute_btn'), findsNothing);
    expect(byId('dispute_window_closed_text'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('daftar dan detail: status, linimasa, pesan, konfirmasi refund', (
    t,
  ) async {
    final api = FakeDisputesApi()
      ..detailValue = dispute(
        status: 'RESOLVED_REFUND',
        refund: RefundInfo(
          id: 'l1',
          status: 'SELLER_CLAIMS_PAID',
          amount: 12000,
          dueAt: DateTime(2026, 12, 8),
          reported: false,
        ),
      );
    await pump(t, '/disputes', disputes: api);
    expect(byId('dispute_list_item_d1'), findsOneWidget);
    await t.tap(byId('dispute_list_item_d1'));
    await t.pumpAndSettle();
    expect(find.text('Refund disetujui'), findsOneWidget);
    expect(find.textContaining('Kami cek dulu'), findsOneWidget);
    await t.tap(byId('refund_confirm_yes_btn'));
    await t.pumpAndSettle();
    expect(api.confirms, [true]);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('sengketa aktif: pesan terkirim', (t) async {
    final api = FakeDisputesApi();
    await pump(t, '/disputes/d1', disputes: api);
    expect(find.text('Menunggu tanggapan penjual'), findsOneWidget);
    await t.enterText(find.byType(TextField).first, 'Ini foto tambahan');
    await t.tap(byId('dispute_send_btn'));
    await t.pumpAndSettle();
    expect(api.messages, ['Ini foto tambahan']);
    await t.pumpWidget(const SizedBox());
  });
}
