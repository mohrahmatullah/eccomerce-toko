import 'package:dio/dio.dart';

import '../config/env.dart';
import 'headers_interceptor.dart';

/// Dio untuk API. Interceptor auth (rotasi refresh) ditambahkan oleh fitur auth (8m).
Dio buildDio({
  required String baseUrl,
  required Future<String> Function() deviceId,
}) {
  final dio = Dio(
    BaseOptions(
      baseUrl: baseUrl,
      connectTimeout: const Duration(seconds: 10),
      receiveTimeout: const Duration(seconds: 20),
      contentType: Headers.jsonContentType,
    ),
  );
  dio.interceptors.add(
    HeadersInterceptor(
      appId: Env.appId,
      appVersion: Env.appVersion,
      deviceId: deviceId,
    ),
  );
  return dio;
}
