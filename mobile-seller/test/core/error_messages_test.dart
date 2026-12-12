import 'package:flutter_test/flutter_test.dart';

import 'package:seller/core/network/error_messages.dart';

// hardening-release-C17: setiap kode galat punya pesan id-ID.
void main() {
  test('kode dikenal dipetakan, kode baru memakai pesan umum', () {
    expect(errorMessageFor('NOT_FOUND'), 'Data tidak ditemukan.');
    expect(errorMessageFor('KODE_BARU'), fallbackErrorMessage);
  });

  test('tidak ada pesan kosong', () {
    for (final e in errorMessages.entries) {
      expect(e.value.trim(), isNotEmpty, reason: e.key);
    }
  });
}
