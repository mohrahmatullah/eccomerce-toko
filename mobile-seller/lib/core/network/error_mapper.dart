import 'package:dio/dio.dart';

import 'error_messages.dart';

/// Galat API terstruktur (FRD §6.1): kode stabil + pesan id-ID dari server.
class ApiException implements Exception {
  const ApiException({
    required this.status,
    required this.code,
    required this.message,
    this.details = const [],
  });

  final int status;
  final String code;
  final String message;
  final List<({String field, String issue})> details;

  /// Tidak ada respons (offline, timeout, TLS).
  bool get isNetwork => status == 0;

  @override
  String toString() => 'ApiException($status $code: $message)';
}

const networkErrorMessage =
    'Tidak dapat terhubung ke server. Periksa koneksi Anda.';
const unknownErrorMessage = 'Terjadi kesalahan. Coba lagi.';

ApiException mapDioError(DioException e) {
  final res = e.response;
  if (res == null) {
    return const ApiException(
      status: 0,
      code: 'NETWORK_ERROR',
      message: networkErrorMessage,
    );
  }
  final data = res.data;
  final err = data is Map ? data['error'] : null;
  if (err is Map) {
    final details = <({String field, String issue})>[];
    final raw = err['details'];
    if (raw is List) {
      for (final d in raw) {
        if (d is Map) {
          details.add((field: '${d['field']}', issue: '${d['issue']}'));
        }
      }
    }
    final code = '${err['code'] ?? 'UNKNOWN'}';
    return ApiException(
      status: res.statusCode ?? 0,
      code: code,
      // Pesan server dipakai bila ada; tanpa itu tabel kode galat (DOD-07).
      message: err['message'] is String
          ? err['message'] as String
          : errorMessageFor(code),
      details: details,
    );
  }
  return ApiException(
    status: res.statusCode ?? 0,
    code: 'UNKNOWN',
    message: unknownErrorMessage,
  );
}
