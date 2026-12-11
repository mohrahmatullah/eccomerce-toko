import 'dart:async';

import 'package:buyer/app.dart';
import 'package:buyer/core/network/connectivity.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/auth_fakes.dart';
import 'support/location_fakes.dart';
import 'support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<StreamController<bool>> pump(WidgetTester tester) async {
  final online = StreamController<bool>();
  addTearDown(online.close);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        gateApiProvider.overrideWithValue(FakeGateApi()),
        locationServiceProvider.overrideWithValue(FakeLocationService()),
        authRepositoryProvider.overrideWithValue(FakeAuthRepository()),
        secureStoreProvider.overrideWithValue(MemStore()),
        onlineProvider.overrideWith((ref) => online.stream),
      ],
      child: const App(),
    ),
  );
  return online;
}

bool enabled(WidgetTester tester, String id) => tester
    .widget<FilledButton>(
      find.descendant(of: byId(id), matching: find.byType(FilledButton)),
    )
    .enabled;

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('offline: banner tampil dan tombol utama nonaktif', (t) async {
    final online = await pump(t);
    online.add(false);
    await t.pumpAndSettle();
    expect(byId('offline_banner'), findsOneWidget);
    expect(
      find.text('Anda sedang offline. Periksa koneksi internet.'),
      findsOneWidget,
    );
    expect(enabled(t, 'auth_submit_button'), isFalse);
  });

  testWidgets(
    'online: tanpa banner dan tombol aktif; kembali online menyembunyikan banner',
    (t) async {
      final online = await pump(t);
      online.add(true);
      await t.pumpAndSettle();
      expect(byId('offline_banner'), findsNothing);
      expect(enabled(t, 'auth_submit_button'), isTrue);

      online.add(false);
      await t.pumpAndSettle();
      expect(byId('offline_banner'), findsOneWidget);
      online.add(true);
      await t.pumpAndSettle();
      expect(byId('offline_banner'), findsNothing);
      expect(enabled(t, 'auth_submit_button'), isTrue);
    },
  );
}
