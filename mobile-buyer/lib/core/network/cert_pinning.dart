import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';
import 'package:dio/dio.dart';
import 'package:dio/io.dart';

import '../config/env.dart';

/// Hash SHA-256 (base64) dari SubjectPublicKeyInfo sertifikat X.509 DER (format pin HPKP/OkHttp).
String spkiSha256(Uint8List der) =>
    base64.encode(sha256.convert(_spki(der)).bytes);

/// Pin SPKI (SEC-40): koneksi ke server yang sertifikat daunnya tidak cocok dengan pin mana pun ditolak.
/// Tanpa pin pinning nonaktif; build rilis HTTPS wajib punya pin (lihat [CertPinning.fromEnv]).
class CertPinning {
  CertPinning(Iterable<String> pins)
    : pins = {
        for (final p in pins)
          if (p.trim().isNotEmpty) p.trim(),
      };

  /// Pin dari `--dart-define=SPKI_PINS=a,b` (minimal dua: aktif dan cadangan untuk rotasi).
  factory CertPinning.fromEnv({
    String raw = Env.spkiPins,
    bool release = const bool.fromEnvironment('dart.vm.product'),
    String baseUrl = Env.apiBaseUrl,
  }) {
    final pinning = CertPinning(raw.split(','));
    if (release && baseUrl.startsWith('https://') && !pinning.enabled) {
      throw StateError(
        'SPKI_PINS wajib untuk build rilis (--dart-define=SPKI_PINS=pin1,pin2).',
      );
    }
    return pinning;
  }

  final Set<String> pins;
  bool get enabled => pins.isNotEmpty;

  bool verify(Uint8List derCertificate) {
    if (!enabled) return true;
    try {
      return pins.contains(spkiSha256(derCertificate));
    } on FormatException {
      return false;
    }
  }
}

/// Pasang pinning pada [dio]. Pelanggaran muncul sebagai `DioExceptionType.badCertificate`.
void applyCertPinning(Dio dio, CertPinning pinning) {
  if (!pinning.enabled) return;
  dio.httpClientAdapter = IOHttpClientAdapter(
    validateCertificate: (X509Certificate? cert, String host, int port) =>
        cert != null && pinning.verify(cert.der),
  );
}

// --- ASN.1 DER minimal: Certificate -> tbsCertificate -> subjectPublicKeyInfo ---

class _Tlv {
  const _Tlv(this.tag, this.start, this.contentStart, this.end);
  final int tag;
  final int start;
  final int contentStart;
  final int end;
}

_Tlv _read(Uint8List b, int offset) {
  if (offset + 2 > b.length) throw const FormatException('DER terpotong');
  final tag = b[offset];
  var len = b[offset + 1];
  var pos = offset + 2;
  if (len & 0x80 != 0) {
    final n = len & 0x7f;
    if (n == 0 || n > 4 || pos + n > b.length) {
      throw const FormatException('panjang DER tidak valid');
    }
    len = 0;
    for (var i = 0; i < n; i++) {
      len = (len << 8) | b[pos + i];
    }
    pos += n;
  }
  if (pos + len > b.length) throw const FormatException('DER melebihi data');
  return _Tlv(tag, offset, pos, pos + len);
}

Uint8List _spki(Uint8List der) {
  final cert = _read(der, 0);
  final tbs = _read(der, cert.contentStart);
  var pos = tbs.contentStart;
  var field = _read(der, pos);
  if (field.tag == 0xA0) {
    // [0] version (opsional)
    pos = field.end;
    field = _read(der, pos);
  }
  // serialNumber, signature, issuer, validity, subject dilewati, lalu SPKI.
  for (var i = 0; i < 5; i++) {
    pos = _read(der, pos).end;
  }
  final spki = _read(der, pos);
  return Uint8List.sublistView(der, spki.start, spki.end);
}
