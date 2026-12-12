import 'dart:convert';

import 'package:buyer/core/gate/app_gate.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/network/gate_interceptor.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/auth_fakes.dart';
import '../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

Future<ProviderContainer> pumpGate(
  WidgetTester t,
  FakeGateApi gate, {
  bool signedIn = true,
}) async {
  final container = ProviderContainer(
    overrides: [
      gateApiProvider.overrideWithValue(gate),
      secureStoreProvider.overrideWithValue(MemStore()),
      authRepositoryProvider.overrideWithValue(
        FakeAuthRepository()..restored = signedIn ? buyerSession : null,
      ),
    ],
  );
  addTearDown(container.dispose);
  await t.pumpWidget(
    UncontrolledProviderScope(
      container: container,
      child: const MaterialApp(home: AppGate(child: Text('beranda'))),
    ),
  );
  await t.pumpAndSettle();
  return container;
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets(
    'C08 versi baru: layar persetujuan, setuju lalu lanjut ke beranda',
    (t) async {
      final gate = FakeGateApi.requiring();
      await pumpGate(t, gate);
      expect(byId('consent_screen'), findsOneWidget);
      expect(find.text('beranda'), findsNothing);
      await t.tap(byId('consent_accept'));
      await t.pumpAndSettle();
      // hanya versi yang kedaluwarsa (privasi) yang dicatat
      expect(gate.accepted, [('PRIVACY', '2')]);
      expect(byId('consent_screen'), findsNothing);
      expect(find.text('beranda'), findsOneWidget);
    },
  );

  testWidgets('layar persetujuan tidak dapat ditutup dengan tombol kembali', (
    t,
  ) async {
    await pumpGate(t, FakeGateApi.requiring());
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(byId('consent_screen'), findsOneWidget);
  });

  testWidgets('tanpa persetujuan tertunda: langsung beranda', (t) async {
    await pumpGate(t, FakeGateApi());
    expect(byId('consent_screen'), findsNothing);
    expect(find.text('beranda'), findsOneWidget);
  });

  testWidgets('belum masuk: layar persetujuan tidak tampil', (t) async {
    await pumpGate(t, FakeGateApi.requiring(), signedIn: false);
    expect(byId('consent_screen'), findsNothing);
  });

  testWidgets('403 CONSENT_REQUIRED dari API menampilkan layar persetujuan', (
    t,
  ) async {
    final gate = FakeGateApi();
    final c = await pumpGate(t, gate);
    gate.info = FakeGateApi.requiring().info;
    final dio = Dio(BaseOptions(baseUrl: 'http://x'))
      ..httpClientAdapter = _Forbidden()
      ..interceptors.add(
        GateInterceptor(
          onUpgradeRequired: () {},
          onConsentRequired: () =>
              c.read(gateProvider.notifier).setConsentRequired(true),
        ),
      );
    await t.runAsync(
      () => expectLater(
        dio.get<void>('/buyer/orders'),
        throwsA(isA<DioException>()),
      ),
    );
    await t.pumpAndSettle();
    expect(byId('consent_screen'), findsOneWidget);
  });
}

class _Forbidden implements HttpClientAdapter {
  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<List<int>>? requestStream,
    Future<void>? cancelFuture,
  ) async => ResponseBody.fromString(
    jsonEncode({
      'error': {'code': 'CONSENT_REQUIRED', 'message': 'x'},
    }),
    403,
    headers: {
      Headers.contentTypeHeader: [Headers.jsonContentType],
    },
  );
  @override
  void close({bool force = false}) {}
}
