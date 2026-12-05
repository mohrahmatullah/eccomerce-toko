import 'package:dio/dio.dart';

import '../config/env.dart';
import '../storage/secure_storage.dart';
import 'auth_interceptor.dart';
import 'headers_interceptor.dart';

/// Dio untuk API: header klien, lalu Bearer + rotasi refresh untuk permintaan bertanda `auth`.
Dio buildDio({
  required String baseUrl,
  required SecureStore store,
  required String refreshPath,
  required void Function() onSessionExpired,
}) {
  final base = BaseOptions(
    baseUrl: baseUrl,
    connectTimeout: const Duration(seconds: 10),
    receiveTimeout: const Duration(seconds: 20),
    contentType: Headers.jsonContentType,
  );
  final headers = HeadersInterceptor(
    appId: Env.appId,
    appVersion: Env.appVersion,
    deviceId: () => deviceId(store),
  );
  final refreshDio = Dio(base)..interceptors.add(headers);
  final dio = Dio(base)..interceptors.add(headers);
  dio.interceptors.add(
    AuthInterceptor(
      store: store,
      dio: dio,
      refreshDio: refreshDio,
      refreshPath: refreshPath,
      onSessionExpired: onSessionExpired,
    ),
  );
  return dio;
}
