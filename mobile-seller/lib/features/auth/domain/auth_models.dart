export '../../../core/api/api_models.dart'
    show AuthSession, AuthUser, SessionItem;
import '../../../core/api/api_models.dart';

/// Hasil login: sesi baru, atau OTP perangkat baru dikirim (HTTP 202).
sealed class LoginResult {
  const LoginResult();
}

final class LoginSignedIn extends LoginResult {
  const LoginSignedIn(this.session);
  final AuthSession session;
}

final class LoginOtpRequired extends LoginResult {
  const LoginOtpRequired(this.resendAfterSec);
  final int resendAfterSec;
}
