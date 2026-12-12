import 'auth_models.dart';

abstract interface class AuthRepository {
  /// Sesi tersimpan di perangkat, atau null.
  Future<AuthSession?> restore();

  /// Mengirim OTP reset password ke WhatsApp. Mengembalikan detik tunggu sebelum boleh kirim ulang.
  Future<int> requestResetOtp(String phone);

  /// Mengirim OTP pendaftaran ke WhatsApp. Mengembalikan detik tunggu sebelum boleh kirim ulang.
  Future<int> requestRegisterOtp(String phone);

  /// Mendaftar akun penjual (SEL-AUTH-01 langkah akun); sesi langsung dibuat.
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

  /// Sesi aktif milik sendiri (perangkat ini ditandai `current`).
  Future<List<SessionItem>> listSessions();

  /// Mencabut sesi lain; sesi orang lain menghasilkan 404 (aturan IDOR).
  Future<void> revokeSession(String id);

  /// Selalu menghapus token lokal, walau pemanggilan API gagal.
  Future<void> logout();
}
