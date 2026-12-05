import 'package:dio/dio.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:seller/core/network/error_mapper.dart';

DioException _err(int status, Object? body) {
  final req = RequestOptions(path: '/x');
  return DioException(
    requestOptions: req,
    response: Response(requestOptions: req, statusCode: status, data: body),
  );
}

void main() {
  test('envelope galat menjadi ApiException dengan kode dan pesan server', () {
    final e = mapDioError(
      _err(403, {
        'error': {
          'code': 'ROLE_MISMATCH',
          'message': 'Akun ini bukan akun penjual.',
        },
        'meta': {'request_id': 'r'},
      }),
    );
    expect(e.status, 403);
    expect(e.code, 'ROLE_MISMATCH');
    expect(e.message, 'Akun ini bukan akun penjual.');
  });

  test('details divalidasi ke field dan issue', () {
    final e = mapDioError(
      _err(400, {
        'error': {
          'code': 'VALIDATION_ERROR',
          'message': 'Input tidak valid.',
          'details': [
            {'field': 'phone', 'issue': 'INVALID_FORMAT'},
          ],
        },
      }),
    );
    expect(e.details.single.field, 'phone');
    expect(e.details.single.issue, 'INVALID_FORMAT');
  });

  test('tanpa respons dianggap galat jaringan', () {
    final e = mapDioError(
      DioException(requestOptions: RequestOptions(path: '/x')),
    );
    expect(e.isNetwork, isTrue);
    expect(e.message, networkErrorMessage);
  });

  test('body bukan envelope memberi pesan umum', () {
    final e = mapDioError(_err(502, '<html>'));
    expect(e.code, 'UNKNOWN');
    expect(e.message, unknownErrorMessage);
  });
}
