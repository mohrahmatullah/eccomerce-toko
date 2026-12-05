import 'dart:convert';

import 'package:dio/dio.dart';

import 'play_integrity_service.dart';

/// Memasang `X-Integrity-Token` pada permintaan bertanda `extra['integrity'] == true` (SEC-12).
/// Nonce = sha256(user_id‖request_hash‖timestamp_ms); `dev` memakai token uji tetap.
class IntegrityInterceptor extends Interceptor {
  IntegrityInterceptor({required this.provider, required this.userId});

  final IntegrityTokenProvider provider;
  final Future<String> Function() userId;

  @override
  Future<void> onRequest(
    RequestOptions options,
    RequestInterceptorHandler handler,
  ) async {
    if (options.extra['integrity'] == true) {
      final ts = DateTime.now().millisecondsSinceEpoch;
      final body = options.data == null ? '' : jsonEncode(options.data);
      final nonce = integrityNonce(await userId(), requestHashOf(body), ts);
      final token = await provider.token(nonce: nonce);
      if (token != null) options.headers[kIntegrityHeader] = token;
    }
    handler.next(options);
  }
}
