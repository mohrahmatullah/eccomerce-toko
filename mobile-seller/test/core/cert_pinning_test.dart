import 'dart:convert';

import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:seller/core/network/cert_pinning.dart';
import 'package:seller/core/network/insecure_connection.dart';
import 'package:seller/core/widgets/insecure_connection_notice.dart';

// Sertifikat uji (publik, tanpa kunci privat) dihasilkan dengan openssl; pin = base64(SHA-256(SPKI DER)).
const _ecCert =
    'MIIBnzCCAUWgAwIBAgIUMu0/OqAJoR+YPQK3c/nQbWksqEgwCgYIKoZIzj0EAwIwJTEjMCEGA1UEAwwacGluLXRlc3QuZGFyaWRhbmtlLmludmFsaWQwHhcNMjYxMjExMTMwNTUwWhcNMzYxMjA4MTMwNTUwWjAlMSMwIQYDVQQDDBpwaW4tdGVzdC5kYXJpZGFua2UuaW52YWxpZDBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABGHbNf9Zlzg7569QWlhTtU4p96ebhxx/dHnTyrnwTv/mvKzu9vl2fuZR7M79kF7qInNaYxE/XDhKQuzou3XJc6ajUzBRMB0GA1UdDgQWBBQFtBM8pDqqjtfxmExQG65Jzq0q4DAfBgNVHSMEGDAWgBQFtBM8pDqqjtfxmExQG65Jzq0q4DAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0gAMEUCIA9Isf5W8UFgO31g/WfMjhu/gR/3xNaIW9PvAAFy37mhAiEA+8+Eo8GvTAKM0Zuq6QONpjhR6zdOqYZgobK6swQ5UIk=';
const _ecPin = 'yffLRdimgw1iPLjCGruwZ1fWgfvEnD94P5iIeX3e5xo=';
const _rsaCert =
    'MIIDFTCCAf2gAwIBAgIULIj2PaTqVNMChiEbF7e4MO2ouqEwDQYJKoZIhvcNAQELBQAwGjEYMBYGA1UEAwwPcGluLXJzYS5pbnZhbGlkMB4XDTI2MTIxMTEzMDU1MFoXDTM2MTIwODEzMDU1MFowGjEYMBYGA1UEAwwPcGluLXJzYS5pbnZhbGlkMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAr+j85YJX9rsP1R1j55OmG0e+wb3L1PNAzR1mobD8u9uyfTw94StJqcJAZ1Vj89knyedw6lnF6UWhIR5f8it0V+Jqs2IInfhrchFPJpRJS1gucr/Nxt0VseIs/qqvWfgMldwouYeo/px+g2n0X3c1s3pwdCwzlucUacXidpgY6gpvGcuEK3thcoOdGvEHjhzWqQHKKAHp7gaq2Ov3QmkqVPnSEUi0+69A5nB9Il5UGC7JDXoE5z4WVcDMyyKH+n8wFonY8jK0ih770WweR7XuBUR2DHFnJjtboeewL6uOIspDYH8/b+9vsiMCdX0pE7fBO5s2sgCvhyrj+ZJMZq39rQIDAQABo1MwUTAdBgNVHQ4EFgQUf2KApJAqOyfDVcgr/lWi00C5mxkwHwYDVR0jBBgwFoAUf2KApJAqOyfDVcgr/lWi00C5mxkwDwYDVR0TAQH/BAUwAwEB/zANBgkqhkiG9w0BAQsFAAOCAQEAAd09tNQ/xbbi9jh7Df/snfQd7kaeDsclzR47mKsmi/8aB4Wjr/gv4Dq/rmZbXSS7JBnZ2pdI3KGj0OurnW2NOuAZkWNSaKocwRHLE5rhF6Y6fvjGUxyYZuCXb3aSIG1ztiyKxaXipH8DDnIGD7NYy1rMVZfSWIKEexI0/XSgzgcWYI7YBZakR7rBHog5HZZCkf48z3EYUHNbpGGUGqzblN8aJCtbizS6HL4hqxLPudy9EQ2syDYk0zRd/Imc7JVBnRM8wFtt9hdbIDOaFSEew+RHhlt6SuVlBPg8Ot42jaQ5Z50TWAmcMPGnp7p0LC2CO9IAae5c8ZZDf5oEbVMWXw==';
