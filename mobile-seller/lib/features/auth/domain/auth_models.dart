class AuthUser {
  const AuthUser({
    required this.id,
    required this.role,
    required this.fullName,
    required this.phoneE164,
    required this.status,
  });

  factory AuthUser.fromJson(Map<String, dynamic> j) => AuthUser(
    id: j['id'] as String,
    role: j['role'] as String,
    fullName: j['full_name'] as String,
    phoneE164: j['phone_e164'] as String,
    status: j['status'] as String,
  );

  final String id;
  final String role;
  final String fullName;
  final String phoneE164;
  final String status;

  Map<String, dynamic> toJson() => {
    'id': id,
    'role': role,
    'full_name': fullName,
    'phone_e164': phoneE164,
    'status': status,
  };
}

class AuthSession {
  const AuthSession({
    required this.accessToken,
    required this.refreshToken,
    required this.user,
  });

  factory AuthSession.fromJson(Map<String, dynamic> j) => AuthSession(
    accessToken: j['access_token'] as String,
    refreshToken: j['refresh_token'] as String,
    user: AuthUser.fromJson(j['user'] as Map<String, dynamic>),
  );

  final String accessToken;
  final String refreshToken;
  final AuthUser user;
}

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

/// Sesi perangkat milik pengguna (`GET /me/sessions`).
class SessionItem {
  const SessionItem({
    required this.id,
    required this.platform,
    required this.appPkg,
    required this.firstSeenAt,
    required this.lastSeenAt,
    required this.current,
    this.appVersion,
  });

  factory SessionItem.fromJson(Map<String, dynamic> j) => SessionItem(
    id: j['id'] as String,
    platform: j['platform'] as String,
    appPkg: j['app_pkg'] as String,
    appVersion: j['app_version'] as String?,
    firstSeenAt: DateTime.parse(j['first_seen_at'] as String).toUtc(),
    lastSeenAt: DateTime.parse(j['last_seen_at'] as String).toUtc(),
    current: j['current'] as bool,
  );

  final String id;
  final String platform;
  final String appPkg;
  final String? appVersion;
  final DateTime firstSeenAt;
  final DateTime lastSeenAt;
  final bool current;
}
