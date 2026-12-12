import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/integrity/play_integrity_service.dart';

void main() {
  test(
    'nonce = sha256(user‖request_hash‖timestamp), deterministik dan sensitif',
    () {
      final a = integrityNonce('u1', 'h1', 1000);
      expect(a, integrityNonce('u1', 'h1', 1000));
      expect(a, hasLength(64));
      expect(a, isNot(integrityNonce('u1', 'h1', 1001)));
      expect(a, isNot(integrityNonce('u2', 'h1', 1000)));
      expect(a, isNot(integrityNonce('u1', 'h2', 1000)));
    },
  );

  test('hash request: sha256 hex dari body', () {
    expect(
      requestHashOf('abc'),
      'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad',
    );
  });

  test('flavor dev memakai token uji tetap', () async {
    expect(
      await const StubIntegrityTokenProvider().token(nonce: 'n'),
      'STUB-OK',
    );
    expect(
      await const StubIntegrityTokenProvider('STUB-REPLAY').token(nonce: 'n'),
      'STUB-REPLAY',
    );
    expect(kIntegrityHeader, 'X-Integrity-Token');
  });
}
