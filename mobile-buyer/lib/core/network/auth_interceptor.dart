import 'dart:async';

import 'package:dio/dio.dart';

import '../storage/secure_storage.dart';

/// Pasang Bearer pada permintaan bertanda `extra['auth'] == true`; bila 401, rotasi refresh token
/// (satu kali, dibagi antar permintaan paralel) lalu ulangi permintaan sekali.
/// Refresh gagal (termasuk `TOKEN_REUSE_DETECTED`): token lokal dihapus dan sesi dinyatakan habis.
class AuthInterceptor extends Interceptor {
  AuthInterceptor({
    required this.store,
    required this.dio,
    required this.refreshDio,
    required this.refreshPath,
    required this.onSessionExpired,
  });

  final SecureStore store;

  /// Dio utama, untuk mengulang permintaan.
  final Dio dio;

  /// Dio tanpa interceptor ini, untuk pemanggilan refresh (hindari rekursi).
  final Dio refreshDio;
  final String refreshPath;
  final void Function() onSessionExpired;

  Future<bool>? _refreshing;

  @override
  Future<void> onRequest(
    RequestOptions options,
    RequestInterceptorHandler handler,
  ) async {
    if (options.extra['auth'] == true) {
      final token = await store.read(accessTokenKey);
      if (token != null) options.headers['Authorization'] = 'Bearer $token';
    }
    handler.next(options);
  }

  @override
  Future<void> onError(
    DioException err,
    ErrorInterceptorHandler handler,
  ) async {
    final o = err.requestOptions;
    if (err.response?.statusCode != 401 ||
        o.extra['auth'] != true ||
        o.extra['retried'] == true) {
      return handler.next(err);
    }
    final ok = await (_refreshing ??= _refresh().whenComplete(
      () => _refreshing = null,
    ));
    if (!ok) return handler.next(err);
    try {
      o.extra['retried'] = true;
      handler.resolve(await dio.fetch<dynamic>(o));
    } on DioException catch (e) {
      handler.next(e);
    }
  }

  Future<bool> _refresh() async {
    final refresh = await store.read(refreshTokenKey);
    if (refresh != null) {
      try {
        final r = await refreshDio.post<Map<String, dynamic>>(
          refreshPath,
          data: {'refresh_token': refresh},
        );
        final data = r.data!['data'] as Map<String, dynamic>;
        await store.write(accessTokenKey, data['access_token'] as String);
        await store.write(refreshTokenKey, data['refresh_token'] as String);
        return true;
      } on DioException {
        // jatuh ke penghapusan sesi di bawah
      }
    }
    for (final k in [accessTokenKey, refreshTokenKey, userKey]) {
      await store.delete(k);
    }
    onSessionExpired();
    return false;
  }
}
