import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/features/strikes/data/strikes_api.dart';
import 'package:seller/features/strikes/domain/strike_models.dart';
import 'package:seller/features/strikes/presentation/strikes_page.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeStrikes implements StrikesApi {
  FakeStrikes(this.value);
  StrikeSummary value;
  final appeals = <String>[];
  @override
  Future<StrikeSummary> list() async => value;
  @override
  Future<void> appeal(String reason) async => appeals.add(reason);
}

StrikeRow row(String id) => StrikeRow(
  id: id,
  code: 'SELLER_TIMEOUT',
  createdAt: DateTime.utc(2026, 12, 2, 3),
  expiresAt: DateTime.utc(2027, 3, 2, 3),
  active: true,
);

Future<void> pump(WidgetTester t, FakeStrikes api) async {
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(800, 3200);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    ProviderScope(
      overrides: [strikesApiProvider.overrideWithValue(api)],
      child: const MaterialApp(home: StrikesPage()),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  testWidgets(
    'daftar strike dengan tanggal kedaluwarsa dan banner peringatan',
    (t) async {
      await pump(
        t,
        FakeStrikes(StrikeSummary(items: [row('a'), row('b')], warning: true)),
      );
      expect(byId('strikes_list'), findsOneWidget);
      expect(byId('strike_item_a'), findsOneWidget);
      expect(byId('strike_item_b'), findsOneWidget);
      expect(find.textContaining('Kedaluwarsa 02 Mar 2027'), findsNWidgets(2));
      expect(byId('strikes_warning_banner'), findsOneWidget);
      expect(
        find.text('Satu strike lagi menangguhkan toko Anda'),
        findsOneWidget,
      );
    },
  );

  testWidgets('kosong: Belum ada strike, tanpa banner', (t) async {
    await pump(t, FakeStrikes(const StrikeSummary(items: [], warning: false)));
    expect(byId('strikes_empty_text'), findsOneWidget);
    expect(find.text('Belum ada strike'), findsOneWidget);
    expect(byId('strikes_warning_banner'), findsNothing);
  });

  testWidgets('banding: tombol kirim nonaktif tanpa alasan, lalu terkirim', (
    t,
  ) async {
    final api = FakeStrikes(StrikeSummary(items: [row('a')], warning: false));
    await pump(t, api);
    await t.tap(byId('strike_appeal_btn'));
    await t.pumpAndSettle();
    FilledButton submit() => t.widget<FilledButton>(
      find.descendant(
        of: byId('strike_appeal_submit'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(submit().onPressed, isNull);
    await t.enterText(
      find.descendant(
        of: byId('strike_appeal_reason'),
        matching: find.byType(TextField),
      ),
      'Mohon ditinjau ulang',
    );
    await t.pump();
    expect(submit().onPressed, isNotNull);
    await t.tap(byId('strike_appeal_submit'));
    await t.pumpAndSettle();
    expect(api.appeals, ['Mohon ditinjau ulang']);
    expect(byId('strike_appeal_done'), findsOneWidget);
  });
}
