import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/integrity/integrity_interceptor.dart';
import 'package:seller/core/integrity/play_integrity_service.dart';
import 'package:seller/core/location/location_check_api.dart';

class _Capture extends Interceptor {
  RequestOptions? seen;
  @override
  void onRequest(RequestOptions o, RequestInterceptorHandler h) {
    seen = o;
    h.resolve(
      Response(
        requestOptions: o,
        data: {
          'data': {'ok': false, 'reason': 'ACCURACY_LOW'},
        },
      ),
    );
  }
}

void main() {
  test(
    'C01: token uji dikirim hanya pada permintaan bertanda integrity',
    () async {
      final cap = _Capture();
      final dio = Dio()
        ..interceptors.add(
          IntegrityInterceptor(
            provider: const StubIntegrityTokenProvider(),
            userId: () async => 'u1',
          ),
        )
        ..interceptors.add(cap);
      await dio.get<void>('/x');
      expect(cap.seen!.headers.containsKey(kIntegrityHeader), isFalse);
      await dio.get<void>('/y', options: Options(extra: {'integrity': true}));
      expect(cap.seen!.headers[kIntegrityHeader], 'STUB-OK');
    },
  );

  test('check() membaca ok dan reason serta menandai auth+integrity', () async {
    final cap = _Capture();
    final dio = Dio()
      ..interceptors.add(
        IntegrityInterceptor(
          provider: const StubIntegrityTokenProvider(),
          userId: () async => 'u1',
        ),
      )
      ..interceptors.add(cap);
    final r = await LocationCheckApi(dio).check(
      lat: -6.2,
      lng: 106.8,
      accuracyM: 150,
      isMock: false,
      clientSignals: const {'emulator': true},
    );
    expect((r.ok, r.reason), (false, 'ACCURACY_LOW'));
    expect(cap.seen!.path, '/buyer/location/check');
    expect(cap.seen!.extra['auth'], true);
    final body = cap.seen!.data as Map<String, dynamic>;
    expect(body['is_mock'], false);
    expect(body['client_signals'], {'emulator': true});
    expect(cap.seen!.headers[kIntegrityHeader], 'STUB-OK');
  });
}
