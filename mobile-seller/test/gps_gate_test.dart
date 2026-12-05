import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/location/gps_gate.dart';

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

void main() {
  test('C01: izin presisi + GPS aktif -> tanpa gate', () {
    expect(evaluateGate(snap()), GpsGateState.open);
  });

  test('C03/E06: GPS mati lalu menyala', () {
    expect(evaluateGate(snap(service: false)), GpsGateState.serviceOff);
    expect(evaluateGate(snap()), GpsGateState.open);
  });

  test('izin ditolak, ditolak permanen (N08), hanya perkiraan (E01)', () {
    expect(
      evaluateGate(snap(perm: LocationPermissionLevel.denied)),
      GpsGateState.permissionDenied,
    );
    expect(
      evaluateGate(snap(perm: LocationPermissionLevel.deniedForever)),
      GpsGateState.permissionDeniedForever,
    );
    expect(
      evaluateGate(snap(perm: LocationPermissionLevel.approximate)),
      GpsGateState.approximateOnly,
    );
  });

  test(
    'E05: tanpa penyedia lokasi -> unsupported, mengalahkan status lain',
    () {
      expect(
        evaluateGate(snap(provider: false, service: false)),
        GpsGateState.unsupported,
      );
    },
  );

  test('N07: mock + BLOCK -> blokir; WARN -> lolos', () {
    expect(evaluateGate(snap(mock: true)), GpsGateState.mockBlocked);
    expect(evaluateGate(snap(mock: true), blockMock: false), GpsGateState.open);
  });

  test('akurasi: 100 m lolos, 101 m peringatan, tanpa fix lolos', () {
    expect(evaluateGate(snap(acc: 100)), GpsGateState.open);
    expect(evaluateGate(snap(acc: 101)), GpsGateState.accuracyLow);
    expect(evaluateGate(snap(acc: null)), GpsGateState.open);
  });

  test('teks id-ID', () {
    expect(GpsGateTexts.enableButton, 'Aktifkan Lokasi');
    expect(GpsGateTexts.settingsButton, 'Buka Pengaturan Aplikasi');
    expect(
      GpsGateTexts.forState(GpsGateState.mockBlocked),
      'Matikan aplikasi lokasi palsu.',
    );
    expect(
      GpsGateTexts.forState(GpsGateState.unsupported),
      'Perangkat ini tidak mendukung lokasi.',
    );
    for (final s in GpsGateState.values.where((s) => s != GpsGateState.open)) {
      expect(GpsGateTexts.forState(s), isNotEmpty);
    }
  });
}
