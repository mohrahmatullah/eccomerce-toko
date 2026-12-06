import 'dart:typed_data';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:go_router/go_router.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/disputes/data/disputes_api.dart';
import 'package:seller/features/disputes/domain/dispute_models.dart';
import 'package:seller/features/disputes/presentation/dispute_detail_page.dart';
import 'package:seller/features/disputes/presentation/disputes_page.dart';
import 'package:seller/features/onboarding/data/store_api.dart';
import 'package:seller/features/onboarding/presentation/onboarding_page.dart'
    show filePickerProvider;

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakePicker implements FilePicker {
  @override
  Future<KycFile?> pick() async => KycFile(
    name: 'foto.jpg',
    mime: 'image/jpeg',
    bytes: Uint8List.fromList([1, 2, 3]),
  );
}

class FakeStore implements StoreApi {
  final purposes = <String>[];
  @override
  Future<String> upload(KycFile file, String purpose) async {
    purposes.add(purpose);
    return 'media-1';
  }

  @override
  dynamic noSuchMethod(Invocation i) => throw UnimplementedError('$i');
}

class FakeDisputes implements DisputesApi {
  Dispute value = dispute();
  final accepted = <String>[];
  final contested = <(String, String, List<String>)>[];
  final paid = <(String, String)>[];
  final pickups = <String>[];

  @override
  Future<List<Dispute>> list() async => [value];
  @override
  Future<Dispute> detail(String id) async => value;
  @override
  Future<void> accept(String id) async => accepted.add(id);
  @override
  Future<void> contest(String id, String message, List<String> mediaIds) async {
    contested.add((id, message, mediaIds));
    value = dispute(status: 'SELLER_RESPONDED');
  }

  @override
  Future<void> markPaid(String refundId, String note) async =>
      paid.add((refundId, note));
  @override
  Future<void> returnPickedUp(String id) async => pickups.add(id);
}

Dispute dispute({
  String status = 'OPEN',
  bool awaiting = true,
  RefundInfo? refund,
  bool returnRequired = false,
}) => Dispute(
  id: 'd1',
  orderCode: 'DDK-1',
  reason: 'DAMAGED',
  description: 'Telur pecah empat butir',
  requestedAmount: 12000,
  status: status,
  sellerAwaiting: awaiting && status == 'OPEN',
  sellerDeadline: DateTime.now().add(const Duration(hours: 20)),
  returnRequired: returnRequired,
  returnStatus: 'NONE',
  refund: refund,
);

Future<void> pump(
  WidgetTester t,
  String at,
  FakeDisputes api, {
  FakeStore? store,
}) async {
  t.view.physicalSize = const Size(800, 3200);
  t.view.devicePixelRatio = 1;
  addTearDown(t.view.reset);
  final router = GoRouter(
    initialLocation: at,
    routes: [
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
        disputesApiProvider.overrideWithValue(api),
        storeApiProvider.overrideWithValue(store ?? FakeStore()),
        filePickerProvider.overrideWithValue(FakePicker()),
      ],
      child: MaterialApp.router(routerConfig: router),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets('daftar menampilkan sengketa dan membuka detail dengan tenggat', (
    t,
  ) async {
    await pump(t, '/disputes', FakeDisputes());
    expect(byId('seller_dispute_item_d1'), findsOneWidget);
    await t.tap(byId('seller_dispute_item_d1'));
    await t.pumpAndSettle();
    expect(find.text('Menunggu tanggapan Anda'), findsOneWidget);
    expect(find.textContaining('untuk menanggapi'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('setuju refund memanggil API ACCEPT', (t) async {
    final api = FakeDisputes();
    await pump(t, '/disputes/d1', api);
    await t.tap(byId('seller_dispute_accept_btn'));
    await t.pumpAndSettle();
    expect(api.accepted, ['d1']);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('C03 bantah dengan foto: status Menunggu mediasi', (t) async {
    final api = FakeDisputes();
    final store = FakeStore();
    await pump(t, '/disputes/d1', api, store: store);
    await t.tap(byId('seller_dispute_contest_btn'));
    await t.pumpAndSettle();
    await t.enterText(find.byType(TextField).first, 'Telur dikirim utuh');
    await t.tap(byId('seller_dispute_add_photo'));
    await t.pumpAndSettle();
    expect(store.purposes, ['DISPUTE_PHOTO']);
    await t.tap(byId('seller_dispute_submit_btn'));
    await t.pumpAndSettle();
    final c = api.contested.single;
    expect([c.$1, c.$2, ...c.$3], ['d1', 'Telur dikirim utuh', 'media-1']);
    expect(find.text('Menunggu mediasi'), findsOneWidget);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('tenggat lewat: tombol tanggapan tidak tampil', (t) async {
    final api = FakeDisputes()..value = dispute(awaiting: false);
    await pump(t, '/disputes/d1', api);
    expect(byId('seller_dispute_accept_btn'), findsNothing);
    expect(byId('seller_dispute_contest_btn'), findsNothing);
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('refund PENDING: tandai sudah dibayar dengan catatan', (t) async {
    final api = FakeDisputes()
      ..value = dispute(
        status: 'RESOLVED_REFUND',
        refund: const RefundInfo(
          id: 'l1',
          status: 'PENDING',
          amount: 12000,
          reported: false,
        ),
      );
    await pump(t, '/disputes/d1', api);
    expect(find.textContaining('Menunggu Anda membayar'), findsOneWidget);
    await t.enterText(find.byType(TextField).first, 'Tunai diserahkan');
    await t.tap(byId('seller_refund_mark_paid_btn'));
    await t.pumpAndSettle();
    expect(api.paid.single, ('l1', 'Tunai diserahkan'));
    await t.pumpWidget(const SizedBox());
  });

  testWidgets('retur wajib: tombol barang diambil', (t) async {
    final api = FakeDisputes()
      ..value = dispute(status: 'RESOLVED_REFUND', returnRequired: true);
    await pump(t, '/disputes/d1', api);
    await t.tap(byId('seller_return_picked_up_btn'));
    await t.pumpAndSettle();
    expect(api.pickups, ['d1']);
    await t.pumpWidget(const SizedBox());
  });
}
