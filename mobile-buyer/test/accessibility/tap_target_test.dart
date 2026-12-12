import 'package:buyer/app.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/core/push/push_providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/features/discovery/data/discovery_api.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';

import '../support/auth_fakes.dart';
import '../support/discovery_fakes.dart';
import '../support/gate_fakes.dart';
import '../support/location_fakes.dart';

Future<void> pumpApp(WidgetTester t, {bool signedIn = false}) async {
  final repo = FakeAuthRepository();
  if (signedIn) repo.restored = buyerSession;
  await t.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
        authRepositoryProvider.overrideWithValue(repo),
        secureStoreProvider.overrideWithValue(MemStore()),
        discoveryApiProvider.overrideWithValue(EmptyDiscoveryApi()),
        pushLifecycleProvider.overrideWith((ref) {}),
      ],
      child: const App(),
    ),
  );
  await t.pumpAndSettle();
}

// hardening-release-C19 (NFR-07): target sentuh >= 48 dp pada layar kunci.
void main() {
  testWidgets('layar masuk memenuhi androidTapTargetGuideline', (t) async {
    final h = t.ensureSemantics();
    await pumpApp(t);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    h.dispose();
  });

  testWidgets('beranda memenuhi androidTapTargetGuideline', (t) async {
    final h = t.ensureSemantics();
    await pumpApp(t, signedIn: true);
    await expectLater(t, meetsGuideline(androidTapTargetGuideline));
    h.dispose();
  });
}
