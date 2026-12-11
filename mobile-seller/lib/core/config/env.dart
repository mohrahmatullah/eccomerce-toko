/// Konfigurasi build. Semua nilai datang dari `--dart-define`, tidak ada yang ditulis di kode.
/// Contoh: `flutter run --flavor dev --dart-define=API_BASE_URL=http://10.0.2.2:8080/api/v1`
abstract final class Env {
  static const apiBaseUrl = String.fromEnvironment('API_BASE_URL');
  static const appVersion = String.fromEnvironment(
    'APP_VERSION',
    defaultValue: '1.0.0',
  );

  /// Pin SPKI SHA-256 (base64) dipisah koma; wajib pada build rilis HTTPS (SEC-40).
  static const spkiPins = String.fromEnvironment('SPKI_PINS');

  /// Identitas klien untuk header `X-App-Id` (sama dengan applicationId).
  static const appId = 'com.daridanke.seller';

  /// Gagal keras bila `API_BASE_URL` tidak diberikan, agar tidak diam-diam memanggil alamat salah.
  static String requireApiBaseUrl() {
    if (apiBaseUrl.isEmpty) {
      throw StateError(
        'API_BASE_URL belum diberikan (--dart-define=API_BASE_URL=...).',
      );
    }
    return apiBaseUrl;
  }
}
