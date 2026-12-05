import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/network/headers_interceptor.dart';
import 'package:seller/core/storage/secure_storage.dart';

class _MemStore implements SecureStore {
  final m = <String, String>{};
  @override
  Future<String?> read(String key) async => m[key];
  @override
  Future<void> write(String key, String value) async => m[key] = value;
  @override
  Future<void> delete(String key) async => m.remove(key);
}

void main() {
  test('deviceId dibuat sekali lalu stabil', () async {
    final s = _MemStore();
    final a = await deviceId(s);
    expect(await deviceId(s), a);
    expect(a, hasLength(36));
  });

  test('header klien terpasang pada setiap request', () async {
    final dio = Dio(BaseOptions(baseUrl: 'http://x.invalid'))
      ..interceptors.add(
        HeadersInterceptor(
          appId: 'com.daridanke.seller',
          appVersion: '1.2.3',
          deviceId: () async => 'dev-1',
        ),
      )
      ..httpClientAdapter = _CaptureAdapter();
    final res = await dio.get<void>('/ping');
    final h = res.requestOptions.headers;
    expect(h['X-App-Id'], 'com.daridanke.seller');
    expect(h['X-App-Version'], '1.2.3');
    expect(h['X-Device-Id'], 'dev-1');
  });
}

class _CaptureAdapter implements HttpClientAdapter {
  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<List<int>>? requestStream,
    Future<void>? cancelFuture,
  ) async => ResponseBody.fromString('', 200);
  @override
  void close({bool force = false}) {}
}
