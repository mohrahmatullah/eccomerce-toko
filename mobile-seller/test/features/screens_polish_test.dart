import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/orders/domain/order_models.dart';
import 'package:seller/features/strikes/domain/strike_models.dart';

import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:seller/features/dashboard/data/dashboard_api.dart';
import 'package:seller/features/dashboard/presentation/dashboard_page.dart';

import '../disputes/disputes_test.dart' as dsp;
import 'dashboard/dashboard_test.dart' as dsh;
import 'onboarding/onboarding_test.dart' as onb;

import 'package:seller/features/onboarding/presentation/onboarding_page.dart';
import 'package:seller/features/store/presentation/store_page.dart';

import '../orders/orders_test.dart' as ord;
import '../strikes/strikes_test.dart' as stk;
import 'notifications/notifications_test.dart' as ntf;
import '../support/auth_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> shrink(WidgetTester t, Size size, double scale) async {
  t.view.devicePixelRatio = 1.0;
  t.view.physicalSize = size;
  t.platformDispatcher.textScaleFactorTestValue = scale;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
  await t.pumpAndSettle();
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  final sizes = [
    ('320x568 skala 1,3', const Size(320, 568), 1.3),
    ('tablet 800x1280', const Size(800, 1280), 1.0),
  ];

  for (final (name, size, scale) in sizes) {
    testWidgets('C05: notifikasi tanpa overflow pada $name', (t) async {
      await ntf.pump(t, ntf.FakeNotifs(), MemStore());
      await shrink(t, size, scale);
      expect(byId('notif_item_0'), findsOneWidget);
      expect(t.takeException(), isNull);
    });

    testWidgets('C06: strike tanpa overflow pada $name', (t) async {
      await stk.pump(
        t,
        stk.FakeStrikes(StrikeSummary(items: [stk.row('a')], warning: true)),
      );
      await shrink(t, size, scale);
      expect(byId('strike_item_a'), findsOneWidget);
      expect(byId('strikes_warning_banner'), findsOneWidget);
      expect(t.takeException(), isNull);
    });

    testWidgets(
      'C07: detail pesanan baru dan serah-terima tanpa overflow pada $name',
      (t) async {
        final api = ord.FakeApi()
          ..value = ord.sample('PENDING_SELLER', expires: DateTime(2099));
        await ord.pump(t, api, '/orders/o1');
        await shrink(t, size, scale);
        expect(byId('order_status'), findsOneWidget);
        await t.dragUntilVisible(
          byId('new_order_accept_btn'),
          find.byType(ListView),
          const Offset(0, -120),
        );
        expect(byId('new_order_accept_btn'), findsOneWidget);
        expect(t.takeException(), isNull);
        await t.pumpWidget(const SizedBox());
        final api2 = ord.FakeApi()
          ..value = ord.sample(
            'OUT_FOR_DELIVERY',
            waited: 5,
            handover: HandoverState(attemptsLeft: 5, expiresAt: DateTime(2099)),
          );
        await ord.pump(t, api2, '/orders/o1/handover');
        await shrink(t, size, scale);
        await t.pumpAndSettle();
        expect(byId('deliver_pin_input'), findsOneWidget);
        expect(t.takeException(), isNull);
        await t.pumpWidget(const SizedBox());
      },
    );

    testWidgets('C09: dashboard tanpa overflow pada $name', (t) async {
      await shrink(t, size, scale);
      await t.pumpWidget(
        ProviderScope(
          overrides: [dashboardApiProvider.overrideWithValue(dsh.FakeDash())],
          child: const MaterialApp(home: DashboardPage()),
        ),
      );
      await t.pumpAndSettle();
      expect(byId('dashboard_status_banner'), findsOneWidget);
      expect(byId('dashboard_warning'), findsOneWidget);
      expect(t.takeException(), isNull);
    });

    testWidgets('C08: daftar dan detail sengketa tanpa overflow pada $name', (
      t,
    ) async {
      await dsp.pump(t, '/disputes', dsp.FakeDisputes());
      await shrink(t, size, scale);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
      await dsp.pump(t, '/disputes/d1', dsp.FakeDisputes());
      await shrink(t, size, scale);
      expect(byId('seller_dispute_status'), findsOneWidget);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
    });

    testWidgets(
      'C13: toko saya aktif dan wizard langkah 1 tanpa overflow pada $name',
      (t) async {
        final api = onb.FakeStoreApi()..store = onb.storeWith('ACTIVE');
        await onb.pump(t, const StorePage(), api);
        await shrink(t, size, scale);
        expect(byId('store_name'), findsOneWidget);
        expect(byId('store_open_state'), findsOneWidget);
        expect(t.takeException(), isNull);
        await t.pumpWidget(const SizedBox());
        await onb.pump(t, const OnboardingPage(), onb.FakeStoreApi());
        await shrink(t, size, scale);
        expect(byId('reg_progress'), findsOneWidget);
        expect(byId('reg_next_button'), findsOneWidget);
        expect(t.takeException(), isNull);
        await t.pumpWidget(const SizedBox());
      },
    );
  }
}
