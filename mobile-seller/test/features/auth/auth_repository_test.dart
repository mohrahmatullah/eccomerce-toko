import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/network/error_mapper.dart';
import 'package:seller/features/auth/data/auth_repository_impl.dart';
import 'package:seller/features/auth/domain/auth_models.dart';

import '../../support/auth_fakes.dart';

typedef Handler = ResponseBody Function(RequestOptions o);

class FakeAdapter implements HttpClientAdapter {
  FakeAdapter(this.handler);
  final Handler handler;
  final requests = <RequestOptions>[];

  @override
  Future<ResponseBody> fetch(
    RequestOptions o,
    Stream<List<int>>? s,
    Future<void>? c,
  ) async {
    requests.add(o);
    return handler(o);
  }

  @override
  void close({bool force = false}) {}
}

ResponseBody json(int status, Object body) => ResponseBody.fromString(
  jsonEncode(body),
  status,
  headers: {
    Headers.contentTypeHeader: [Headers.jsonContentType],
  },
);

const sessionJson = {
  'data': {
    'access_token': 'a-1',
    'access_expires_in': 900,
    'refresh_token': 'r-1',
    'user': {
      'id': 'u-1',
      'role': 'SELLER',
      'full_name': 'Eko Uji',
      'phone_e164': '+6281234567891',
      'status': 'ACTIVE',
    },
  },
  'meta': {'request_id': 'r'},
};

(AuthRepositoryImpl, FakeAdapter, MemStore) build(Handler h) {
  final adapter = FakeAdapter(h);
  final dio = Dio(BaseOptions(baseUrl: 'http://api.invalid/api/v1'))
    ..httpClientAdapter = adapter;
  final store = MemStore();
  return (AuthRepositoryImpl(dio, store), adapter, store);
}

