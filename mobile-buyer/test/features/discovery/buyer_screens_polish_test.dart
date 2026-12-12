import 'package:buyer/core/widgets/ddk_layout.dart';
import 'package:buyer/features/cart/domain/cart_models.dart';
import 'package:buyer/features/checkout/presentation/order_status_page.dart';
import 'package:buyer/features/disputes/data/disputes_api.dart';
import 'package:buyer/features/disputes/presentation/dispute_detail_page.dart';
import 'package:buyer/features/disputes/presentation/disputes_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_riverpod/misc.dart' show Override;
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../../disputes/disputes_test.dart' show FakeDisputesApi;

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> setView(WidgetTester t, Size size, double scale) async {
  t.view.devicePixelRatio = 1.0;
  t.view.physicalSize = size;
  t.platformDispatcher.textScaleFactorTestValue = scale;
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  addTearDown(t.platformDispatcher.clearTextScaleFactorTestValue);
}

Future<void> pumpPage(
  WidgetTester t,
  Widget page, {
  List<Override> o = const [],
}) async {
  await t.pumpWidget(
    ProviderScope(
      overrides: o,
      child: MaterialApp(home: page),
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

  final sizes = [
    ('320x568 skala 1,3', const Size(320, 568), 1.3),
    ('tablet 800x1280', const Size(800, 1280), 1.0),
  ];

  for (final (name, size, scale) in sizes) {
    testWidgets('C04: status pesanan menunggu tanpa overflow pada $name', (
      t,
    ) async {
      await setView(t, size, scale);
      final order = PlacedOrder(
        id: 'o1',
        code: 'DDK-0001',
        total: 30000,
        expiresAt: DateTime(2026, 12, 6, 10, 10),
      );
      await t.pumpWidget(
        MaterialApp(
          home: OrderStatusPage(
            order: order,
            now: () => DateTime(2026, 12, 6, 10),
          ),
        ),
      );
      expect(byId('order_countdown'), findsOneWidget);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
    });

    testWidgets('C05: daftar dan detail sengketa tanpa overflow pada $name', (
      t,
    ) async {
      await setView(t, size, scale);
      final api = FakeDisputesApi();
      await pumpPage(
        t,
        const DisputesPage(),
        o: [disputesApiProvider.overrideWithValue(api)],
      );
      expect(byId('dispute_list_item_d1'), findsOneWidget);
      expect(t.takeException(), isNull);
      await pumpPage(
        t,
        const DisputeDetailPage(disputeId: 'd1'),
        o: [disputesApiProvider.overrideWithValue(api)],
      );
      expect(byId('dispute_status'), findsOneWidget);
      expect(byId('dispute_timeline'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }

  testWidgets(
    'E04: DdkErrorState menampilkan pesan dan Coba lagi memanggil ulang',
    (t) async {
      var calls = 0;
      await pumpPage(
        t,
        Scaffold(
          body: DdkErrorState(message: 'Gagal.', onRetry: () => calls++),
        ),
      );
      expect(find.text('Gagal.'), findsOneWidget);
      await t.tap(find.text('Coba lagi'));
      expect(calls, 1);
    },
  );

  testWidgets('N03: daftar sengketa kosong menampilkan keadaan kosong', (
    t,
  ) async {
    final api = FakeDisputesApi();
    api.listEmpty = true;
    await pumpPage(
      t,
      const DisputesPage(),
      o: [disputesApiProvider.overrideWithValue(api)],
    );
    expect(byId('dispute_list_empty'), findsOneWidget);
    expect(find.text('Belum ada sengketa'), findsOneWidget);
  });
}
