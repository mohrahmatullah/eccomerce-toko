import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/app.dart';
import 'package:seller/core/gate/gate_providers.dart';
import 'package:seller/core/providers.dart';
import 'package:seller/core/push/push_providers.dart';
import 'package:seller/features/auth/presentation/auth_providers.dart';

import '../support/auth_fakes.dart';
import '../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<void> pumpApp(WidgetTester t) async {
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        authRepositoryProvider.overrideWithValue(FakeAuthRepository()),
        secureStoreProvider.overrideWithValue(MemStore()),
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
    ),
  );
  await t.pumpAndSettle();
}

// hardening-release-C19 (NFR-07): target sentuh >= 48 dp pada layar kunci penjual.
void main() {
  testWidgets('layar sambutan memenuhi androidTapTargetGuideline', (t) async {
    final h = t.ensureSemantics();
    await pumpApp(t);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    h.dispose();
  });

  testWidgets('layar masuk memenuhi androidTapTargetGuideline', (t) async {
    final h = t.ensureSemantics();
    await pumpApp(t);
    if (byId('landing_hero').evaluate().isNotEmpty) {
      await t.tap(byId('landing_cta_login'));
      await t.pumpAndSettle();
    }
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    h.dispose();
  });
}