void main() {
  test(
    'daftar penjual: OTP REGISTER lalu /auth/seller/register menyimpan token',
    () async {
      final (repo, adapter, store) = build((o) {
        if (o.path == '/auth/seller/otp/request') {
          return json(200, {
            'data': {'expires_in_sec': 300, 'resend_after_sec': 45},
            'meta': {'request_id': 'r'},
          });
        }
        return json(201, sessionJson);
      });
      expect(await repo.requestRegisterOtp('0812'), 45);
      expect(adapter.requests.first.data, {
        'phone': '0812',
        'purpose': 'REGISTER',
      });
      final session = await repo.register(
        phone: '0812',
        otpCode: '123456',
        fullName: 'Eko Uji',
        password: 'Uji-Pass-2026!',
        acceptTos: true,
      );
      expect(session.user.role, 'SELLER');
      expect(adapter.requests.last.path, '/auth/seller/register');
      expect(adapter.requests.last.data, {
        'phone': '0812',
        'otp_code': '123456',
        'full_name': 'Eko Uji',
        'password': 'Uji-Pass-2026!',
        'accept_tos': true,
      });
      expect(store.m.values, contains('a-1'));
    },
  );

  test('login 200 memakai /auth/seller/login dan menyimpan token', () async {
    final (repo, adapter, store) = build((_) => json(200, sessionJson));
    final r = await repo.login(phone: '0812', password: 'pw');
    expect((r as LoginSignedIn).session.user.role, 'SELLER');
    expect(adapter.requests.single.path, '/auth/seller/login');
    expect(adapter.requests.single.data, {
      'phone': '0812',
      'password': 'pw',
      'otp_code': null,
    });
    expect(store.m['ddk_refresh_token'], 'r-1');
  });

  test('login 202 berarti OTP perangkat baru, tanpa token tersimpan', () async {
    final (repo, _, store) = build(
      (_) => json(202, {
        'data': {
          'otp_required': true,
          'expires_in_sec': 300,
          'resend_after_sec': 60,
        },
        'meta': {'request_id': 'r'},
      }),
    );
    final r = await repo.login(phone: '0812', password: 'pw');
    expect((r as LoginOtpRequired).resendAfterSec, 60);
    expect(store.m, isEmpty);
  });

  test('ROLE_MISMATCH menjadi ApiException dengan pesan server', () async {
    final (repo, _, _) = build(
      (_) => json(403, {
        'error': {
          'code': 'ROLE_MISMATCH',
          'message': 'Akun ini bukan akun penjual.',
        },
        'meta': {'request_id': 'r'},
      }),
    );
    expect(
      repo.login(phone: '0812', password: 'pw'),
      throwsA(
        isA<ApiException>().having(
          (e) => e.message,
          'message',
          'Akun ini bukan akun penjual.',
        ),
      ),
    );
  });

  test(
    'requestResetOtp mengirim tujuan RESET_PASSWORD dan mengembalikan cooldown',
    () async {
      final (repo, adapter, _) = build(
        (_) => json(200, {
          'data': {'expires_in_sec': 300, 'resend_after_sec': 45},
          'meta': {'request_id': 'r'},
        }),
      );
      expect(await repo.requestResetOtp('0812'), 45);
      expect(adapter.requests.single.path, '/auth/seller/otp/request');
      expect(adapter.requests.single.data, {
        'phone': '0812',
        'purpose': 'RESET_PASSWORD',
      });
    },
  );

  test('resetPassword memanggil /auth/seller/password/reset', () async {
    final (repo, adapter, _) = build((_) => ResponseBody.fromString('', 204));
    await repo.resetPassword(
      phone: '0812',
      otpCode: '123456',
      newPassword: 'Password-Baru-2026!',
    );
    expect(adapter.requests.single.path, '/auth/seller/password/reset');
    expect(adapter.requests.single.data, {
      'phone': '0812',
      'otp_code': '123456',
      'new_password': 'Password-Baru-2026!',
    });
  });

  test(
    'listSessions menandai pemanggilan terautentikasi dan memetakan field',
    () async {
      final (repo, adapter, _) = build(
        (_) => json(200, {
          'data': [
            {
              'id': 's-1',
              'platform': 'ANDROID',
              'app_pkg': 'com.daridanke.seller',
              'app_version': '1.0.0',
              'first_seen_at': '2026-12-01T08:00:00Z',
              'last_seen_at': '2026-12-05T09:00:00Z',
              'current': true,
            },
            {
              'id': 's-2',
              'platform': 'WEB',
              'app_pkg': 'web-seller',
              'app_version': null,
              'first_seen_at': '2026-12-02T08:00:00Z',
              'last_seen_at': '2026-12-04T09:00:00Z',
              'current': false,
            },
          ],
          'meta': {'request_id': 'r', 'next_cursor': null},
        }),
      );
      final list = await repo.listSessions();
      expect(adapter.requests.single.path, '/me/sessions');
      expect(adapter.requests.single.extra['auth'], true);
      expect(list.map((s) => s.id), ['s-1', 's-2']);
      expect(list.first.current, isTrue);
      expect(list.last.appVersion, isNull);
      expect(list.first.lastSeenAt, DateTime.utc(2026, 12, 5, 9));
    },
  );

  test(
    'revokeSession memakai DELETE /me/sessions/{id} terautentikasi',
    () async {
      final (repo, adapter, _) = build((_) => ResponseBody.fromString('', 204));
      await repo.revokeSession('s-2');
      expect(adapter.requests.single.method, 'DELETE');
      expect(adapter.requests.single.path, '/me/sessions/s-2');
      expect(adapter.requests.single.extra['auth'], true);
    },
  );

  test('logout menghapus token lokal walau API gagal', () async {
    final (repo, adapter, store) = build(
      (o) =>
          o.path.endsWith('/logout') ? json(500, {}) : json(200, sessionJson),
    );
    await repo.login(phone: '0812', password: 'pw');
    await repo.logout();
    expect(store.m, isEmpty);
    expect(adapter.requests.last.path, '/auth/seller/logout');
    expect(adapter.requests.last.extra['auth'], true);
  });

  test('restore membaca sesi tersimpan, null bila kosong', () async {
    final (repo, _, _) = build((_) => json(200, sessionJson));
    expect(await repo.restore(), isNull);
    await repo.login(phone: '0812', password: 'pw');
    expect((await repo.restore())?.user.id, 'u-1');
  });
}
