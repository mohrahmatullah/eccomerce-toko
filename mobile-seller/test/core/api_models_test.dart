import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/api/api_models.dart';

// Kontrak: bentuk JSON mengikuti openapi/openapi.json (dibangkitkan, bukan ditulis tangan).
void main() {
  test('AuthSession mem-parse seluruh bidang kontrak dan round-trip', () {
    final json = {
      'access_token': 'a',
      'access_expires_in': 900,
      'refresh_token': 'r',
      'user': {
        'id': '11111111-1111-1111-1111-111111111111',
        'role': 'BUYER',
        'full_name': 'Budi',
        'phone_e164': '+6281',
        'status': 'ACTIVE',
      },
    };
    final s = AuthSession.fromJson(json);
    expect(s.accessExpiresIn, 900);
    expect(s.user.fullName, 'Budi');
    expect(s.toJson(), json);
  });

  test('SessionItem: app_version null diterima, tanggal di-parse UTC', () {
    final s = SessionItem.fromJson({
      'id': 'x',
      'platform': 'android',
      'app_pkg': 'p',
      'app_version': null,
      'first_seen_at': '2026-12-01T08:00:00Z',
      'last_seen_at': '2026-12-02T08:00:00Z',
      'current': true,
    });
    expect(s.appVersion, isNull);
    expect(s.firstSeenAt, DateTime.utc(2026, 12, 1, 8));
  });

  test('OtpChallenge dan OtpRequested', () {
    expect(
      OtpChallenge.fromJson({
        'otp_required': true,
        'expires_in_sec': 300,
        'resend_after_sec': 60,
      }).resendAfterSec,
      60,
    );
    expect(
      OtpRequested.fromJson({'expires_in_sec': 300, 'resend_after_sec': 60})
          .expiresInSec,
      300,
    );
  });

  test('ApiErrorBody dengan details opsional', () {
    final e = ApiErrorBody.fromJson({
      'code': 'VALIDATION_ERROR',
      'message': 'm',
      'details': [
        {'field': 'phone', 'issue': 'invalid'},
      ],
    });
    expect(e.details.single.field, 'phone');
    expect(
      ApiErrorBody.fromJson({'code': 'X', 'message': 'm'}).details,
      isEmpty,
    );
  });
}
