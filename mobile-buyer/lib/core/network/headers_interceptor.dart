import 'package:dio/dio.dart';

/// Header klien FRD §6.1. Hanya defense in depth; audience sebenarnya diperiksa dari token di server.
class HeadersInterceptor extends Interceptor {
  HeadersInterceptor({
    required this.appId,
    required this.appVersion,
    required this.deviceId,
  });

  final String appId;
  final String appVersion;
  final Future<String> Function() deviceId;

  @override
  Future<void> onRequest(
    RequestOptions options,
    RequestInterceptorHandler handler,
  ) async {
    options.headers['X-App-Id'] = appId;
    options.headers['X-App-Version'] = appVersion;
    options.headers['X-Device-Id'] = await deviceId();
    handler.next(options);
  }
}
