import 'dart:convert';

import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/features/auth/data/auth_repository_impl.dart';
import 'package:buyer/features/auth/domain/auth_models.dart';
import 'package:buyer/features/auth/domain/auth_repository.dart';
import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';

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
      'role': 'BUYER',
      'full_name': 'Budi Uji',
      'phone_e164': '+6281234567890',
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
  test('login 200 menyimpan token dan mengembalikan sesi', () async {
    final (repo, adapter, store) = build((_) => json(200, sessionJson));
    final r = await repo.login(phone: '0812', password: 'pw');
    expect(r, isA<LoginSignedIn>());
    expect((r as LoginSignedIn).session.user.fullName, 'Budi Uji');
    expect(adapter.requests.single.path, '/auth/buyer/login');
    expect(adapter.requests.single.data, {
      'phone': '0812',
      'password': 'pw',
      'otp_code': null,
    });
    expect(store.m['ddk_refresh_token'], 'r-1');
    expect(store.m['ddk_access_token'], 'a-1');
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
    expect(r, isA<LoginOtpRequired>());
    expect((r as LoginOtpRequired).resendAfterSec, 60);
    expect(store.m, isEmpty);
  });

  test('galat API menjadi ApiException dengan kode dan pesan server', () async {
    final (repo, _, _) = build(
      (_) => json(403, {
        'error': {
          'code': 'ROLE_MISMATCH',
          'message': 'Akun ini bukan akun pembeli.',
        },
        'meta': {'request_id': 'r'},
      }),
    );
    expect(
      repo.login(phone: '0812', password: 'pw'),
      throwsA(
        isA<ApiException>().having((e) => e.code, 'code', 'ROLE_MISMATCH'),
      ),
    );
  });

  test('register mengirim body snake_case dan menyimpan sesi', () async {
    final (repo, adapter, store) = build((_) => json(201, sessionJson));
    await repo.register(
      phone: '0812',
      otpCode: '123456',
      fullName: 'Budi Uji',
      password: 'Uji-Pass-2026!',
      acceptTos: true,
    );
    expect(adapter.requests.single.path, '/auth/buyer/register');
    expect(adapter.requests.single.data, {
      'phone': '0812',
      'otp_code': '123456',
      'full_name': 'Budi Uji',
      'password': 'Uji-Pass-2026!',
      'accept_tos': true,
    });
    expect(store.m['ddk_refresh_token'], 'r-1');
  });

  test(
    'requestOtp mengirim tujuan dan mengembalikan cooldown kirim ulang',
    () async {
      final (repo, adapter, _) = build(
        (_) => json(200, {
          'data': {'expires_in_sec': 300, 'resend_after_sec': 45},
          'meta': {'request_id': 'r'},
        }),
      );
      expect(await repo.requestOtp('0812', OtpPurpose.resetPassword), 45);
      expect(adapter.requests.single.path, '/auth/buyer/otp/request');
      expect(adapter.requests.single.data, {
        'phone': '0812',
        'purpose': 'RESET_PASSWORD',
      });
    },
  );

  test('resetPassword memanggil endpoint reset', () async {
    final (repo, adapter, _) = build((_) => ResponseBody.fromString('', 204));
    await repo.resetPassword(
      phone: '0812',
      otpCode: '123456',
      newPassword: 'Password-Baru-2026!',
    );
    expect(adapter.requests.single.path, '/auth/buyer/password/reset');
    expect(adapter.requests.single.data, {
      'phone': '0812',
      'otp_code': '123456',
      'new_password': 'Password-Baru-2026!',
    });
  });

  test('logout menghapus token lokal walau API gagal', () async {
    final (repo, adapter, store) = build(
      (o) =>
          o.path.endsWith('/logout') ? json(500, {}) : json(200, sessionJson),
    );
    await repo.login(phone: '0812', password: 'pw');
    await repo.logout();
    expect(store.m, isEmpty);
    expect(
      adapter.requests.last.extra['auth'],
      true,
    ); // Bearer dipasang AuthInterceptor
  });

  test('restore membaca sesi tersimpan, null bila kosong', () async {
    final (repo, _, _) = build((_) => json(200, sessionJson));
    expect(await repo.restore(), isNull);
    await repo.login(phone: '0812', password: 'pw');
    final s = await repo.restore();
    expect(s?.refreshToken, 'r-1');
    expect(s?.user.id, 'u-1');
  });
}
