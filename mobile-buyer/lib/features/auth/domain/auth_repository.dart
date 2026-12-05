import 'auth_models.dart';

enum OtpPurpose {
  register('REGISTER'),
  resetPassword('RESET_PASSWORD');

  const OtpPurpose(this.wire);
  final String wire;
}

abstract interface class AuthRepository {
  /// Sesi tersimpan di perangkat, atau null.
  Future<AuthSession?> restore();

  /// Mengirim OTP WhatsApp. Mengembalikan detik tunggu sebelum boleh kirim ulang.
  Future<int> requestOtp(String phone, OtpPurpose purpose);

  Future<AuthSession> register({
    required String phone,
    required String otpCode,
    required String fullName,
    required String password,
    required bool acceptTos,
  });

  Future<LoginResult> login({
    required String phone,
    required String password,
    String? otpCode,
  });

  Future<void> resetPassword({
    required String phone,
    required String otpCode,
    required String newPassword,
  });

  /// Selalu menghapus token lokal, walau pemanggilan API gagal.
  Future<void> logout();
}
