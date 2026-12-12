import 'package:buyer/core/providers.dart';
import 'package:buyer/features/discovery/domain/discovery_models.dart';
import 'package:buyer/features/discovery/presentation/filter_sheet.dart';
import 'package:buyer/features/profile/data/profile_api.dart';
import 'package:buyer/features/profile/presentation/help_page.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../disputes/disputes_test.dart' as dsp;
import '../support/auth_fakes.dart';
import 'profile/profile_test.dart' as prf;
import 'reviews/review_test.dart' as rvw;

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
    testWidgets('C10: ulasan tanpa overflow pada $name', (t) async {
      await rvw.pump(t, rvw.FakeReviewsApi());
      await shrink(t, size, scale);
      expect(byId('review_submit'), findsOneWidget);
      expect(t.takeException(), isNull);
    });

    testWidgets('C11: profil dan bantuan tanpa overflow pada $name', (t) async {
      await prf.pump(t, prf.FakeProfileApi());
      await shrink(t, size, scale);
      expect(byId('profile_save'), findsOneWidget);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
      await t.pumpWidget(
        ProviderScope(
          overrides: [
            profileApiProvider.overrideWithValue(prf.FakeProfileApi()),
            secureStoreProvider.overrideWithValue(MemStore()),
          ],
          child: const MaterialApp(home: HelpPage()),
        ),
      );
      await shrink(t, size, scale);
      expect(byId('help_faq_list'), findsOneWidget);
      expect(t.takeException(), isNull);
    });

    testWidgets('C12: form komplain dan filter tanpa overflow pada $name', (
      t,
    ) async {
      await dsp.pump(t, '/orders/o1/dispute');
      await shrink(t, size, scale);
      await t.dragUntilVisible(
        byId('dispute_description'),
        find.byType(ListView),
        const Offset(0, -150),
      );
      expect(byId('dispute_description'), findsOneWidget);
      expect(t.takeException(), isNull);
      await t.pumpWidget(const SizedBox());
      await t.pumpWidget(
        MaterialApp(
          home: Scaffold(
            body: Builder(
              builder: (c) => TextButton(
                onPressed: () =>
                    showFilterSheet(c, const DiscoveryFilter(), const []),
                child: const Text('buka'),
              ),
            ),
          ),
        ),
      );
      await shrink(t, size, scale);
      await t.tap(find.text('buka'));
      await t.pumpAndSettle();
      expect(byId('disc_filter_apply'), findsOneWidget);
      expect(t.takeException(), isNull);
    });
  }
}
