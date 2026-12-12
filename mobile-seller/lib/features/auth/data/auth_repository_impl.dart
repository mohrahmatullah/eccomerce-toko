import 'dart:convert';

import 'package:dio/dio.dart';

import '../../../core/api/api_models.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/storage/secure_storage.dart';
import '../domain/auth_models.dart';
import '../domain/auth_repository.dart';

/// Opsi untuk permintaan terautentikasi: `AuthInterceptor` memasang Bearer dan merotasi token.
final _authed = Options(extra: {'auth': true});

class AuthRepositoryImpl implements AuthRepository {
  AuthRepositoryImpl(this._dio, this._store);

  final Dio _dio;
  final SecureStore _store;

  Future<Response<T>> _send<T>(Future<Response<T>> Function() call) async {
    try {
      return await call();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  Future<Response<Map<String, dynamic>>> _post(
    String path,
    Map<String, Object?> body, {
    Options? options,
  }) => _send(
    () => _dio.post<Map<String, dynamic>>(
      '/auth/seller$path',
      data: body,
      options: options,
    ),
  );

  Map<String, dynamic> _data(Response<Map<String, dynamic>> r) =>
      r.data!['data'] as Map<String, dynamic>;

  Future<AuthSession> _saveSession(Map<String, dynamic> data) async {
    final session = AuthSession.fromJson(data);
    await _store.write(accessTokenKey, session.accessToken);
    await _store.write(refreshTokenKey, session.refreshToken);
    await _store.write(userKey, jsonEncode(session.user.toJson()));
    return session;
  }

  @override
  Future<AuthSession?> restore() async {
    final access = await _store.read(accessTokenKey);
    final refresh = await _store.read(refreshTokenKey);
    final user = await _store.read(userKey);
    if (access == null || refresh == null || user == null) return null;
    return AuthSession(
      accessToken: access,
      accessExpiresIn: 0, // tidak disimpan; 401 memicu refresh
      refreshToken: refresh,
      user: AuthUser.fromJson(jsonDecode(user) as Map<String, dynamic>),
    );
  }

  @override
  Future<int> requestResetOtp(String phone) async {
    final r = await _post('/otp/request', {
      'phone': phone,
      'purpose': 'RESET_PASSWORD',
    });
    return OtpRequested.fromJson(_data(r)).resendAfterSec;
  }

  @override
  Future<int> requestRegisterOtp(String phone) async {
    final r = await _post('/otp/request', {
      'phone': phone,
      'purpose': 'REGISTER',
    });
    return OtpRequested.fromJson(_data(r)).resendAfterSec;
  }

  @override
  Future<AuthSession> register({
    required String phone,
    required String otpCode,
    required String fullName,
    required String password,
    required bool acceptTos,
  }) async {
    final r = await _post('/register', {
      'phone': phone,
      'otp_code': otpCode,
      'full_name': fullName,
      'password': password,
      'accept_tos': acceptTos,
    });
    return _saveSession(_data(r));
  }

  @override
  Future<LoginResult> login({
    required String phone,
    required String password,
    String? otpCode,
  }) async {
    final r = await _post('/login', {
      'phone': phone,
      'password': password,
      'otp_code': otpCode,
    });
    if (r.statusCode == 202) {
      return LoginOtpRequired(OtpChallenge.fromJson(_data(r)).resendAfterSec);
    }
    return LoginSignedIn(await _saveSession(_data(r)));
  }

  @override
  Future<void> resetPassword({
    required String phone,
    required String otpCode,
    required String newPassword,
  }) async {
    await _post('/password/reset', {
      'phone': phone,
      'otp_code': otpCode,
      'new_password': newPassword,
    });
  }

  @override
  Future<List<SessionItem>> listSessions() async {
    final r = await _send(
      () => _dio.get<Map<String, dynamic>>('/me/sessions', options: _authed),
    );
    return (r.data!['data'] as List)
        .map((e) => SessionItem.fromJson(e as Map<String, dynamic>))
        .toList();
  }

  @override
  Future<void> revokeSession(String id) async {
    await _send(
      () => _dio.delete<void>(
        '/me/sessions/${Uri.encodeComponent(id)}',
        options: _authed,
      ),
    );
  }

  @override
  Future<void> logout() async {
    try {
      await _post('/logout', const {}, options: _authed);
    } on ApiException {
      // Sesi lokal tetap dihapus; server mencabut refresh token saat kedaluwarsa.
    } finally {
      for (final k in [accessTokenKey, refreshTokenKey, userKey]) {
        await _store.delete(k);
      }
    }
  }
}
