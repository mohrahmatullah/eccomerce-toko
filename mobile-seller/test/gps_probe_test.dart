import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/location/gps_gate.dart';
import 'package:seller/core/location/gps_gate_host.dart';
import 'package:seller/core/location/location_check_api.dart';
import 'package:seller/core/location/mock_detector.dart';
import 'package:seller/core/network/connectivity.dart';
import 'package:seller/features/debug/seller_gps_probe.dart';

import 'support/location_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

class FakeCheckApi implements LocationCheckApi {
  FakeCheckApi(this.result, {this.error});
  final LocationCheckResult result;
  final Object? error;
  Map<String, bool>? signals;
  bool? sentMock;

  @override
  String get path => '/_test/gps-guarded';

  @override
  Future<LocationCheckResult> check({
    required double lat,
    required double lng,
    required double accuracyM,
    required bool isMock,
    Map<String, bool> clientSignals = const {},
    DateTime? capturedAt,
  }) async {
    signals = clientSignals;
    sentMock = isMock;
    if (error != null) throw error!;
    return result;
  }
}

Future<void> pump(
  WidgetTester tester,
  FakeLocationService svc,
  FakeCheckApi api, {
  bool online = true,
}) async {
  await tester.pumpWidget(
    ProviderScope(
      overrides: [
        locationServiceProvider.overrideWithValue(svc),
        onlineProvider.overrideWith((ref) => Stream.value(online)),
      ],
      child: MaterialApp(
        home: SellerGpsProbe(api: api, mock: MockDetector(forceMock: false)),
      ),
    ),
  );
  await tester.pumpAndSettle();
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  void mockChannel() {
    TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
        .setMockMethodCallHandler(
          const MethodChannel(MockDetector.channelName),
          (call) async => call.method == 'signals'
              ? {'emulator': true, 'root': false}
              : false,
        );
    addTearDown(
      () => TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger
          .setMockMethodCallHandler(
            const MethodChannel(MockDetector.channelName),
            null,
          ),
    );
  }

  testWidgets('C07: lokasi valid -> "Lokasi terverifikasi"', (tester) async {
    mockChannel();
    final api = FakeCheckApi(const LocationCheckResult(ok: true));
    await pump(tester, FakeLocationService(), api);
    await tester.tap(byId('seller_gps_probe_run_button'));
    await tester.pumpAndSettle();
    expect(find.text('Lokasi terverifikasi'), findsOneWidget);
    expect(api.sentMock, isFalse);
    expect(api.signals, {'emulator': true, 'root': false});
  });

  testWidgets('mock dari server -> pesan blokir id-ID', (tester) async {
    mockChannel();
    final api = FakeCheckApi(
      const LocationCheckResult(ok: false),
      error: Exception('MOCK_LOCATION_DETECTED'),
    );
    await pump(tester, FakeLocationService(), api);
    await tester.tap(byId('seller_gps_probe_run_button'));
    await tester.pumpAndSettle();
    expect(find.text('Matikan aplikasi lokasi palsu.'), findsOneWidget);
  });

  testWidgets('gate yang sama mengunci probe saat GPS mati', (tester) async {
    final svc = FakeLocationService(
      const LocationSnapshot(
        hasProvider: true,
        serviceEnabled: false,
        permission: LocationPermissionLevel.precise,
      ),
    );
    await pump(tester, svc, FakeCheckApi(const LocationCheckResult(ok: true)));
    expect(byId('gps_gate_root'), findsOneWidget);
    expect(byId('seller_gps_probe_run_button'), findsNothing);
  });

  testWidgets('offline -> tombol jalankan nonaktif', (tester) async {
    await pump(
      tester,
      FakeLocationService(),
      FakeCheckApi(const LocationCheckResult(ok: true)),
      online: false,
    );
    final btn = tester.widget<FilledButton>(
      find.descendant(
        of: byId('seller_gps_probe_run_button'),
        matching: find.byType(FilledButton),
      ),
    );
    expect(btn.enabled, isFalse);
  });
}
