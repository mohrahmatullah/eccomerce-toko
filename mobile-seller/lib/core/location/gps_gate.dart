/// Logika gate lokasi (BUY-GPS-01, SEC-14): murni, tanpa plugin, agar bisa diuji tanpa perangkat.
/// Salinan per aplikasi (bukan dibagi lintas applicationId).
library;

/// Batas akurasi (m) di atas ini dianggap rendah; sama dengan server (`LOW_ACCURACY_M`).
const double kLowAccuracyM = 100;

enum LocationPermissionLevel { denied, deniedForever, approximate, precise }

enum GpsGateState {
  /// Lolos: tidak ada gate.
  open,

  /// Perangkat tanpa penyedia lokasi (`gps_gate_unsupported`).
  unsupported,

  /// `is_mock` dan kebijakan BLOCK (`gps_gate_mock_block`).
  mockBlocked,

  /// Layanan lokasi mati.
  serviceOff,

  /// Izin ditolak, masih bisa diminta.
  permissionDenied,

  /// Ditolak permanen: arahkan ke pengaturan aplikasi (`gps_gate_settings_button`).
  permissionDeniedForever,

  /// Hanya izin perkiraan: minta presisi (`gps_gate_precise_button`).
  approximateOnly,

  /// Akurasi >100 m: peringatan, tunggu fix lebih baik (`gps_gate_accuracy_warning`).
  accuracyLow,
}

class LocationSnapshot {
  const LocationSnapshot({
    required this.hasProvider,
    required this.serviceEnabled,
    required this.permission,
    this.accuracyM,
    this.isMock = false,
  });

  final bool hasProvider;
  final bool serviceEnabled;
  final LocationPermissionLevel permission;
  final double? accuracyM;
  final bool isMock;
}

/// Urutan prioritas: tanpa penyedia, mock, layanan mati, izin, akurasi. Dipanggil saat buka dan setiap `resume`.
GpsGateState evaluateGate(
  LocationSnapshot s, {
  bool blockMock = true,
}) {
  if (!s.hasProvider) return GpsGateState.unsupported;
  if (s.isMock && blockMock) return GpsGateState.mockBlocked;
  if (!s.serviceEnabled) return GpsGateState.serviceOff;
  switch (s.permission) {
    case LocationPermissionLevel.denied:
      return GpsGateState.permissionDenied;
    case LocationPermissionLevel.deniedForever:
      return GpsGateState.permissionDeniedForever;
    case LocationPermissionLevel.approximate:
      return GpsGateState.approximateOnly;
    case LocationPermissionLevel.precise:
      break;
  }
  final acc = s.accuracyM;
  if (acc != null && acc > kLowAccuracyM) return GpsGateState.accuracyLow;
  return GpsGateState.open;
}

/// Teks id-ID gate dan blokir (design.md Screens).
abstract final class GpsGateTexts {
  static const enableButton = 'Aktifkan Lokasi';
  static const settingsButton = 'Buka Pengaturan Aplikasi';
  static const preciseButton = 'Aktifkan Lokasi Presisi';
  static const mockBlock = 'Matikan aplikasi lokasi palsu.';
  static const unsupported = 'Perangkat ini tidak mendukung lokasi.';
  static const accuracyWarning =
      'Akurasi lokasi rendah. Tunggu sinyal GPS lebih baik.';
  static const verified = 'Lokasi terverifikasi';

  static String forState(GpsGateState s) => switch (s) {
        GpsGateState.open => '',
        GpsGateState.unsupported => unsupported,
        GpsGateState.mockBlocked => mockBlock,
        GpsGateState.serviceOff => 'Nyalakan layanan lokasi (GPS) untuk melanjutkan.',
        GpsGateState.permissionDenied => 'Izinkan akses lokasi untuk melanjutkan.',
        GpsGateState.permissionDeniedForever =>
          'Izin lokasi ditolak permanen. Buka pengaturan untuk mengizinkan.',
        GpsGateState.approximateOnly =>
          'Aplikasi memerlukan lokasi presisi, bukan perkiraan.',
        GpsGateState.accuracyLow => accuracyWarning,
      };
}
