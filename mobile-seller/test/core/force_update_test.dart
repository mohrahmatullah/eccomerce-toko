import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/gate/app_gate.dart';
import 'package:seller/core/gate/gate_providers.dart';
import 'package:seller/core/gate/version.dart';
import 'package:seller/core/network/gate_interceptor.dart';

import '../support/gate_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class _Upgrade implements HttpClientAdapter {
  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<List<int>>? requestStream,
    Future<void>? cancelFuture,
  ) async => ResponseBody.fromString(
    jsonEncode({
      'error': {'code': 'APP_UPGRADE_REQUIRED', 'message': 'x'},
    }),
    426,
    headers: {
      Headers.contentTypeHeader: [Headers.jsonContentType],
    },
  );
  @override
  void close({bool force = false}) {}
}

Future<ProviderContainer> pumpGate(WidgetTester t, FakeGateApi gate) async {
  final c = ProviderContainer(
    overrides: [gateApiProvider.overrideWithValue(gate)],
  );
  addTearDown(c.dispose);
  await t.pumpWidget(
    UncontrolledProviderScope(
      container: c,
      child: const MaterialApp(home: AppGate(child: Text('beranda'))),
    ),
  );
  await t.pumpAndSettle();
  return c;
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
    expect(isOlderVersion('1.2.0', '1.2.0'), isFalse);
    expect(isOlderVersion('1.10.0', '1.9.9'), isFalse);
    expect(isOlderVersion('abc', '1.0.0'), isTrue);
    expect(isOlderVersion('1.0.0', 'rusak'), isFalse);
  });

  testWidgets('C07 versi di bawah minimum: layar force-update menutup app', (
    t,
  ) async {
    await pumpGate(t, FakeGateApi()..min = '9.9.9');
    expect(byId('force_update_screen'), findsOneWidget);
    expect(byId('force_update_cta'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
    await t.binding.handlePopRoute();
    await t.pumpAndSettle();
    expect(byId('force_update_screen'), findsOneWidget);
  });

  testWidgets('versi sama dengan minimum: app berjalan normal', (t) async {
    await pumpGate(t, FakeGateApi()..min = '1.0.0');
    expect(byId('force_update_screen'), findsNothing);
    expect(find.text('beranda'), findsOneWidget);
  });

  testWidgets('respons 426 dari API menyalakan force-update', (t) async {
    final c = await pumpGate(t, FakeGateApi());
    final dio = Dio(BaseOptions(baseUrl: 'http://x'))
      ..httpClientAdapter = _Upgrade()
      ..interceptors.add(
        GateInterceptor(
          onUpgradeRequired: () =>
              c.read(forceUpdateProvider.notifier).require(),
        ),
      );
    await t.runAsync(
      () => expectLater(
        dio.get<void>('/seller/orders'),
        throwsA(isA<DioException>()),
      ),
    );
    await t.pumpAndSettle();
    expect(byId('force_update_screen'), findsOneWidget);
  });

  testWidgets(
    'Back Android tidak menutup aplikasi saat force-update (gate di MaterialApp.builder)',
    (t) async {
      final container = ProviderContainer(
        overrides: [
          gateApiProvider.overrideWithValue(FakeGateApi()..min = '9.9.9'),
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
