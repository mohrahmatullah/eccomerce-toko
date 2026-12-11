import 'package:flutter_test/flutter_test.dart';

import 'package:seller/core/format/id_format.dart';

// hardening-release-C10 (NFR-08)
void main() {
  test('Rupiah berspasi dan bertitik ribuan', () {
    expect(formatRupiahId(12500), 'Rp 12.500');
    expect(formatRupiahId(0), 'Rp 0');
    expect(formatRupiahId(1234567), 'Rp 1.234.567');
    expect(formatRupiahId(-500), '-Rp 500');
  });

  test('tanggal dalam WIB', () {
    expect(
      formatDateTimeWib(DateTime.parse('2026-12-02T10:00:00Z')),
      '02 Des 2026, 17.00 WIB',
    );
    expect(
      formatDateTimeWib(DateTime.parse('2026-12-31T20:05:00Z')),
      '01 Jan 2027, 03.05 WIB',
    );
  });
}
