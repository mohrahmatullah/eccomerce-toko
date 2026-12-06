import 'package:dio/dio.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

import '../../../core/network/error_mapper.dart';
import '../../../core/providers.dart';
import '../domain/strike_models.dart';

abstract class StrikesApi {
  Future<StrikeSummary> list();
  Future<void> appeal(String reason);
}

class DioStrikesApi implements StrikesApi {
  DioStrikesApi(this._dio);
  final Dio _dio;
  static final _auth = Options(extra: {'auth': true});

  Future<T> _guard<T>(Future<T> Function() f) async {
    try {
      return await f();
    } on DioException catch (e) {
      throw mapDioError(e);
    }
  }

  @override
  Future<StrikeSummary> list() => _guard(() async {
    final r = await _dio.get<Map<String, dynamic>>(
      '/seller/strikes',
      options: _auth,
    );
    return StrikeSummary.fromJson(r.data!['data'] as Map<String, dynamic>);
  });

  @override
  Future<void> appeal(String reason) => _guard(() async {
    await _dio.post<void>(
      '/me/appeals',
      data: {'reason': reason},
      options: _auth,
    );
  });
}

final strikesApiProvider = Provider<StrikesApi>(
  (ref) => DioStrikesApi(ref.watch(dioProvider)),
);
