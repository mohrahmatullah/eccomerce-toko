import 'dart:convert';

import 'package:crypto/crypto.dart';

/// Nonce Play Integrity: `sha256(user_id‖request_hash‖timestamp_ms)` hex (SEC-12), sama dengan server.
String integrityNonce(String userId, String requestHash, int timestampMs) =>
    sha256.convert(utf8.encode('$userId$requestHash$timestampMs')).toString();

String requestHashOf(String body) =>
    sha256.convert(utf8.encode(body)).toString();

/// Penyedia token. `dev` memakai token uji tetap; `prod` memakai Play Integrity (standard request, terhubung saat deploy).
abstract class IntegrityTokenProvider {
  Future<String?> token({required String nonce});
}

class StubIntegrityTokenProvider implements IntegrityTokenProvider {
  const StubIntegrityTokenProvider([this.value = 'STUB-OK']);
  final String value;

  @override
  Future<String?> token({required String nonce}) async => value;
}

/// Nama header pada permintaan kritis.
const kIntegrityHeader = 'X-Integrity-Token';
