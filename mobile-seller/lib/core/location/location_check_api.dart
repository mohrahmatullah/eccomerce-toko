import 'package:dio/dio.dart';

/// Hasil `POST .../location/check`: `{ok, reason?}`.
class LocationCheckResult {
  const LocationCheckResult({required this.ok, this.reason});
  final bool ok;
  final String? reason;
}

/// Mengirim fix ke server untuk dinilai (flag klien bukan satu-satunya dasar, SEC-15).
/// Pembeli memakai `/buyer/location/check`; probe penjual (dev) memakai `/_test/gps-guarded`.
class LocationCheckApi {
  LocationCheckApi(this._dio, {this.path = '/buyer/location/check'});

  final Dio _dio;
  final String path;

  Future<LocationCheckResult> check({
    required double lat,
    required double lng,
    required double accuracyM,
    required bool isMock,
    Map<String, bool> clientSignals = const {},
    DateTime? capturedAt,
  }) async {
    final res = await _dio.post<Map<String, dynamic>>(
      path,
      data: {
        'lat': lat,
        'lng': lng,
        'accuracy_m': accuracyM,
        'captured_at': (capturedAt ?? DateTime.now()).toUtc().toIso8601String(),
        'is_mock': isMock,
        'provider': 'fused',
        if (clientSignals.isNotEmpty) 'client_signals': clientSignals,
      },
      options: Options(extra: {'auth': true, 'integrity': true}),
    );
    final data = res.data!['data'] as Map<String, dynamic>;
    return LocationCheckResult(
      ok: data['ok'] as bool,
      reason: data['reason'] as String?,
    );
  }
}