const _rsaPin = '92KxT9urOy2OpGjAt9o5lc3QM9HnCQ5dVVvTSQbbZ1s=';

class _FailingAdapter implements HttpClientAdapter {
  _FailingAdapter(this.type);
  final DioExceptionType type;
  @override
  Future<ResponseBody> fetch(
    RequestOptions options,
    Stream<List<int>>? requestStream,
    Future<void>? cancelFuture,
  ) async => throw DioException(requestOptions: options, type: type);
  @override
  void close({bool force = false}) {}
}

void main() {
  test('hash SPKI cocok dengan hasil openssl (EC dan RSA)', () {
    expect(spkiSha256(base64.decode(_ecCert)), _ecPin);
    expect(spkiSha256(base64.decode(_rsaCert)), _rsaPin);
  });

  test('pin cocok diterima; pin lain dan DER rusak ditolak', () {
    final pinning = CertPinning([_ecPin, 'pin-cadangan=']);
    expect(pinning.verify(base64.decode(_ecCert)), isTrue);
    expect(pinning.verify(base64.decode(_rsaCert)), isFalse);
    expect(pinning.verify(base64.decode(_ecCert).sublist(0, 40)), isFalse);
  });

  test('tanpa pin: nonaktif dan semua diterima', () {
    final pinning = CertPinning(['', ' ']);
    expect(pinning.enabled, isFalse);
    expect(pinning.verify(base64.decode(_rsaCert)), isTrue);
  });

  test(
    'build rilis HTTPS tanpa pin gagal keras; dev dan HTTP diperbolehkan',
    () {
      expect(
        () => CertPinning.fromEnv(
          raw: '',
          release: true,
          baseUrl: 'https://api.daridanke.id/api/v1',
        ),
        throwsStateError,
      );
      expect(
        CertPinning.fromEnv(
          raw: '',
          release: false,
          baseUrl: 'https://x',
        ).enabled,
        isFalse,
      );
      expect(
        CertPinning.fromEnv(
          raw: _ecPin,
          release: true,
          baseUrl: 'https://x',
        ).enabled,
        isTrue,
      );
    },
  );

  test('interceptor menandai hanya badCertificate', () async {
    var flagged = 0;
    Dio dioWith(DioExceptionType type) => Dio()
      ..httpClientAdapter = _FailingAdapter(type)
      ..interceptors.add(InsecureConnectionInterceptor(() => flagged++));
    await expectLater(
      dioWith(DioExceptionType.connectionTimeout).get('http://x.invalid/'),
      throwsA(isA<DioException>()),
    );
    expect(flagged, 0);
    await expectLater(
      dioWith(DioExceptionType.badCertificate).get('http://x.invalid/'),
      throwsA(isA<DioException>()),
    );
    expect(flagged, 1);
  });

  testWidgets(
    'pelanggaran pinning mengganti layar dengan insecure_connection_notice',
    (t) async {
      final semantics = t.ensureSemantics();
      final container = ProviderContainer();
      addTearDown(container.dispose);
      await t.pumpWidget(
        UncontrolledProviderScope(
          container: container,
          child: const MaterialApp(
            home: InsecureConnectionGuard(child: Text('Data pembeli')),
          ),
        ),
      );
      expect(find.text('Data pembeli'), findsOneWidget);
      expect(
        find.bySemanticsIdentifier('insecure_connection_notice'),
        findsNothing,
      );
      container.read(insecureConnectionProvider.notifier).flag();
      await t.pump();
      expect(find.text('Data pembeli'), findsNothing);
      expect(
        find.bySemanticsIdentifier('insecure_connection_notice'),
        findsOneWidget,
      );
      expect(find.text('Koneksi tidak aman.'), findsOneWidget);
      semantics.dispose();
    },
  );
}
