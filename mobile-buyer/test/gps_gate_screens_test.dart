import 'package:buyer/core/location/gps_gate.dart';
import 'package:buyer/core/location/gps_gate_host.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'support/location_fakes.dart';

Finder byId(String id) => find.bySemanticsIdentifier(id);

LocationSnapshot snap({
  bool provider = true,
  bool service = true,
  LocationPermissionLevel perm = LocationPermissionLevel.precise,
  double? acc = 8,
  bool mock = false,
}) => LocationSnapshot(
  hasProvider: provider,
  serviceEnabled: service,
  permission: perm,
  accuracyM: acc,
  isMock: mock,
);

Future<FakeLocationService> pump(
  WidgetTester tester,
  LocationSnapshot initial,
) async {
  final svc = FakeLocationService(initial);
  await tester.pumpWidget(
    ProviderScope(
      overrides: [locationServiceProvider.overrideWithValue(svc)],
      child: const MaterialApp(
        home: GpsGateHost(child: Scaffold(body: Text('beranda'))),
      ),
    ),
  );
  await tester.pumpAndSettle();
  return svc;
}

void main() {
  late SemanticsHandle semantics;
  setUp(
    () => semantics = TestWidgetsFlutterBinding.ensureInitialized()
        .ensureSemantics(),
  );
  tearDown(() => semantics.dispose());

  testWidgets('C01: izin dan GPS aktif -> tanpa gate', (tester) async {
    await pump(tester, snap());
    expect(byId('gps_gate_root'), findsNothing);
    expect(find.text('beranda'), findsOneWidget);
  });

  testWidgets('C03/E06: GPS mati -> gate muncul, menyala -> hilang', (
    tester,
  ) async {
    final svc = await pump(tester, snap());
    svc.set(snap(service: false));
    await tester.pumpAndSettle();
    expect(byId('gps_gate_root'), findsOneWidget);
    expect(find.text('Aktifkan Lokasi'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
    svc.set(snap());
    await tester.pumpAndSettle();
    expect(byId('gps_gate_root'), findsNothing);
    expect(find.text('beranda'), findsOneWidget);
  });

  testWidgets('N08: ditolak permanen -> tombol pengaturan aplikasi', (
    tester,
  ) async {
    final svc = await pump(
      tester,
      snap(perm: LocationPermissionLevel.deniedForever),
    );
    expect(byId('gps_gate_settings_button'), findsOneWidget);
    expect(find.text('Buka Pengaturan Aplikasi'), findsOneWidget);
    await tester.tap(byId('gps_gate_settings_button'));
    await tester.pumpAndSettle();
    expect(svc.calls, ['appSettings']);
  });

  testWidgets('E01: hanya perkiraan -> tombol presisi', (tester) async {
    final svc = await pump(
      tester,
      snap(perm: LocationPermissionLevel.approximate),
    );
    expect(byId('gps_gate_precise_button'), findsOneWidget);
    await tester.tap(byId('gps_gate_precise_button'));
    await tester.pumpAndSettle();
    expect(svc.calls, ['request']);
  });

  testWidgets('izin ditolak -> Aktifkan Lokasi meminta izin', (tester) async {
    final svc = await pump(tester, snap(perm: LocationPermissionLevel.denied));
    await tester.tap(byId('gps_gate_enable_button'));
    await tester.pumpAndSettle();
    expect(svc.calls, ['request']);
  });

  testWidgets('akurasi rendah -> peringatan', (tester) async {
    await pump(tester, snap(acc: 150));
    expect(byId('gps_gate_accuracy_warning'), findsOneWidget);
  });

  testWidgets('E05: tanpa penyedia lokasi -> unsupported', (tester) async {
    await pump(tester, snap(provider: false));
    expect(byId('gps_gate_unsupported'), findsOneWidget);
    expect(find.text('Perangkat ini tidak mendukung lokasi.'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
  });

  testWidgets('N07: mock -> layar blokir tanpa fitur lain', (tester) async {
    await pump(tester, snap(mock: true));
    expect(byId('gps_gate_mock_block'), findsOneWidget);
    expect(find.text('Matikan aplikasi lokasi palsu.'), findsOneWidget);
    expect(byId('gps_gate_mock_help_button'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
  });

  testWidgets('M08: tombol kembali tidak menutup gate', (tester) async {
    await pump(tester, snap(service: false));
    await tester.binding.handlePopRoute();
    await tester.pumpAndSettle();
    expect(byId('gps_gate_root'), findsOneWidget);
    expect(find.text('beranda'), findsNothing);
  });
}
