import 'package:buyer/core/network/error_mapper.dart';
import 'package:buyer/core/storage/secure_storage.dart';
import 'package:buyer/features/auth/domain/auth_models.dart';
import 'package:buyer/features/auth/domain/auth_repository.dart';

class MemStore implements SecureStore {
  final m = <String, String>{};
  @override
  Future<String?> read(String key) async => m[key];
  @override
  Future<void> write(String key, String value) async => m[key] = value;
  @override
  Future<void> delete(String key) async => m.remove(key);
}

const buyerUser = AuthUser(
  id: '11111111-1111-1111-1111-111111111111',
  role: 'BUYER',
  fullName: 'Budi Uji',
  phoneE164: '+6281234567890',
  status: 'ACTIVE',
);

const buyerSession = AuthSession(
  accessToken: 'access-1',
  accessExpiresIn: 900,
  refreshToken: 'refresh-1',
  user: buyerUser,
);

/// Repository palsu: mencatat panggilan, dan bisa diatur untuk gagal atau meminta OTP.
class FakeAuthRepository implements AuthRepository {
  final calls = <String>[];
  Object? loginError;
  Object? registerError;
  Object? resetError;
  bool loginNeedsOtp = false;
  AuthSession? restored;
  Map<String, Object?> lastRegister = {};
  Map<String, Object?> lastLogin = {};

  @override
  Future<AuthSession?> restore() async => restored;

  @override
  Future<int> requestOtp(String phone, OtpPurpose purpose) async {
    calls.add('requestOtp:${purpose.name}:$phone');
    return 60;
  }

  @override
  Future<AuthSession> register({
    required String phone,
    required String otpCode,
    required String fullName,
    required String password,
    required bool acceptTos,
  }) async {
    calls.add('register');
    lastRegister = {
      'phone': phone,
      'otp': otpCode,
      'name': fullName,
      'password': password,
      'tos': acceptTos,
    };
    if (registerError != null) throw registerError!;
    return buyerSession;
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
    return const LoginSignedIn(buyerSession);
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
  Future<void> logout() async => calls.add('logout');
}

ApiException apiError(int status, String code, String message) =>
    ApiException(status: status, code: code, message: message);
