import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/network/error_mapper.dart';
import 'package:seller/core/storage/secure_storage.dart';
import 'package:seller/features/auth/domain/auth_models.dart';
import 'package:seller/features/auth/domain/auth_repository.dart';

class MemStore implements SecureStore {
  final m = <String, String>{};
  @override
  Future<String?> read(String key) async => m[key];
  @override
  Future<void> write(String key, String value) async => m[key] = value;
  @override
  Future<void> delete(String key) async => m.remove(key);
}

const sellerUser = AuthUser(
  id: '22222222-2222-2222-2222-222222222222',
  role: 'SELLER',
  fullName: 'Eko Uji',
  phoneE164: '+6281234567891',
  status: 'ACTIVE',
);

const sellerSession = AuthSession(
  accessToken: 'access-1',
  accessExpiresIn: 900,
  refreshToken: 'refresh-1',
  user: sellerUser,
);

SessionItem sessionItem(
  String id, {
  bool current = false,
  String platform = 'ANDROID',
}) => SessionItem(
  id: id,
  platform: platform,
  appPkg: 'com.daridanke.seller',
  appVersion: '1.0.0',
  firstSeenAt: DateTime.utc(2026, 12, 1, 8),
  lastSeenAt: DateTime.utc(2026, 12, 5, 9),
  current: current,
);

/// Repository palsu: mencatat panggilan dan bisa diatur untuk gagal atau meminta OTP.
class FakeAuthRepository implements AuthRepository {
  final calls = <String>[];
  Object? loginError;
  Object? resetError;
  Object? sessionsError;
  bool loginNeedsOtp = false;
  AuthSession? restored;
  Map<String, Object?> lastLogin = {};
  List<SessionItem> sessions = [
    sessionItem('s-current', current: true),
    sessionItem('s-other', platform: 'WEB'),
  ];

  @override
  Future<AuthSession?> restore() async => restored;

  @override
  Future<int> requestResetOtp(String phone) async {
    calls.add('requestResetOtp:$phone');
    return 60;
  }

  Object? registerError;

  @override
  Future<int> requestRegisterOtp(String phone) async {
    calls.add('requestRegisterOtp:$phone');
    return 30;
  }

  @override
  Future<AuthSession> register({
    required String phone,
    required String otpCode,
    required String fullName,
    required String password,
    required bool acceptTos,
  }) async {
    calls.add('register:$phone:$otpCode');
    if (registerError != null) throw registerError!;
    return sellerSession;
  }

  @override
  Future<LoginResult> login({
    required String phone,
    required String password,
    String? otpCode,
  }) async {
    calls.add('login:${otpCode ?? '-'}');
    lastLogin = {'phone': phone, 'password': password, 'otp': otpCode};
    if (loginError != null) throw loginError!;
    if (loginNeedsOtp && otpCode == null) return const LoginOtpRequired(60);
    return const LoginSignedIn(sellerSession);
  }

  @override
  Future<void> resetPassword({
    required String phone,
    required String otpCode,
    required String newPassword,
  }) async {
    calls.add('reset:$otpCode');
    if (resetError != null) throw resetError!;
  }

  @override
  Future<List<SessionItem>> listSessions() async {
    calls.add('listSessions');
    if (sessionsError != null) throw sessionsError!;
    return List.of(sessions);
  }

  @override
  Future<void> revokeSession(String id) async {
    calls.add('revoke:$id');
    sessions = sessions.where((s) => s.id != id).toList();
  }

  @override
  Future<void> logout() async => calls.add('logout');
}

ApiException apiError(int status, String code, String message) =>
    ApiException(status: status, code: code, message: message);

void expectNoCalls(FakeAuthRepository r) => expect(r.calls, isEmpty);
