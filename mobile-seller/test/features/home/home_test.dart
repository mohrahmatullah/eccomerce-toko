import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/app.dart';
import 'package:seller/core/gate/gate_providers.dart';
import 'package:seller/core/providers.dart';
import 'package:seller/core/widgets/ddk_layout.dart';
import 'package:seller/core/push/push_providers.dart';
import 'package:seller/features/auth/presentation/auth_providers.dart';
import 'package:seller/features/dashboard/domain/dashboard_models.dart';
import 'package:seller/features/home/presentation/home_page.dart';
import 'package:seller/features/orders/domain/order_models.dart';

import '../../support/auth_fakes.dart';
import '../../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

const _dash = Dashboard(
  storeStatus: 'ACTIVE',
  ordersToday: 12,
  cashToday: 348000,
  acceptRate: 95,
  rating: 4.8,
  activeStrikes: 0,
  warnings: [],
);

OrderRow _pending(String id) => OrderRow(
  id: id,
  code: 'DDK-$id',
  status: 'PENDING_SELLER',
  version: 1,
  total: 30000,
  itemsCount: 1,
  expiresAt: DateTime.now().add(const Duration(minutes: 9)),
);

Future<void> pumpHome(
  WidgetTester t, {
  required Future<HomeSummary> Function() summary,
  Size size = const Size(360, 800),
  double textScale = 1.0,
}) async {
  t.view.physicalSize = size * t.view.devicePixelRatio;
  t.platformDispatcher.textScaleFactorTestValue = textScale;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        authRepositoryProvider.overrideWithValue(
          FakeAuthRepository()..restored = sellerSession,
        ),
        secureStoreProvider.overrideWithValue(MemStore()),
        pushLifecycleProvider.overrideWith((ref) {}),
        homeSummaryProvider.overrideWith((ref) => summary()),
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

  testWidgets('C01 beranda terisi: status toko, angka, pintasan', (t) async {
    await pumpHome(
      t,
      summary: () async => const HomeSummary(
        dashboard: _dash,
        storeName: 'Warung Bu Sri',
        storeOpen: true,
      ),
    );
    expect(find.text('Warung Bu Sri'), findsOneWidget);
    expect(find.text('Toko buka'), findsOneWidget);
    expect(find.text('12'), findsOneWidget);
    expect(find.text('Rp 348.000'), findsOneWidget);
    for (final id in [
      'seller_open_orders_button',
      'seller_open_products_button',
      'seller_open_store_button',
      'seller_open_dashboard_button',
      'seller_open_notifications_button',
    ]) {
      expect(byId(id), findsOneWidget, reason: id);
    }
    // N01: tanpa pesanan baru tidak ada kartu aksi
    expect(byId('home_pending_card'), findsNothing);
  });

  testWidgets('C03 pesanan baru: kartu aksi dengan jumlah', (t) async {
    await pumpHome(
      t,
      summary: () async => HomeSummary(
        dashboard: _dash,
        storeOpen: true,
        pending: [_pending('1'), _pending('2')],
      ),
    );
    expect(find.text('2 pesanan baru'), findsOneWidget);
    expect(byId('home_pending_open_button'), findsOneWidget);
  });

  testWidgets('E01 ringkasan gagal: pesan dan pintasan tetap dipakai', (
    t,
  ) async {
    await pumpHome(t, summary: () async => throw Exception('offline'));
    expect(find.text('Ringkasan belum dapat dimuat.'), findsOneWidget);
    expect(find.text('-'), findsNWidgets(2));
    expect(byId('seller_open_products_button'), findsOneWidget);
  });

  testWidgets('C04/C05 tab Akun lalu Kembali sistem ke Beranda', (t) async {
    await pumpHome(t, summary: () async => const HomeSummary(dashboard: _dash));
    await t.tap(byId('seller_nav_account'));
    await t.pumpAndSettle();
    expect(byId('auth_logout_button'), findsOneWidget);
    expect(byId('seller_home'), findsNothing);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(byId('seller_home'), findsOneWidget);
  });

  testWidgets('C06 layar 320x568 dengan teks 1,3 tanpa overflow', (t) async {
    await pumpHome(
      t,
      size: const Size(320, 568),
      textScale: 1.3,
      summary: () async => HomeSummary(
        dashboard: _dash,
        storeName: 'Warung Bu Sri Dengan Nama Toko Yang Sangat Panjang Sekali',
        storeOpen: true,
        pending: [_pending('1')],
      ),
    );
    expect(t.takeException(), isNull);
    await t.tap(byId('seller_nav_account'));
    await t.pumpAndSettle();
    expect(t.takeException(), isNull);
  });

  testWidgets('C06 tablet 800x1280: konten dibatasi lebar', (t) async {
    await pumpHome(
      t,
      size: const Size(800, 1280),
      summary: () async => const HomeSummary(dashboard: _dash),
    );
    final box = find
        .descendant(
          of: find.byType(DdkPage),
          matching: find.byType(ConstrainedBox),
        )
        .first;
    final w = t.getSize(box).width;
    expect(w, lessThanOrEqualTo(640));
  });
}
