import 'package:flutter_test/flutter_test.dart';
import 'package:seller/features/onboarding/domain/rules.dart';

void main() {
  test('NIK sah (laki-laki dan perempuan +40)', () {
    expect(validNik('3173014107900001'), isTrue);
    expect(validNik('3573010101900002'), isTrue);
  });

  test('NIK tak sah: panjang, huruf, provinsi, hari, bulan', () {
    for (final bad in [
      '317301410790000',
      '31730141079000012',
      '317301410790000a',
      '9973014107900001',
      '3173010001900001',
      '3173013213900001',
    ]) {
      expect(validNik(bad), isFalse, reason: bad);
    }
  });

  test('nama toko 3 sampai 60 karakter', () {
    expect(validStoreName('ab '), isFalse);
    expect(validStoreName('abc'), isTrue);
    expect(validStoreName('a' * 61), isFalse);
  });

  test('koordinat dalam rentang', () {
    expect(parsePoint('-6.19', '106.84'), (lat: -6.19, lng: 106.84));
    expect(parsePoint('91', '0'), isNull);
    expect(parsePoint('0', '181'), isNull);
    expect(parsePoint('x', '1'), isNull);
  });
}
