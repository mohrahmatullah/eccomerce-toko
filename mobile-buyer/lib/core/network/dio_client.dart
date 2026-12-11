import 'package:dio/dio.dart';

import '../config/env.dart';
import '../storage/secure_storage.dart';
import 'auth_interceptor.dart';
import 'cert_pinning.dart';
import 'headers_interceptor.dart';
import 'insecure_connection.dart';

/// Dio untuk API: header klien, lalu Bearer + rotasi refresh untuk permintaan bertanda `auth`.
Dio buildDio({
  required String baseUrl,
  required SecureStore store,
  required String refreshPath,
  required void Function() onSessionExpired,
  CertPinning? pinning,
  void Function()? onInsecure,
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
  if (pinning != null) {
    applyCertPinning(refreshDio, pinning);
    applyCertPinning(dio, pinning);
  }
  if (onInsecure != null) {
    refreshDio.interceptors.add(InsecureConnectionInterceptor(onInsecure));
    dio.interceptors.add(InsecureConnectionInterceptor(onInsecure));
  }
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
