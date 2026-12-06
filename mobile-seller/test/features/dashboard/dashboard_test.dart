import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/dashboard/data/dashboard_api.dart';
import 'package:seller/features/dashboard/domain/dashboard_models.dart';
import 'package:seller/features/dashboard/presentation/dashboard_page.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeDash implements DashboardApi {
  final periods = <String>[];
  @override
  Future<Dashboard> load(String period) async {
    periods.add(period);
    return Dashboard.fromJson({
      'store_status': 'ACTIVE',
      'orders_today': period == 'today' ? 3 : 9,
      'cash_today': 125000,
      'accept_rate': 80.0,
      'rating': 4.5,
      'active_strikes': 2,
      'warnings': [
        {
          'code': 'STRIKE_WARNING',
          'message': 'Satu strike lagi menangguhkan toko Anda',
        },
      ],
    });
  }
}

void main() {
  testWidgets('metrik, peringatan, dan ganti periode', (t) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = const Size(800, 3200);
    addTearDown(t.view.resetPhysicalSize);
    addTearDown(t.view.resetDevicePixelRatio);
    final api = FakeDash();
    await t.pumpWidget(
      ProviderScope(
        overrides: [dashboardApiProvider.overrideWithValue(api)],
        child: const MaterialApp(home: DashboardPage()),
      ),
    );
    await t.pumpAndSettle();
    expect(byId('dashboard_orders_today'), findsOneWidget);
    expect(find.text('3'), findsOneWidget);
    expect(find.text('Rp 125.000'), findsOneWidget);
    expect(find.text('80%'), findsOneWidget);
    expect(find.text('4.5'), findsOneWidget);
    expect(byId('dashboard_warning'), findsOneWidget);
    await t.tap(byId('dashboard_period_7d'));
    await t.pumpAndSettle();
    expect(api.periods, ['today', '7d']);
    expect(find.text('9'), findsOneWidget);
  });
}
