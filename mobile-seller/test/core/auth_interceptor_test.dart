import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/network/auth_interceptor.dart';

import '../support/auth_fakes.dart';

ResponseBody json(int status, Object body) => ResponseBody.fromString(
  jsonEncode(body),
  status,
  headers: {
    Headers.contentTypeHeader: [Headers.jsonContentType],
  },
);

Map<String, dynamic> sessionBody(String access, String refresh) => {
  'data': {
    'access_token': access,
    'access_expires_in': 900,
    'refresh_token': refresh,
    'user': {
      'id': 'u',
      'role': 'SELLER',
      'full_name': 'E',
      'phone_e164': '+62812',
      'status': 'ACTIVE',
    },
  },
};

class Server implements HttpClientAdapter {
  Server(this.onRequest);
  final ResponseBody Function(RequestOptions o) onRequest;
  final log = <String>[];

  @override
  Future<ResponseBody> fetch(
    RequestOptions o,
    Stream<List<int>>? s,
    Future<void>? c,
  ) async {
    log.add('${o.method} ${o.path} ${o.headers['Authorization'] ?? '-'}');
    await Future<void>.delayed(const Duration(milliseconds: 5));
    return onRequest(o);
  }

  @override
  void close({bool force = false}) {}
}

({Dio dio, Server server, MemStore store, List<int> expired}) setup(
  ResponseBody Function(RequestOptions) handler,
) {
  final server = Server(handler);
  final store = MemStore()
    ..m['ddk_access_token'] = 'a-1'
    ..m['ddk_refresh_token'] = 'r-1';
  final expired = <int>[];
  final base = BaseOptions(baseUrl: 'http://api.invalid');
  final refreshDio = Dio(base)..httpClientAdapter = server;
  final dio = Dio(base)..httpClientAdapter = server;
  dio.interceptors.add(
    AuthInterceptor(
      store: store,
      dio: dio,
      refreshDio: refreshDio,
      refreshPath: '/auth/seller/refresh',
      onSessionExpired: () => expired.add(1),
    ),
  );
  return (dio: dio, server: server, store: store, expired: expired);
}

Options auth() => Options(extra: {'auth': true});

void main() {
  test('permintaan bertanda auth membawa Bearer; tanpa tanda tidak', () async {
    final t = setup((_) => json(200, {'data': {}}));
    await t.dio.get<void>('/me', options: auth());
    await t.dio.get<void>('/public/config');
    expect(t.server.log, ['GET /me Bearer a-1', 'GET /public/config -']);
  });

  test('401 memicu refresh sekali, menyimpan token baru, lalu mengulang permintaan', () async {
    final t = setup((o) {
      if (o.path == '/auth/seller/refresh') {
        return json(200, sessionBody('a-2', 'r-2'));
      }
      return o.headers['Authorization'] == 'Bearer a-2'
          ? json(200, {
              'data': {'ok': true},
            })
          : json(401, {
              'error': {'code': 'UNAUTHENTICATED', 'message': 'x'},
            });
    });
    final r = await t.dio.get<Map<String, dynamic>>(
      '/me/sessions',
      options: auth(),
    );
    expect(r.data!['data'], {'ok': true});
    expect(t.server.log, [
      'GET /me/sessions Bearer a-1',
      'POST /auth/seller/refresh -',
      'GET /me/sessions Bearer a-2',
    ]);
    expect(t.store.m['ddk_access_token'], 'a-2');
    expect(t.store.m['ddk_refresh_token'], 'r-2');
    expect(t.expired, isEmpty);
  });

  test('refresh gagal: token dihapus, sesi dinyatakan habis, galat asli diteruskan', () async {
    final t = setup(
      (o) => json(401, {
        'error': {
          'code': o.path.contains('refresh')
              ? 'TOKEN_REUSE_DETECTED'
              : 'UNAUTHENTICATED',
          'message': 'x',
        },
      }),
    );
    await expectLater(
      t.dio.get<void>('/me/sessions', options: auth()),
      throwsA(isA<DioException>()),
    );
    expect(t.store.m, isEmpty);
    expect(t.expired, [1]);
  });

  test(
    'dua permintaan 401 bersamaan hanya satu kali refresh (single-flight)',
    () async {
      final t = setup((o) {
        if (o.path == '/auth/seller/refresh') {
          return json(200, sessionBody('a-2', 'r-2'));
        }
        return o.headers['Authorization'] == 'Bearer a-2'
            ? json(200, {'data': {}})
            : json(401, {
                'error': {'code': 'UNAUTHENTICATED', 'message': 'x'},
              });
      });
      await Future.wait([
        t.dio.get<void>('/me/sessions', options: auth()),
        t.dio.get<void>('/me', options: auth()),
      ]);
      expect(
        t.server.log.where((l) => l.contains('/auth/seller/refresh')).length,
        1,
      );
    },
  );

  test(
    'tidak mengulang tanpa akhir: 401 setelah refresh berhasil diteruskan',
    () async {
      final t = setup((o) {
        if (o.path == '/auth/seller/refresh') {
          return json(200, sessionBody('a-2', 'r-2'));
        }
        return json(401, {
          'error': {'code': 'UNAUTHENTICATED', 'message': 'x'},
        });
      });
      await expectLater(
        t.dio.get<void>('/me', options: auth()),
        throwsA(isA<DioException>()),
      );
      expect(
        t.server.log.length,
        3,
        reason: 'permintaan, refresh, satu ulangan',
      );
    },
  );

  test(
    'tanpa token tersimpan permintaan auth gagal 401 tanpa mencoba refresh',
    () async {
      final t = setup(
        (_) => json(401, {
          'error': {'code': 'UNAUTHENTICATED', 'message': 'x'},
        }),
      );
      t.store.m.clear();
      await expectLater(
        t.dio.get<void>('/me', options: auth()),
        throwsA(isA<DioException>()),
      );
      expect(t.server.log, ['GET /me -']);
    },
  );
}
