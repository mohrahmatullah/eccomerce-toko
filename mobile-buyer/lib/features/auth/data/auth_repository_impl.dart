import 'dart:convert';

import 'package:dio/dio.dart';

import '../../../core/api/api_models.dart';
import '../../../core/network/error_mapper.dart';
import '../../../core/storage/secure_storage.dart';
import '../domain/auth_models.dart';
import '../domain/auth_repository.dart';

const _accessKey = 'ddk_access_token';
const _refreshKey = 'ddk_refresh_token';
const _userKey = 'ddk_user';

class AuthRepositoryImpl implements AuthRepository {
  AuthRepositoryImpl(this._dio, this._store);

  final Dio _dio;
  final SecureStore _store;

  Future<Response<Map<String, dynamic>>> _post(
    String path,
    Map<String, Object?> body, {
    String? bearer,
  }) async {
    try {
      return await _dio.post<Map<String, dynamic>>(
        '/auth/buyer$path',
        data: body,
        options: bearer == null
            ? null
            : Options(headers: {'Authorization': 'Bearer $bearer'}),
      );
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  Map<String, dynamic> _data(Response<Map<String, dynamic>> r) =>
      r.data!['data'] as Map<String, dynamic>;

  Future<AuthSession> _saveSession(Map<String, dynamic> data) async {
    final session = AuthSession.fromJson(data);
    await _store.write(_accessKey, session.accessToken);
    await _store.write(_refreshKey, session.refreshToken);
    await _store.write(_userKey, jsonEncode(session.user.toJson()));
    return session;
  }

  Future<void> _clear() async {
    for (final k in [_accessKey, _refreshKey, _userKey]) {
      await _store.delete(k);
    }
  }

  @override
  Future<AuthSession?> restore() async {
    final access = await _store.read(_accessKey);
    final refresh = await _store.read(_refreshKey);
    final user = await _store.read(_userKey);
    if (access == null || refresh == null || user == null) return null;
    return AuthSession(
      accessToken: access,
      accessExpiresIn: 0, // tidak disimpan; 401 memicu refresh
      refreshToken: refresh,
      user: AuthUser.fromJson(jsonDecode(user) as Map<String, dynamic>),
    );
  }

  @override
  Future<int> requestOtp(String phone, OtpPurpose purpose) async {
    final r = await _post('/otp/request', {
      'phone': phone,
      'purpose': purpose.wire,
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
  Future<void> logout() async {
    final access = await _store.read(_accessKey);
    try {
      if (access != null) await _post('/logout', const {}, bearer: access);
    } on ApiException {
      // Sesi lokal tetap dihapus; server mencabut refresh token saat kedaluwarsa.
    } finally {
      await _clear();
    }
  }
}
