import 'dart:convert';

import 'package:buyer/core/gate/app_gate.dart';
import 'package:buyer/core/gate/gate_providers.dart';
import 'package:buyer/core/gate/version.dart';
import 'package:buyer/core/network/gate_interceptor.dart';
import 'package:buyer/core/providers.dart';
import 'package:buyer/features/auth/presentation/auth_providers.dart';
import 'package:dio/dio.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import '../support/auth_fakes.dart';
import '../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class _Adapter implements HttpClientAdapter {
  _Adapter(this.status, this.body);
  final int status;
  final Map<String, Object?> body;
  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<List<int>>? requestStream,
    Future<void>? cancelFuture,
  ) async => ResponseBody.fromString(
    jsonEncode(body),
    status,
    headers: {
      Headers.contentTypeHeader: [Headers.jsonContentType],
    },
  );
  @override
  void close({bool force = false}) {}
}

Future<ProviderContainer> pumpGate(WidgetTester t, FakeGateApi gate) async {
  final container = ProviderContainer(
    overrides: [
      gateApiProvider.overrideWithValue(gate),
      secureStoreProvider.overrideWithValue(MemStore()),
      authRepositoryProvider.overrideWithValue(
        FakeAuthRepository()..restored = buyerSession,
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

  test('perbandingan versi: lebih lama, sama, lebih baru, rusak', () {
    expect(isOlderVersion('1.1.9', '1.2.0'), isTrue);
    expect(isOlderVersion('1.2.0', '1.2.0'), isFalse); // E04: sama diizinkan
    expect(isOlderVersion('1.10.0', '1.9.9'), isFalse);
    expect(isOlderVersion('0.9.0', '1.0.0'), isTrue);
    expect(isOlderVersion('1.0.0-rc1', '1.0.0'), isFalse);
    expect(isOlderVersion('abc', '1.0.0'), isTrue);
    expect(isOlderVersion('1.0.0', 'rusak'), isFalse);
  });

  testWidgets('C06 versi di bawah minimum: layar force-update menutup app', (
    t,
  ) async {
    await pumpGate(t, FakeGateApi()..min = '9.9.9');
    expect(byId('force_update_screen'), findsOneWidget);
    expect(byId('force_update_cta'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
    expect(find.text('Perbarui aplikasi untuk melanjutkan.'), findsOneWidget);
  });

  testWidgets('versi sama dengan minimum: app berjalan normal', (t) async {
    await pumpGate(t, FakeGateApi()..min = '1.0.0');
    expect(byId('force_update_screen'), findsNothing);
    expect(find.text('beranda'), findsOneWidget);
  });

  testWidgets('respons 426 dari API menyalakan force-update', (t) async {
    final c = await pumpGate(t, FakeGateApi());
    expect(find.text('beranda'), findsOneWidget);
    final dio = Dio(BaseOptions(baseUrl: 'http://x'))
      ..httpClientAdapter = _Adapter(426, {
        'error': {'code': 'APP_UPGRADE_REQUIRED', 'message': 'x'},
      })
      ..interceptors.add(
        GateInterceptor(
          onUpgradeRequired: () =>
              c.read(gateProvider.notifier).requireUpdate(),
        ),
      );
    await t.runAsync(
      () => expectLater(
        dio.get<void>('/buyer/orders'),
        throwsA(isA<DioException>()),
      ),
    );
    await t.pumpAndSettle();
    expect(byId('force_update_screen'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
  });

  testWidgets(
    'Back Android tidak menutup aplikasi saat force-update (gate di MaterialApp.builder)',
    (t) async {
      final container = ProviderContainer(
        overrides: [
          gateApiProvider.overrideWithValue(FakeGateApi()..min = '9.9.9'),
          secureStoreProvider.overrideWithValue(MemStore()),
          authRepositoryProvider.overrideWithValue(
            FakeAuthRepository()..restored = buyerSession,
          ),
        ],
      );
      addTearDown(container.dispose);
      var systemPops = 0;
      t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
        SystemChannels.platform,
        (call) async {
          if (call.method == 'SystemNavigator.pop') systemPops++;
          return null;
        },
      );
      addTearDown(
        () => t.binding.defaultBinaryMessenger.setMockMethodCallHandler(
          SystemChannels.platform,
          null,
        ),
      );
      await t.pumpWidget(
        UncontrolledProviderScope(
          container: container,
          child: MaterialApp(
            builder: (context, child) => AppGate(child: child!),
            home: const Text('beranda'),
          ),
        ),
      );
      await t.pumpAndSettle();
      expect(byId('force_update_screen'), findsOneWidget);
      await t.binding.handlePopRoute();
      await t.pumpAndSettle();
      expect(systemPops, 0, reason: 'Back tidak boleh diteruskan ke sistem');
      expect(byId('force_update_screen'), findsOneWidget);
    },
  );
}
