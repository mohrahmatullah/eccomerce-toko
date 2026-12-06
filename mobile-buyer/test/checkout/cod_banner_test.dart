import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/features/cart/data/cart_api.dart';
import 'package:buyer/features/cart/domain/cart_models.dart';
import 'package:buyer/features/checkout/presentation/checkout_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/cart_fakes.dart';
import '../support/location_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> pump(WidgetTester t, FakeCartApi api) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(800, 3200);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        cartApiProvider.overrideWithValue(api),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
      ],
      child: const MaterialApp(home: CheckoutPage()),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  test('idDate memakai zona WIB', () {
    expect(idDate(DateTime.utc(2026, 12, 9, 3)), '09 Des 2026');
    expect(idDate(DateTime.utc(2026, 12, 8, 18)), '09 Des 2026');
  });

  testWidgets(
    'pembeli diblokir COD: banner bertanggal dan tombol Pesan nonaktif',
    (t) async {
      final api = FakeCartApi()
        ..quoteValue = Quote(
          id: 'q1',
          subtotal: 27000,
          deliveryFee: 3000,
          total: 30000,
          distanceM: 1000,
          codLimit: 150000,
          mismatch: false,
          eligible: false,
          reasons: const ['COD_BLOCKED'],
          codBlockedUntil: DateTime.utc(2026, 12, 9, 3),
        );
      await pump(t, api);
      expect(byId('cod_blocked_banner'), findsOneWidget);
      expect(find.text('COD Anda diblokir sampai 09 Des 2026'), findsOneWidget);
      final btn = t.widget<FilledButton>(
        find.descendant(
          of: byId('chk_place_order'),
          matching: find.byType(FilledButton),
        ),
      );
      expect(btn.onPressed, isNull);
    },
  );

  testWidgets('tanpa blokir: tidak ada banner; teks keselamatan tampil', (
    t,
  ) async {
    await pump(t, FakeCartApi());
    expect(byId('cod_blocked_banner'), findsNothing);
    expect(
      find.text('Bertemu penjual di tempat ramai bila memungkinkan'),
      findsOneWidget,
    );
    expect(byId('cod_safety_text'), findsOneWidget);
  });
}
